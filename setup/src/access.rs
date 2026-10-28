//! Setup Phase 4 steps 1, 2 and 7–10: Zero Trust organization, the Cloudflare identity
//! provider and the public/Runner Access applications with their policies.
//!
//! Every step is discover → validate → ensure → verify: an existing matching resource is
//! reused and unrelated organization settings, applications or policies are never
//! rewritten (LIFECYCLE.md §8, §13).

use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::cloudflare::Cloudflare;
use crate::plan::Plan;

/// The result of ensuring Access: everything the Worker and the Tunnel need to validate
/// assertions.
pub struct Access {
    /// `<team>.cloudflareaccess.com`, the exact issuer the Worker checks.
    pub team_domain: String,
    /// The team name `cloudflared` needs for downstream Access validation.
    pub team_name: String,
    pub browser_aud: String,
    pub runner_aud: String,
    pub runner_service_client_id: String,
    pub runner_service_client_secret: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Organization {
    auth_domain: String,
}

#[derive(Debug, Deserialize)]
struct Application {
    id: String,
    aud: String,
    #[serde(default)]
    domain: String,
}

#[derive(Clone, Copy)]
struct ApplicationOptions<'a> {
    legacy_domains: &'a [&'a str],
    path_cookie_attribute: bool,
    managed_oauth: bool,
}

#[derive(Debug, Deserialize)]
struct IdentityProvider {
    id: String,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Debug, Deserialize)]
struct Policy {
    id: String,
    #[serde(default)]
    name: String,
}

#[derive(Debug, Deserialize)]
struct ServiceToken {
    id: String,
    client_id: String,
    #[serde(default)]
    client_secret: Option<String>,
    #[serde(default)]
    name: String,
}

/// Step 1. Reuse the existing Zero Trust organization or create one deterministic account-bound
/// team domain. Developer does not invent alternative-name retries or fallback candidates.
async fn ensure_organization(api: &Cloudflare, account_id: &str) -> Result<String> {
    if let Some(organization) = api
        .get_optional::<Organization>(
            &format!("/accounts/{account_id}/access/organizations"),
            "Access organization discovery",
        )
        .await?
    {
        return Ok(organization.auth_domain);
    }

    let candidate = format!("rr-{account_id}");
    let body = json!({ "name": "Repository Runtime", "auth_domain": candidate });
    let organization = api
        .post::<Organization>(
            &format!("/accounts/{account_id}/access/organizations"),
            &body,
            "Zero Trust organization",
        )
        .await?;
    Ok(organization.auth_domain)
}

/// Step 2. New organizations may already have the Cloudflare IdP; it is verified, not
/// duplicated (EVIDENCE `CF-IDP-API`).
async fn ensure_identity_provider(api: &Cloudflare, account_id: &str) -> Result<String> {
    let existing: Vec<IdentityProvider> = api
        .get_all(
            &format!("/accounts/{account_id}/access/identity_providers"),
            "Access identity providers",
        )
        .await?;
    if let Some(provider) = existing
        .iter()
        .find(|provider| provider.kind == "cloudflare")
    {
        return Ok(provider.id.clone());
    }
    let body = json!({
        "name": "Cloudflare",
        "type": "cloudflare",
        "config": { "restrict_to_account_members": true },
    });
    let provider: IdentityProvider = api
        .post(
            &format!("/accounts/{account_id}/access/identity_providers"),
            &body,
            "Cloudflare identity provider",
        )
        .await?;
    Ok(provider.id)
}

async fn applications(api: &Cloudflare, account_id: &str) -> Result<Vec<Application>> {
    api.get_all(
        &format!("/accounts/{account_id}/access/apps"),
        "Access applications",
    )
    .await
}

