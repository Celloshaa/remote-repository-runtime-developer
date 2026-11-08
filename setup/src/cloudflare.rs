//! The setup executable's own Cloudflare REST client.
//!
//! LIFECYCLE.md §7: setup MUST NOT require `curl`, `jq`, Node, npm, pnpm or Wrangler to
//! provision itself, so every call below is made directly with this crate's HTTPS client
//! against the endpoints frozen in EVIDENCE.md. Every remote step is
//! discover → validate → ensure → verify, and nothing unrelated is ever overwritten.

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

pub const API: &str = "https://api.cloudflare.com/client/v4";

/// The standard Cloudflare envelope. `result` is only trusted when `success` is true.
/// The deserialize bound is stated explicitly because the derive would otherwise also
/// demand `T: Default` for the defaulted `result` field.
#[derive(Debug, Deserialize)]
#[serde(bound(deserialize = "T: DeserializeOwned"))]
struct Envelope<T> {
    success: bool,
    #[serde(default)]
    errors: Option<Vec<Value>>,
    #[serde(default)]
    result: Option<T>,
}

pub struct Cloudflare {
    client: reqwest::Client,
    token: String,
}

impl Cloudflare {
    /// The token lives in memory for the duration of setup; it is never logged and only
    /// ever reaches the Authorization header and the owner-only secret file.
    pub fn new(token: String) -> Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent(concat!("repository-runtime/", env!("CARGO_PKG_VERSION")))
            .build()
            .context("cannot build the setup HTTPS client")?;
        Ok(Self { client, token })
    }

    async fn send<T: DeserializeOwned>(
        &self,
        request: reqwest::RequestBuilder,
        what: &str,
    ) -> Result<T> {
        let response = request
            .bearer_auth(&self.token)
            .send()
            .await
            .with_context(|| format!("{what}: Cloudflare API is unreachable"))?;
        let status = response.status();
        let body = response
            .bytes()
            .await
            .with_context(|| format!("{what}: no response body"))?;
        let envelope: Envelope<T> = serde_json::from_slice(&body).with_context(|| {
            format!("{what}: HTTP {status} response is not a Cloudflare API envelope")
        })?;
        if !envelope.success {
            bail!(
                "{what}: Cloudflare rejected the call (HTTP {status}): {}",
                render(envelope.errors.as_deref().unwrap_or_default())
            );
        }
        envelope
            .result
            .ok_or_else(|| anyhow::anyhow!("{what}: Cloudflare returned no result"))
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str, what: &str) -> Result<T> {
        self.send(self.client.get(format!("{API}{path}")), what)
            .await
    }

    /// Exhaust page-based discovery using provider result_info; no local result ceiling.
    pub async fn get_all<T: DeserializeOwned>(&self, path: &str, what: &str) -> Result<Vec<T>> {
        let mut page = 1_u64;
        let mut result = Vec::new();
        loop {
            let separator = if path.contains('?') { "&" } else { "?" };
            let payload: Value = self
                .client
                .get(format!("{API}{path}{separator}page={page}"))
                .bearer_auth(&self.token)
                .send()
                .await
                .with_context(|| format!("{what}: Cloudflare API is unreachable"))?
                .json()
                .await
                .with_context(|| format!("{what}: invalid Cloudflare envelope"))?;
            if payload.get("success").and_then(Value::as_bool) != Some(true) {
                bail!(
                    "{what}: Cloudflare rejected discovery: {}",
                    render(
                        payload
                            .get("errors")
                            .and_then(Value::as_array)
                            .map(Vec::as_slice)
                            .unwrap_or_default()
                    )
                );
            }
            let items: Vec<T> = serde_json::from_value(
                payload
                    .get("result")
                    .cloned()
                    .context("Cloudflare discovery returned no result")?,
            )?;
            let empty = items.is_empty();
            result.extend(items);
            let info = &payload["result_info"];
            // Non-paginated endpoints omit result_info. Page-based APIs publish total_pages
            // or total_count/per_page; honor either provider shape without an invented cap.
            let more = info["total_pages"]
                .as_u64()
                .map(|total| page < total)
                .or_else(|| {
                    info["total_count"]
                        .as_u64()
                        .map(|total| (result.len() as u64) < total)
                })
                .unwrap_or(false);
            if !more {
                return Ok(result);
            }
            if empty {
                bail!("{what}: provider reported more pages but returned an empty page");
            }
            page = page
                .checked_add(1)
                .context("Cloudflare page number overflow")?;
        }
    }

    /// A discovery GET where only HTTP 404 means "absent". Authentication, permission,
    /// transport and malformed-response failures remain failures; setup never fails open.
    pub async fn get_optional<T: DeserializeOwned>(
        &self,
        path: &str,
        what: &str,
    ) -> Result<Option<T>> {
        let response = self
            .client
            .get(format!("{API}{path}"))
            .bearer_auth(&self.token)
            .send()
            .await
            .with_context(|| format!("{what}: Cloudflare API is unreachable"))?;
        let status = response.status();
        if status == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let body = response
            .bytes()
            .await
            .with_context(|| format!("{what}: no response body"))?;
        let envelope: Envelope<T> = serde_json::from_slice(&body).with_context(|| {
            format!("{what}: HTTP {status} response is not a Cloudflare API envelope")
        })?;
        if !envelope.success {
            bail!(
                "{what}: Cloudflare rejected the call (HTTP {status}): {}",
                render(envelope.errors.as_deref().unwrap_or_default())
            );
        }
        Ok(Some(envelope.result.ok_or_else(|| {
            anyhow::anyhow!("{what}: Cloudflare returned no result")
        })?))
    }

    /// Delete one exact Cloudflare resource. HTTP 404 is an idempotent no-op; every other
    /// provider/auth/transport failure is surfaced. Successful DELETE endpoints may return either
    /// an empty body or a standard Cloudflare envelope with no result payload.
    pub async fn delete_optional(&self, path: &str, what: &str) -> Result<bool> {
        let response = self
            .client
            .delete(format!("{API}{path}"))
            .bearer_auth(&self.token)
            .send()
            .await
            .with_context(|| format!("{what}: Cloudflare API is unreachable"))?;
        let status = response.status();
        if status == reqwest::StatusCode::NOT_FOUND {
            return Ok(false);
        }
        let body = response
            .bytes()
            .await
            .with_context(|| format!("{what}: cannot read Cloudflare response"))?;
        if !status.is_success() {
            let errors = serde_json::from_slice::<Value>(&body)
                .ok()
                .and_then(|value| value.get("errors").and_then(Value::as_array).cloned())
                .unwrap_or_default();
            bail!(
                "{what}: Cloudflare rejected the delete (HTTP {status}): {}",
                render(&errors)
            );
        }
        if !body.is_empty() {
            let envelope: Envelope<Value> = serde_json::from_slice(&body).with_context(|| {
                format!("{what}: HTTP {status} response is not a Cloudflare API envelope")
            })?;
            if !envelope.success {
                bail!(
                    "{what}: Cloudflare rejected the delete (HTTP {status}): {}",
                    render(envelope.errors.as_deref().unwrap_or_default())
                );
            }
        }
        Ok(true)
    }

    pub async fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &Value,
        what: &str,
    ) -> Result<T> {
        self.send(self.client.post(format!("{API}{path}")).json(body), what)
            .await
    }

    pub async fn put<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &Value,
        what: &str,
    ) -> Result<T> {
        self.send(self.client.put(format!("{API}{path}")).json(body), what)
            .await
    }

    pub async fn patch<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &Value,
        what: &str,
    ) -> Result<T> {
        self.send(self.client.patch(format!("{API}{path}")).json(body), what)
            .await
    }

    pub async fn put_multipart<T: DeserializeOwned>(
        &self,
        path: &str,
        form: reqwest::multipart::Form,
        what: &str,
    ) -> Result<T> {
        self.send(
            self.client.put(format!("{API}{path}")).multipart(form),
            what,
        )
        .await
    }

    /// A multipart POST/PUT to a non-API host, used only by the assets upload session's
    /// temporary upload JWT flow.
    pub async fn upload_with_jwt<T: DeserializeOwned>(
        &self,
        path: &str,
        jwt: &str,
        form: reqwest::multipart::Form,
        what: &str,
    ) -> Result<T> {
        let request = self
            .client
            .post(format!("{API}{path}"))
            .bearer_auth(jwt)
            .multipart(form);
        let response = request
            .send()
            .await
            .with_context(|| format!("{what}: Cloudflare API is unreachable"))?;
        let status = response.status();
        let body = response
            .bytes()
            .await
            .with_context(|| format!("{what}: no response body"))?;
        let envelope: Envelope<T> = serde_json::from_slice(&body).with_context(|| {
            format!("{what}: HTTP {status} response is not a Cloudflare API envelope")
        })?;
        if !envelope.success {
            bail!(
                "{what}: Cloudflare rejected the upload (HTTP {status}): {}",
                render(envelope.errors.as_deref().unwrap_or_default())
            );
        }
        envelope
            .result
            .ok_or_else(|| anyhow::anyhow!("{what}: Cloudflare returned no result"))
    }
}

