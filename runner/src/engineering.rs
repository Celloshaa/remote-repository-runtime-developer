//! Release-owned guidance and a pure proof-completeness checker. No planning or approval state.
use anyhow::{Context, Result, bail};
use serde_json::Value;

const BOOTSTRAP: &str = "Developer engineering kernel: current user requirements, repository authorities, and verified provider/protocol evidence govern. For nontrivial changes, use evidence before mutation and load the relevant Skill/workflow on demand; significant architecture uses engineering-workflow and graph evidence. Keep Shrimp as task-state authority. Preserve user work and credentials, keep unsupported constraints explicit, and run appropriate verification before completion.";

pub fn bootstrap_instructions(project: &str) -> String {
    [BOOTSTRAP, project.trim()]
        .into_iter()
        .filter(|section| !section.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub fn resource(name: &str) -> Option<&'static str> {
    match name {
        "engineering-workflow" => Some(include_str!("../../skills/engineering-workflow/SKILL.md")),
        "engineering-workflow/references/provider-native.md" => Some(include_str!(
            "../../skills/engineering-workflow/references/provider-native.md"
        )),
        "engineering-workflow/references/constraint-provenance.md" => Some(include_str!(
            "../../skills/engineering-workflow/references/constraint-provenance.md"
        )),
        "engineering-workflow/references/architecture-quality.md" => Some(include_str!(
            "../../skills/engineering-workflow/references/architecture-quality.md"
        )),
        "engineering-workflow/references/engineering-standards.md" => Some(include_str!(
            "../../skills/engineering-workflow/references/engineering-standards.md"
        )),
        "engineering-workflow/references/verification.md" => Some(include_str!(
            "../../skills/engineering-workflow/references/verification.md"
        )),
        "engineering-workflow/references/user-experience.md" => Some(include_str!(
            "../../skills/engineering-workflow/references/user-experience.md"
        )),
        "engineering-workflow/references/product-discovery.md" => Some(include_str!(
            "../../skills/engineering-workflow/references/product-discovery.md"
        )),
        "engineering-workflow/references/capability-workflows.md" => Some(include_str!(
            "../../skills/engineering-workflow/references/capability-workflows.md"
        )),
        _ => None,
    }
}

const PROVENANCE: &[&str] = &[
    "EXPLICIT_PRODUCT_REQUIREMENT",
    "PROVIDER_CONTRACT",
    "STANDARD_REQUIREMENT",
    "SECURITY_OR_CORRECTNESS_INVARIANT",
    "MEASURED_CAPACITY",
    "CALLER_SELECTED_BOUNDARY",
];

const DISCIPLINES: &[&str] = &[
    "business",
    "product",
    "domain/user evidence",
    "UX research",
    "UX/UI",
    "requirements",
    "architecture",
    "AI/data",
    "security",
    "privacy",
    "QA/evaluation",
    "operations/reliability",
    "cost/viability",
    "implementation",
    "traceability",
];
const FACT_KINDS: &[&str] = &[
    "OWNER_DECISION",
    "PROJECT_FACT",
    "EXTERNAL_FACT",
    "DERIVED_ANALYSIS",
    "ASSUMPTION",
    "OPEN_QUESTION",
    "NOT_APPLICABLE",
];

fn text<'a>(value: &'a Value, field: &str) -> Result<&'a str> {
    value
        .get(field)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .with_context(|| format!("engineering evidence requires nonempty {field}"))
}

fn array<'a>(value: &'a Value, field: &str) -> Result<&'a Vec<Value>> {
    value.get(field).and_then(Value::as_array).with_context(|| {
        format!("engineering evidence requires {field} array (empty only when inapplicable)")
    })
}

