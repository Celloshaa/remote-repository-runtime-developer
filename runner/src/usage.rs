use serde::Serialize;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const FREE_NEURONS_PER_DAY: u64 = 10_000;

#[derive(Serialize)]
pub struct UsageSnapshot {
    pub generated_at_unix_ms: u64,
    pub workers_ai_state: String,
    pub workers_ai_model: &'static str,
    pub monitoring_started_unix_ms: u64,
    pub distinct_credentials: usize,
    pub credential_roles: usize,
    pub credentials: Vec<CredentialUsage>,
}

#[derive(Serialize)]
pub struct CredentialUsage {
    pub roles: Vec<&'static str>,
    pub label: String,
    pub configured: bool,
    pub account_hint: Option<String>,
    pub token: TokenUsage,
    pub api_quota: Metric<ApiQuota>,
    pub plan: Metric<String>,
    pub workers_ai: Option<WorkersAiUsage>,
}

#[derive(Serialize)]
pub struct TokenUsage {
    pub scope: &'static str,
    pub status: &'static str,
    pub provider_status: Option<String>,
    pub expires_on: Option<String>,
    pub not_before: Option<String>,
    pub reason: Option<&'static str>,
}

#[derive(Serialize)]
pub struct Metric<T> {
    pub scope: &'static str,
    pub status: &'static str,
    pub value: Option<T>,
    pub reason: Option<&'static str>,
}

#[derive(Serialize)]
pub struct ApiQuota {
    pub used: u64,
    pub remaining: u64,
    pub limit: u64,
    pub reset_seconds: u64,
    pub window_seconds: u64,
}

#[derive(Serialize)]
pub struct ObservedAiUsage {
    pub inference_requests: u64,
    pub embedded_items: u64,
    pub metered_requests: u64,
    pub prompt_tokens: u64,
    pub neurons: f64,
    pub unmetered_requests: u64,
    pub coverage_started_unix_ms: u64,
}

#[derive(Serialize)]
pub struct WorkersAiUsage {
    pub scope: &'static str,
    pub model: &'static str,
    pub free_neurons_per_day: u64,
    pub reset_utc: &'static str,
    pub observed_today: ObservedAiUsage,
    pub account_total: Metric<u64>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn account_hint(account_id: &str) -> Option<String> {
    let account_id = account_id.trim();
    (account_id.len() >= 6).then(|| account_id[account_id.len() - 6..].to_string())
}

fn unavailable_metric<T>(scope: &'static str, reason: &'static str) -> Metric<T> {
    Metric {
        scope,
        status: "unavailable",
        value: None,
        reason: Some(reason),
    }
}

fn quota_metric(probe: &crate::observability::CloudflareCredentialProbe) -> Metric<ApiQuota> {
    match probe.quota.as_ref() {
        Some(quota) => Metric {
            scope: "credential_api_window",
            status: "available",
            value: Some(ApiQuota {
                used: quota.used,
                remaining: quota.remaining,
                limit: quota.limit,
                reset_seconds: quota.reset_seconds,
                window_seconds: quota.window_seconds,
            }),
            reason: None,
        },
        None => unavailable_metric(
            "credential_api_window",
            probe.quota_reason.unwrap_or("quota_headers_unavailable"),
        ),
    }
}

fn plan_metric(probe: &crate::observability::CloudflareCredentialProbe) -> Metric<String> {
    match probe.plan.as_ref() {
        Some(plan) => Metric {
            scope: "account",
            status: "available",
            value: Some(plan.clone()),
            reason: None,
        },
        None => unavailable_metric("account", probe.plan_reason.unwrap_or("plan_unavailable")),
    }
}

fn token_metric(probe: &crate::observability::CloudflareCredentialProbe) -> TokenUsage {
    TokenUsage {
        scope: "credential",
        status: if probe.provider_status.is_some() {
            "available"
        } else {
            "unavailable"
        },
        provider_status: probe.provider_status.clone(),
        expires_on: probe.expires_on.clone(),
        not_before: probe.not_before.clone(),
        reason: probe.token_reason,
    }
}

fn observed_for_account(
    observed: &crate::retrieval::ObservedProviderUsage,
    account_id: &str,
    monitoring_started_unix_ms: u64,
) -> ObservedAiUsage {
    let same_account = observed.account_id.eq_ignore_ascii_case(account_id);
    let day_start = now_ms() / 86_400_000 * 86_400_000;
    let coverage_started = monitoring_started_unix_ms.max(day_start);
    let current = if same_account {
        observed.clone()
    } else {
        crate::retrieval::ObservedProviderUsage::default()
    };
    ObservedAiUsage {
        inference_requests: current.requests,
        embedded_items: current.items,
        metered_requests: current.metered_requests,
        prompt_tokens: current.prompt_tokens,
        neurons: current.neurons,
        unmetered_requests: current.unmetered_requests,
        coverage_started_unix_ms: coverage_started,
    }
}

fn workers_ai_usage(
    observed: &crate::retrieval::ObservedProviderUsage,
    account_id: &str,
    monitoring_started_unix_ms: u64,
) -> WorkersAiUsage {
    WorkersAiUsage {
        scope: "developer_observed_today",
        model: crate::retrieval::MODEL,
        free_neurons_per_day: FREE_NEURONS_PER_DAY,
        reset_utc: "00:00",
        observed_today: observed_for_account(observed, account_id, monitoring_started_unix_ms),
        account_total: unavailable_metric(
            "account_total_today",
            "supported_provider_api_does_not_expose_account_total",
        ),
    }
}

fn same_credential(
    left_account: &str,
    left_token: &str,
    right_account: &str,
    right_token: &str,
) -> bool {
    left_account.eq_ignore_ascii_case(right_account) && left_token == right_token
}

struct CredentialProbeContext<'a> {
    config_dir: &'a Path,
    workers_ai: Option<&'a crate::retrieval::ObservedProviderUsage>,
    monitoring_started_unix_ms: u64,
}