fn render(errors: &[Value]) -> String {
    if errors.is_empty() {
        return "no error detail".to_string();
    }
    errors
        .iter()
        .map(|error| {
            let code = error
                .get("code")
                .map(ToString::to_string)
                .unwrap_or_default();
            let message = error.get("message").and_then(Value::as_str).unwrap_or("");
            format!("{code} {message}").trim().to_string()
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// `GET /accounts/{account_id}/tokens/verify` (EVIDENCE `CF-TOKEN-VERIFY`): the account-owned token is active. Its value
/// is not persisted by this call.
pub async fn verify_token(api: &Cloudflare, account_id: &str) -> Result<()> {
    #[derive(Deserialize)]
    struct Verify {
        status: String,
    }
    let verify: Verify = api
        .get(
            &format!("/accounts/{account_id}/tokens/verify"),
            "token verification",
        )
        .await?;
    if verify.status != "active" {
        bail!(
            "token verification: the Cloudflare API token is {}",
            verify.status
        );
    }
    Ok(())
}

#[derive(Debug, Clone, Deserialize)]
pub struct Account {
    pub id: String,
    pub name: String,
}

pub async fn accounts(api: &Cloudflare) -> Result<Vec<Account>> {
    api.get_all("/accounts", "account discovery").await
}

/// One active zone of the supplied account (EVIDENCE `CF-ZONES`).
#[derive(Debug, Clone, Deserialize)]
pub struct Zone {
    pub id: String,
    pub name: String,
}

pub async fn account_name(api: &Cloudflare, account_id: &str) -> Result<String> {
    let account: Account = api
        .get(&format!("/accounts/{account_id}"), "account lookup")
        .await
        .context("the supplied Cloudflare Account ID is not reachable with this token")?;
    Ok(account.name)
}

pub async fn active_zones(api: &Cloudflare, account_id: &str) -> Result<Vec<Zone>> {
    api.get_all(
        &format!("/zones?account.id={account_id}&status=active"),
        "zone list (Zone Read)",
    )
    .await
}

/// The non-mutating capability probes of LIFECYCLE.md §10, one per API surface setup will
/// later write to. A permission failure is a hard stop before any mutation.
pub async fn preflight(api: &Cloudflare, account_id: &str, zone_id: &str) -> Result<()> {
    api.get::<Value>(
        &format!("/accounts/{account_id}/workers/scripts"),
        "Workers Scripts Write probe",
    )
    .await?;
    api.get::<Value>(
        &format!("/accounts/{account_id}/access/organizations"),
        "Access organization probe",
    )
    .await?;
    api.get::<Value>(
        &format!("/accounts/{account_id}/access/identity_providers"),
        "Access IdP probe",
    )
    .await?;
    api.get::<Value>(
        &format!("/accounts/{account_id}/access/apps"),
        "Access apps probe",
    )
    .await?;
    api.get::<Value>(
        &format!("/accounts/{account_id}/access/service_tokens"),
        "Access service-token probe",
    )
    .await?;
    api.get::<Value>(
        &format!("/accounts/{account_id}/storage/kv/namespaces?per_page=1000"),
        "Workers KV probe",
    )
    .await?;
    api.get::<Value>(
        &format!("/accounts/{account_id}/cfd_tunnel?is_deleted=false"),
        "Cloudflare Tunnel probe",
    )
    .await?;
    api.get::<Value>(
        &format!("/zones/{zone_id}/dns_records?per_page=1"),
        "DNS Write probe",
    )
    .await?;
    Ok(())
}

/// Frozen request bodies are built here so the phases read as the documented flow.
/// ARCHITECTURE.md §9: one ingress rule for this Runner's own hostname and `/r/<slug>` with
/// downstream Access validation, then the catch-all 404.
pub fn ingress(
    runner_hostname: &str,
    slug: &str,
    listen: &str,
    team_name: &str,
    runner_aud: &str,
) -> Value {
    json!({
        "config": {
            "ingress": [
                {
                    "hostname": runner_hostname,
                    "path": format!("/r/{slug}"),
                    "service": format!("http://{listen}"),
                    "originRequest": {
                        "access": { "required": true, "teamName": team_name, "audTag": [runner_aud] }
                    }
                },
                { "service": "http_status:404" }
            ]
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ingress_uses_exact_configured_listener_and_hostname() {
        let body = ingress(
            "arbitrary-runner.example.net",
            "dev",
            "127.0.0.1:43123",
            "team",
            "audience",
        );
        let rule = &body["config"]["ingress"][0];
        assert_eq!(rule["hostname"], "arbitrary-runner.example.net");
        assert_eq!(rule["path"], "/r/dev");
        assert_eq!(rule["service"], "http://127.0.0.1:43123");
    }
}