/// Checks declared proof presence and constraint provenance; never certifies semantic truth.
pub fn verify(record: &Value) -> Result<()> {
    if let Some(ui) = record.get("user_experience") {
        for field in [
            "task_flow",
            "states",
            "accessibility",
            "rendered_verification",
            "research_basis",
        ] {
            text(ui, field)?;
        }
    }
    if let Some(discovery) = record.get("discovery") {
        let mut covered = std::collections::BTreeSet::new();
        for entry in array(discovery, "coverage")? {
            let discipline = text(entry, "discipline")?;
            if !DISCIPLINES.contains(&discipline) || !covered.insert(discipline) {
                bail!("discovery coverage requires each recognized discipline exactly once");
            }
            if !["relevant", "open", "not-applicable"].contains(&text(entry, "status")?) {
                bail!("discovery coverage requires relevant, open or not-applicable status");
            }
            text(entry, "evidence")?;
        }
        if covered.len() != DISCIPLINES.len() {
            bail!("discovery coverage omitted a required discipline");
        }
        let facts = array(discovery, "facts")?;
        if facts.is_empty() {
            bail!("discovery requires classified facts or explicit unknowns");
        }
        for fact in facts {
            if !FACT_KINDS.contains(&text(fact, "kind")?) {
                bail!("unrecognized discovery fact kind");
            }
            text(fact, "statement")?;
            text(fact, "evidence")?;
        }
        text(discovery, "traceability")?;
    }
    for field in [
        "decision",
        "provider_reconnaissance",
        "selection",
        "disconfirming_evidence",
    ] {
        text(record, field)?;
    }
    let requirements = array(record, "requirements")?;
    if requirements.is_empty() {
        bail!("decision requires a verified requirement");
    }
    for requirement in requirements {
        let kind = text(requirement, "kind")?;
        if !PROVENANCE.contains(&kind) {
            bail!(
                "requirement kind {kind} is not binding provenance; preferences cannot become requirements"
            );
        }
        text(requirement, "statement")?;
        text(requirement, "evidence")?;
    }
    let alternatives = array(record, "alternatives")?;
    for alternative in alternatives {
        text(alternative, "approach")?;
        text(alternative, "tradeoff")?;
        text(alternative, "evidence")?;
    }
    if alternatives.is_empty() || record.get("alternatives_not_applicable").is_some() {
        text(record, "alternatives_not_applicable")?;
    }
    let qualities = array(record, "quality_attributes")?;
    if qualities.is_empty()
        || qualities
            .iter()
            .any(|v| v.as_str().is_none_or(|s| s.trim().is_empty()))
    {
        bail!("decision requires relevant quality attributes");
    }
    for constraint in array(record, "constraints")? {
        let provenance = text(constraint, "provenance")?;
        if !PROVENANCE.contains(&provenance) {
            bail!(
                "constraint provenance {provenance} is unsupported; remove arbitrary constraints"
            );
        }
        for field in ["subject", "value", "evidence", "necessity"] {
            text(constraint, field)?;
        }
    }
    let verification = record
        .get("verification")
        .context("engineering evidence requires verification")?;
    text(verification, "source")?;
    match text(record, "claim")? {
        "source" => {}
        "package" => {
            text(verification, "package")?;
        }
        "deployment" => {
            text(verification, "package")?;
            text(verification, "deployment")?;
        }
        "live" | "production-ready" => {
            for field in ["package", "deployment", "live"] {
                text(verification, field)?;
            }
        }
        other => bail!("unsupported verification claim {other}"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn record() -> Value {
        json!({"decision":"Use provider reconciliation polling", "requirements":[{"kind":"PROVIDER_CONTRACT","statement":"Recover events missing during disconnect","evidence":"Provider documented reconciliation endpoint"}],"provider_reconnaissance":"Events omit disconnected updates; reconciliation endpoint supports hydration", "alternatives":[{"approach":"Events alone","tradeoff":"Missed updates cannot recover","evidence":"Provider disconnected-event contract"},{"approach":"Events plus reconciliation","tradeoff":"One read after reconnect","evidence":"Provider reconciliation contract"}],"quality_attributes":["correctness","recoverability"],"selection":"Reconcile on reconnect", "disconfirming_evidence":"Full event replay would eliminate the read; provider supplies no replay", "constraints":[],"claim":"source","verification":{"source":"Disconnected-event fixture proves missing updates recover"}})
    }
    #[test]
    fn alternatives_compare_against_selection_or_explain_absence() {
        let mut value = record();
        value["alternatives"].as_array_mut().unwrap().truncate(1);
        verify(&value).unwrap();
        value["alternatives"] = json!([]);
        assert!(verify(&value).is_err());
        value["alternatives_not_applicable"] =
            json!("Provider contract fixes this operation; no other complete approach exists");
        verify(&value).unwrap();
        value["alternatives_not_applicable"] = json!("   ");
        assert!(verify(&value).is_err());
        value["alternatives_not_applicable"] = json!(17);
        assert!(verify(&value).is_err());
        value = record();
        value["alternatives"][0]["evidence"] = json!("  ");
        assert!(verify(&value).is_err());
        value["alternatives"] = json!(["another approach"]);
        assert!(verify(&value).is_err());
    }
    #[test]
    fn accepts_reconciliation_and_rejects_arbitrary_constraints() {
        let mut value = record();
        verify(&value).unwrap();
        value["constraints"] = json!([{"subject":"poll interval","value":"1 second","provenance":"IMPLEMENTATION_PREFERENCE","evidence":"habit","necessity":"convenience"}]);
        assert!(verify(&value).is_err());
        value["constraints"][0]["provenance"] = json!("PROVIDER_CONTRACT");
        value["constraints"][0]["evidence"] =
            json!("Provider contract requires one reconciliation per second");
        verify(&value).unwrap();
    }
    #[test]
    fn missing_evidence_and_source_only_readiness_fail() {
        let mut value = record();
        value["requirements"][0]["evidence"] = json!("");
        assert!(verify(&value).is_err());
        value = record();
        value["claim"] = json!("production-ready");
        assert!(verify(&value).is_err());
    }
    #[test]
    fn bootstrap_and_references_are_independent_of_installed_skill_membership() {
        let bootstrap = bootstrap_instructions("project instructions");
        assert!(bootstrap.contains("project instructions"));
        assert!(!bootstrap.contains("discover_tools"));
        assert!(bootstrap.contains("Shrimp"));
        assert!(resource("engineering-workflow").is_some());
        assert!(resource("engineering-workflow/references/engineering-standards.md").is_some());
        assert!(resource("engineering-workflow/references/user-experience.md").is_some());
        assert!(resource("engineering-workflow/references/product-discovery.md").is_some());
        assert!(resource("engineering-workflow/../CORE.md").is_none());
    }
    #[test]
    fn declared_discovery_and_user_experience_require_complete_evidence() {
        let mut value = record();
        value["discovery"] = json!({"coverage":DISCIPLINES.iter().map(|d| json!({"discipline":d,"status":"not-applicable","evidence":"Existing authority evaluated this concern; no changed responsibility in this slice"})).collect::<Vec<_>>(),"facts":[{"kind":"OWNER_DECISION","statement":"Use existing task authority","evidence":"Current explicit owner instruction"}],"traceability":"Owner need -> requirement -> existing Shrimp task -> focused tests"});
        value["user_experience"] = json!({"task_flow":"Open repository -> inspect readiness","states":"Ready, stale, missing and unknown","accessibility":"Keyboard and named status","rendered_verification":"Candidate browser observations","research_basis":"Explicit owner requirement; expert analysis, no user research"});
        verify(&value).unwrap();
        let complete = value.clone();
        value["discovery"]["coverage"].as_array_mut().unwrap().pop();
        assert!(verify(&value).is_err());
        value = complete.clone();
        value["discovery"]["facts"][0]["kind"] = json!("reasonable default");
        assert!(verify(&value).is_err());
        value = complete;
        value["user_experience"]["rendered_verification"] = json!("  ");
        assert!(verify(&value).is_err());
    }
}