async fn credential(
    context: CredentialProbeContext<'_>,
    roles: Vec<&'static str>,
    label: String,
    account_id: &str,
    token: &str,
    quota_probe: crate::observability::QuotaProbe,
) -> CredentialUsage {
    let configured = !account_id.is_empty() && !token.is_empty();
    let probe = crate::observability::cloudflare_credential_probe(
        context.config_dir,
        account_id,
        token,
        quota_probe,
    )
    .await;
    CredentialUsage {
        roles,
        label,
        configured,
        account_hint: account_hint(account_id),
        token: token_metric(&probe),
        api_quota: quota_metric(&probe),
        plan: plan_metric(&probe),
        workers_ai: context
            .workers_ai
            .map(|usage| workers_ai_usage(usage, account_id, context.monitoring_started_unix_ms)),
    }
}

pub async fn snapshot(config_dir: &Path) -> UsageSnapshot {
    let settings = crate::retrieval::load(config_dir).unwrap_or_default();
    let observed = crate::retrieval::observed_usage(config_dir);
    let state = match settings.state {
        crate::retrieval::State::Draft => "draft",
        crate::retrieval::State::ActivePrimaryOnly => "active_primary_only",
        crate::retrieval::State::ActiveWithBackup => "active_with_backup",
    }
    .to_owned();

    let owner = crate::observability::owner_cloudflare_credential(config_dir);
    let owner_is_primary = owner.as_ref().is_some_and(|(account_id, token)| {
        same_credential(
            account_id,
            token,
            &settings.primary.account_id,
            &settings.primary.api_token,
        )
    });

    let mut credentials = Vec::new();
    if let Some((account_id, token)) = owner.as_ref()
        && !owner_is_primary
    {
        credentials.push(
            credential(
                CredentialProbeContext {
                    config_dir,
                    workers_ai: None,
                    monitoring_started_unix_ms: observed.monitoring_started_unix_ms,
                },
                vec!["owner_api"],
                "Owner Cloudflare API".into(),
                account_id,
                token,
                crate::observability::QuotaProbe::Account,
            )
            .await,
        );
    }

    let mut primary_roles = vec!["workers_ai_primary"];
    if owner_is_primary {
        primary_roles.insert(0, "owner_api");
    }
    credentials.push(
        credential(
            CredentialProbeContext {
                config_dir,
                workers_ai: Some(&observed.primary),
                monitoring_started_unix_ms: observed.monitoring_started_unix_ms,
            },
            primary_roles,
            if owner_is_primary {
                "Primary Cloudflare credential".into()
            } else {
                "Workers AI primary".into()
            },
            &settings.primary.account_id,
            &settings.primary.api_token,
            crate::observability::QuotaProbe::WorkersAiModels,
        )
        .await,
    );

    for (index, account) in settings.backups.iter().enumerate() {
        credentials.push(
            credential(
                CredentialProbeContext {
                    config_dir,
                    workers_ai: Some(&observed.backup),
                    monitoring_started_unix_ms: observed.monitoring_started_unix_ms,
                },
                vec!["workers_ai_backup"],
                format!("Workers AI backup {}", index + 1),
                &account.account_id,
                &account.api_token,
                crate::observability::QuotaProbe::WorkersAiModels,
            )
            .await,
        );
    }

    let role_count = credentials.iter().map(|item| item.roles.len()).sum();
    UsageSnapshot {
        generated_at_unix_ms: now_ms(),
        workers_ai_state: state,
        workers_ai_model: crate::retrieval::MODEL,
        monitoring_started_unix_ms: observed.monitoring_started_unix_ms,
        distinct_credentials: credentials.len(),
        credential_roles: role_count,
        credentials,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_hint_is_short_and_non_secret() {
        assert_eq!(account_hint("0123456789abcdef"), Some("abcdef".into()));
        assert_eq!(account_hint("short"), None);
    }

    #[test]
    fn same_credential_requires_same_account_and_token() {
        assert!(same_credential("ABC", "secret", "abc", "secret"));
        assert!(!same_credential("ABC", "secret", "abc", "different"));
        assert!(!same_credential("ABC", "secret", "DEF", "secret"));
    }

    #[test]
    fn account_total_is_not_fabricated() {
        let usage = workers_ai_usage(
            &crate::retrieval::ObservedProviderUsage::default(),
            "account",
            1,
        );
        assert_eq!(usage.account_total.status, "unavailable");
        assert!(usage.account_total.value.is_none());
    }
}