/// One self-hosted Access application. The public application uses Access Managed OAuth
/// for browser and MCP clients on the same origin; the downstream Runner application does not.
/// Exact previous destinations are recognized only to update the same Access app in place.
/// A non-wildcard path includes its parent and inherited subpaths; wildcard paths do not.
async fn ensure_application(
    api: &Cloudflare,
    account_id: &str,
    existing: &[Application],
    identity_provider_id: &str,
    name: &str,
    domain: &str,
    options: ApplicationOptions<'_>,
) -> Result<Application> {
    let application = existing
        .iter()
        .find(|application| application.domain == domain)
        .or_else(|| {
            existing.iter().find(|application| {
                options
                    .legacy_domains
                    .contains(&application.domain.as_str())
            })
        });
    // Access PUT replaces application settings. Fetch the full resource first so an
    // Apply/Repair retains owner-managed settings and previously registered callbacks.
    // https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/managed-oauth/
    let mut body = match application {
        Some(application) => {
            api.get::<Value>(
                &format!("/accounts/{account_id}/access/apps/{}", application.id),
                &format!("Access application settings {domain}"),
            )
            .await?
        }
        None => json!({}),
    };
    let owned_settings = json!({
        "name": name,
        "type": "self_hosted",
        "domain": domain,
        "destinations": [{"type":"public", "uri":domain}],
        "app_launcher_visible": false,
        "auto_redirect_to_identity": true,
        "allowed_idps": [identity_provider_id],
        "http_only_cookie_attribute": true,
        "path_cookie_attribute": options.path_cookie_attribute,
    });
    body.as_object_mut()
        .context("Access application settings must be an object")?
        .extend(owned_settings.as_object().unwrap().clone());
    configure_managed_oauth(&mut body, options.managed_oauth)?;

    match application {
        Some(application) => {
            api.put::<Application>(
                &format!("/accounts/{account_id}/access/apps/{}", application.id),
                &body,
                &format!("Access application {domain}"),
            )
            .await
        }
        None => {
            api.post::<Application>(
                &format!("/accounts/{account_id}/access/apps"),
                &body,
                &format!("Access application {domain}"),
            )
            .await
        }
    }
}

// ChatGPT uses a callback-specific URI for new connections and a stable URI for
// eligible issuer-identifying servers and existing connections. Cloudflare supports
// a trailing /* path match; do not broaden this to all paths on chatgpt.com.
// https://developers.openai.com/plugins/build/auth#redirect-url
const CHATGPT_REDIRECT_URIS: [&str; 2] = [
    "https://chatgpt.com/connector_platform_oauth_redirect",
    "https://chatgpt.com/connector/oauth/*",
];

fn configure_managed_oauth(body: &mut Value, enabled: bool) -> Result<()> {
    let oauth = body
        .as_object_mut()
        .context("Access application settings must be an object")?
        .entry("oauth_configuration")
        .or_insert_with(|| json!({}));
    if oauth.is_null() {
        *oauth = json!({});
    }
    let oauth = oauth
        .as_object_mut()
        .context("Access OAuth configuration must be an object")?;
    oauth.insert("enabled".to_string(), json!(enabled));
    if enabled {
        let registration = oauth
            .entry("dynamic_client_registration")
            .or_insert_with(|| json!({}));
        if registration.is_null() {
            *registration = json!({});
        }
        let registration = registration
            .as_object_mut()
            .context("Access OAuth client registration must be an object")?;
        registration.insert("enabled".to_string(), json!(true));
        let allowed = registration
            .entry("allowed_uris")
            .or_insert_with(|| json!([]));
        if allowed.is_null() {
            *allowed = json!([]);
        }
        let allowed = allowed
            .as_array_mut()
            .context("Access OAuth allowed redirect URIs must be an array")?;
        for uri in CHATGPT_REDIRECT_URIS {
            if !allowed
                .iter()
                .any(|existing| existing.as_str() == Some(uri))
            {
                allowed.push(json!(uri));
            }
        }
    }
    Ok(())
}

/// One policy of one application, matched by its frozen name so an owner-added extra policy
/// on the same application is left untouched.
async fn remove_duplicate_legacy_applications(
    api: &Cloudflare,
    account_id: &str,
    existing: &[Application],
    keep_id: &str,
    legacy_domains: &[&str],
) -> Result<()> {
    for application in existing.iter().filter(|application| {
        application.id != keep_id && legacy_domains.contains(&application.domain.as_str())
    }) {
        let _: Value = api
            .delete(
                &format!("/accounts/{account_id}/access/apps/{}", application.id),
                &format!("remove obsolete Access application {}", application.domain),
            )
            .await?;
    }
    Ok(())
}

