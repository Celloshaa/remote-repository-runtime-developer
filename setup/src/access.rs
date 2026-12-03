//! Setup Phase 4 steps 1, 2 and 7–10: Zero Trust organization, the Cloudflare identity
//! provider, the interactive public application, its exact machine-authenticated path exceptions, and the Runner application.
//!
//! Every step is discover → validate → ensure → verify: an existing matching resource is
//! reused and unrelated organization settings, applications or policies are never
//! rewritten (LIFECYCLE.md §8, §13).

use anyhow::{Context, Result, bail};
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
    #[serde(default)]
    name: String,
    aud: String,
    #[serde(default)]
    domain: String,
}

#[derive(Clone, Copy)]
struct ApplicationOptions {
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
    #[serde(default)]
    include: Vec<Value>,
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

pub async fn retire_exact_application(
    api: &Cloudflare,
    account_id: &str,
    domain: &str,
    expected_name: &str,
) -> Result<bool> {
    let matching = applications(api, account_id)
        .await?
        .into_iter()
        .filter(|application| application.domain == domain)
        .collect::<Vec<_>>();
    if matching.is_empty() {
        return Ok(false);
    }
    if matching.len() != 1 {
        bail!("multiple Access applications claim legacy domain {domain}");
    }
    let application = &matching[0];
    if application.name != expected_name {
        bail!(
            "legacy Access application {domain} is not ownership-verified: expected name {expected_name:?}, found {:?}",
            application.name
        );
    }
    api.delete_optional(
        &format!("/accounts/{account_id}/access/apps/{}", application.id),
        &format!("legacy Access application retirement {domain}"),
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
    options: ApplicationOptions,
) -> Result<Application> {
    let application = existing
        .iter()
        .find(|application| application.domain == domain);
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

const OAUTH_ACCESS_TOKEN_LIFETIME: &str = "15m";
const OAUTH_GRANT_SESSION_DURATION: &str = "336h";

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
        let grant = oauth.entry("grant").or_insert_with(|| json!({}));
        if grant.is_null() {
            *grant = json!({});
        }
        let grant = grant
            .as_object_mut()
            .context("Access OAuth grant configuration must be an object")?;
        grant.insert(
            "access_token_lifetime".to_string(),
            json!(OAUTH_ACCESS_TOKEN_LIFETIME),
        );
        grant.insert(
            "session_duration".to_string(),
            json!(OAUTH_GRANT_SESSION_DURATION),
        );
    }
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

// One policy of one application, matched by its frozen name so owner-added
// policies on the same current application are left untouched.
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

fn merged_service_token_include(existing: &[Value], token_id: &str) -> Value {
    let mut token_ids = existing
        .iter()
        .filter_map(|rule| {
            rule.pointer("/service_token/token_id")
                .and_then(Value::as_str)
        })
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if !token_ids.iter().any(|existing| existing == token_id) {
        token_ids.push(token_id.to_owned());
    }
    token_ids.sort();
    token_ids.dedup();
    Value::Array(
        token_ids
            .into_iter()
            .map(|id| json!({ "service_token": { "token_id": id } }))
            .collect(),
    )
}

async fn ensure_service_policy(
    api: &Cloudflare,
    account_id: &str,
    runner: &Application,
    token_id: &str,
) -> Result<()> {
    let path = format!("/accounts/{account_id}/access/apps/{}/policies", runner.id);
    let existing: Vec<Policy> = api
        .get_all(&path, "Runner Access service-token policy discovery")
        .await?;
    let include = existing
        .iter()
        .find(|policy| policy.name == "Worker service token")
        .map(|policy| merged_service_token_include(&policy.include, token_id))
        .unwrap_or_else(|| merged_service_token_include(&[], token_id));

    ensure_policy(
        api,
        account_id,
        runner,
        "Worker service token",
        "non_identity",
        include,
    )
    .await
}

fn machine_application_domain(public_hostname: &str, slug: &str) -> String {
    format!("{public_hostname}/r/{slug}/connection-machine")
}

fn push_event_application_domain(public_hostname: &str, slug: &str) -> String {
    format!("{public_hostname}/r/{slug}/push/event")
}

async fn ensure_machine_credential_bypass_policy(
    api: &Cloudflare,
    account_id: &str,
    application: &Application,
) -> Result<()> {
    ensure_policy(
        api,
        account_id,
        application,
        "Developer machine credential",
        "bypass",
        json!([{ "everyone": {} }]),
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
    let public = ensure_application(
        api,
        account_id,
        &existing,
        &identity_provider_id,
        "Repository Runtime",
        public_hostname,
        ApplicationOptions {
            path_cookie_attribute: false,
            managed_oauth: true,
        },
    )
    .await?;
    ensure_owner_policy(api, account_id, &public).await?;

    // Local Desktop health is machine-authenticated with the already-installed Cloudflare
    // credential. Give only this exact path its own Access application so interactive Access
    // cannot challenge it before the Worker verifies the Bearer credential.
    let machine_domain = machine_application_domain(public_hostname, &plan.slug);
    let machine = ensure_application(
        api,
        account_id,
        &existing,
        &identity_provider_id,
        &format!("Repository Runtime Machine {}", plan.slug),
        &machine_domain,
        ApplicationOptions {
            path_cookie_attribute: false,
            managed_oauth: false,
        },
    )
    .await?;
    ensure_machine_credential_bypass_policy(api, account_id, &machine).await?;

    // Runner semantic Push is authenticated with the installed server-channel credential.
    // Give only this exact internal event path its own Access application so the public owner
    // Access policy cannot challenge it before the Worker verifies X-Developer-Transport-Token.
    let push_domain = push_event_application_domain(public_hostname, &plan.slug);
    let push = ensure_application(
        api,
        account_id,
        &existing,
        &identity_provider_id,
        &format!("Repository Runtime Push {}", plan.slug),
        &push_domain,
        ApplicationOptions {
            path_cookie_attribute: false,
            managed_oauth: false,
        },
    )
    .await?;
    ensure_machine_credential_bypass_policy(api, account_id, &push).await?;

    let runner = ensure_application(
        api,
        account_id,
        &existing,
        &identity_provider_id,
        &format!("Repository Runtime Runner {}", plan.slug),
        runner_hostname,
        ApplicationOptions {
            path_cookie_attribute: false,
            managed_oauth: false,
        },
    )
    .await?;
    let service_token = ensure_runner_service_token(api, account_id, &plan.worker_script).await?;
    ensure_service_policy(api, account_id, &runner, &service_token.id).await?;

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

    #[test]
    fn machine_authenticated_applications_are_scoped_to_exact_paths() {
        assert_eq!(
            machine_application_domain("developer.example.test", "desktop"),
            "developer.example.test/r/desktop/connection-machine"
        );
        assert_eq!(
            push_event_application_domain("developer.example.test", "desktop"),
            "developer.example.test/r/desktop/push/event"
        );
    }

    use super::*;

    #[test]
    fn chatgpt_callbacks_are_added_without_losing_owner_settings() {
        let mut body = json!({
            "session_duration": "24h",
            "oauth_configuration": {
                "grant": {"access_token_lifetime": "15m", "owner_note": "preserve-me"},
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
            OAUTH_ACCESS_TOKEN_LIFETIME
        );
        assert_eq!(
            body["oauth_configuration"]["grant"]["session_duration"],
            OAUTH_GRANT_SESSION_DURATION
        );
        assert_eq!(
            body["oauth_configuration"]["grant"]["owner_note"],
            "preserve-me"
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
        assert_eq!(
            public["oauth_configuration"]["grant"]["access_token_lifetime"],
            OAUTH_ACCESS_TOKEN_LIFETIME
        );
        assert_eq!(
            public["oauth_configuration"]["grant"]["session_duration"],
            OAUTH_GRANT_SESSION_DURATION
        );
        let mut runner = json!({});
        configure_managed_oauth(&mut runner, false).unwrap();
        assert_eq!(runner, json!({"oauth_configuration": {"enabled": false}}));
    }

    #[test]
    fn service_policy_merge_preserves_existing_worker_token_during_cutover() {
        let existing = vec![
            json!({"service_token": {"token_id": "legacy-token"}}),
            json!({"email": {"email": "must-not-be-preserved"}}),
        ];
        assert_eq!(
            merged_service_token_include(&existing, "developer-token"),
            json!([
                {"service_token": {"token_id": "developer-token"}},
                {"service_token": {"token_id": "legacy-token"}}
            ])
        );
    }

    #[test]
    fn service_policy_merge_is_idempotent_for_repeated_reconcile() {
        let existing = vec![
            json!({"service_token": {"token_id": "developer-token"}}),
            json!({"service_token": {"token_id": "legacy-token"}}),
        ];
        assert_eq!(
            merged_service_token_include(&existing, "developer-token"),
            json!([
                {"service_token": {"token_id": "developer-token"}},
                {"service_token": {"token_id": "legacy-token"}}
            ])
        );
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