async fn ensure_policy(
    api: &Cloudflare,
    account_id: &str,
    application: &Application,
    policy_name: &str,
    decision: &str,
    include: Value,
) -> Result<()> {
    let path = format!(
        "/accounts/{account_id}/access/apps/{}/policies",
        application.id
    );
    let what = format!("Access policy {policy_name} for {}", application.domain);
    let existing: Vec<Policy> = api.get_all(&path, &what).await?;
    let body = json!({ "name": policy_name, "decision": decision, "include": include });
    match existing.iter().find(|policy| policy.name == policy_name) {
        Some(policy) => {
            api.put::<Value>(&format!("{path}/{}", policy.id), &body, &what)
                .await?;
        }
        None => {
            api.post::<Value>(&path, &body, &what).await?;
        }
    }
    Ok(())
}

async fn remove_policy(
    api: &Cloudflare,
    account_id: &str,
    application: &Application,
    policy_name: &str,
) -> Result<()> {
    let path = format!(
        "/accounts/{account_id}/access/apps/{}/policies",
        application.id
    );
    let existing: Vec<Policy> = api.get_all(&path, "Access policy discovery").await?;
    if let Some(policy) = existing.iter().find(|policy| policy.name == policy_name) {
        let _: Value = api
            .delete(
                &format!("{path}/{}", policy.id),
                &format!("remove obsolete Access policy {policy_name}"),
            )
            .await?;
    }
    Ok(())
}

async fn ensure_runner_service_token(
    api: &Cloudflare,
    account_id: &str,
    worker_script: &str,
) -> Result<ServiceToken> {
    let name = format!("Repository Runtime Edge {worker_script}");
    let existing: Vec<ServiceToken> = api
        .get_all(
            &format!("/accounts/{account_id}/access/service_tokens"),
            "Access service-token discovery",
        )
        .await?;
    let matches = existing
        .into_iter()
        .filter(|token| token.name == name)
        .collect::<Vec<_>>();
    match matches.as_slice() {
        [token] => Ok(ServiceToken {
            id: token.id.clone(),
            client_id: token.client_id.clone(),
            client_secret: None,
            name,
        }),
        [] => {
            api.post(
                &format!("/accounts/{account_id}/access/service_tokens"),
                &json!({ "name": name }),
                "Access service token for Worker-to-Runner requests",
            )
            .await
        }
        _ => anyhow::bail!("multiple Access service tokens use the deterministic Worker name"),
    }
}

async fn ensure_service_policy(
    api: &Cloudflare,
    account_id: &str,
    runner: &Application,
    token_id: &str,
) -> Result<()> {
    ensure_policy(
        api,
        account_id,
        runner,
        "Worker service token",
        "non_identity",
        json!([{ "service_token": { "token_id": token_id } }]),
    )
    .await
}

/// The frozen owner policy of the interactive upstream applications: Allow for the Cloudflare Account
/// Member selector of this account (ARCHITECTURE.md §3, CONTRACT.json `policySelector`).
/// Remote has no user database.
async fn ensure_owner_policy(
    api: &Cloudflare,
    account_id: &str,
    application: &Application,
) -> Result<()> {
    ensure_policy(
        api,
        account_id,
        application,
        "Cloudflare account owner",
        "allow",
        json!([{ "cloudflare_account_member": { "account_id": account_id } }]),
    )
    .await
}

/// Steps 1, 2, 7, 8, 9 and 10 in the documented order.
pub async fn ensure(api: &Cloudflare, account_id: &str, plan: &Plan) -> Result<Access> {
    let team_domain = ensure_organization(api, account_id).await?;
    let team_name = team_domain
        .split('.')
        .next()
        .filter(|name| !name.is_empty())
        .context("Zero Trust organization returned an empty team domain")?
        .to_string();
    let identity_provider_id = ensure_identity_provider(api, account_id).await?;

    let existing = applications(api, account_id).await?;

    // Current path precedence is unchanged, but the concrete hostname is exact installation
    // state. Setup never reconstructs a public hostname from a naming convention.
    let public_hostname = plan.public_hostname();
    let runner_hostname = plan.runner_hostname();
    let legacy_public_domains = [
        format!("{public_hostname}/r"),
        format!("{public_hostname}/r*"),
        format!("{public_hostname}/authorize"),
        format!("{public_hostname}/authorize*"),
    ];
    let legacy_public_domain_refs = legacy_public_domains
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>();
    let public = ensure_application(
        api,
        account_id,
        &existing,
        &identity_provider_id,
        "Repository Runtime",
        public_hostname,
        ApplicationOptions {
            legacy_domains: &legacy_public_domain_refs,
            path_cookie_attribute: false,
            managed_oauth: true,
        },
    )
    .await?;
    ensure_owner_policy(api, account_id, &public).await?;
    remove_duplicate_legacy_applications(
        api,
        account_id,
        &existing,
        &public.id,
        &legacy_public_domain_refs,
    )
    .await?;

    let runner = ensure_application(
        api,
        account_id,
        &existing,
        &identity_provider_id,
        &format!("Repository Runtime Runner {}", plan.slug),
        runner_hostname,
        ApplicationOptions {
            legacy_domains: &[],
            path_cookie_attribute: false,
            managed_oauth: false,
        },
    )
    .await?;
    let service_token = ensure_runner_service_token(api, account_id, &plan.worker_script).await?;
    ensure_service_policy(api, account_id, &runner, &service_token.id).await?;
    remove_policy(
        api,
        account_id,
        &runner,
        "Linked App Token trust for browser application",
    )
    .await?;
    remove_policy(
        api,
        account_id,
        &runner,
        "Linked App Token trust for MCP application",
    )
    .await?;

    Ok(Access {
        team_domain,
        team_name,
        browser_aud: public.aud,
        runner_aud: runner.aud,
        runner_service_client_id: service_token.client_id,
        runner_service_client_secret: service_token.client_secret,
    })
}

#[cfg(test)]
mod oauth_tests {
    use super::*;

    #[test]
    fn chatgpt_callbacks_are_added_without_losing_owner_settings() {
        let mut body = json!({
            "session_duration": "24h",
            "oauth_configuration": {
                "grant": {"access_token_lifetime": "15m"},
                "dynamic_client_registration": {
                    "enabled": false,
                    "allow_any_on_loopback": false,
                    "allowed_uris": ["https://owner.example/callback"]
                }
            }
        });
        configure_managed_oauth(&mut body, true).unwrap();
        let once = body.clone();
        configure_managed_oauth(&mut body, true).unwrap();
        assert_eq!(body, once, "reconciliation must be idempotent");
        assert_eq!(body["session_duration"], "24h");
        assert_eq!(
            body["oauth_configuration"]["grant"]["access_token_lifetime"],
            "15m"
        );
        let registration = &body["oauth_configuration"]["dynamic_client_registration"];
        assert_eq!(registration["enabled"], true);
        assert_eq!(registration["allow_any_on_loopback"], false);
        assert_eq!(
            registration["allowed_uris"],
            json!([
                "https://owner.example/callback",
                "https://chatgpt.com/connector_platform_oauth_redirect",
                "https://chatgpt.com/connector/oauth/*"
            ])
        );
    }

    #[test]
    fn new_public_app_has_chatgpt_registration_but_runner_does_not() {
        let mut public = json!({"oauth_configuration": null});
        configure_managed_oauth(&mut public, true).unwrap();
        assert_eq!(public["oauth_configuration"]["enabled"], true);
        assert_eq!(
            public["oauth_configuration"]["dynamic_client_registration"]["allowed_uris"],
            json!(CHATGPT_REDIRECT_URIS)
        );
        let mut runner = json!({});
        configure_managed_oauth(&mut runner, false).unwrap();
        assert_eq!(runner, json!({"oauth_configuration": {"enabled": false}}));
    }

    #[test]
    fn malformed_redirect_settings_fail_instead_of_erasing_them() {
        let mut body = json!({
            "oauth_configuration": {"dynamic_client_registration": {"allowed_uris": "invalid"}}
        });
        assert!(configure_managed_oauth(&mut body, true).is_err());
        assert_eq!(
            body["oauth_configuration"]["dynamic_client_registration"]["allowed_uris"],
            "invalid"
        );
    }
}
