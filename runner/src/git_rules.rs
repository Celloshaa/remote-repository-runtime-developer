//! One Git-common-directory rules authority. The pre-push hook is a client guard,
//! not a server security boundary: Git's --no-verify can bypass it.
use std::{fs::{self, File, OpenOptions}, io::{Read, Write}, path::{Path, PathBuf}, process::{Command, Stdio}};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

pub(crate) const HOOK: &str = "#!/bin/sh\nexec /opt/developer/current/developer git-rules check-pre-push \"$@\"\n";

fn adapter() -> Result<String> {
    #[cfg(not(test))] { Ok(HOOK.to_owned()) }
    // Unit tests have a Rust test executable, not the release CLI. Route Git's
    // real stdin through its child-test entry into the identical evaluator.
    #[cfg(test)] { Ok(format!("#!/bin/sh\nexec env DEVELOPER_GIT_RULES_TEST_HOOK=1 '{}' --exact git_rules::tests::git_rules_hook_process --nocapture\n", std::env::current_exe()?.to_string_lossy().replace('\'', "'\"'\"'"))) }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ruleset {
    pub version: u8,
    pub branches: Vec<BranchRule>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BranchRule {
    pub selector: Selector,
    pub creation_bases: Vec<String>,
    pub protected: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum Selector {
    Exact(Exact),
    Pattern(Pattern),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Exact { pub exact: String }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pattern { pub pattern: String }

fn git(root: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new(crate::platform::git_program(None)).current_dir(root)
        .args(args).stdin(Stdio::null()).stderr(Stdio::null()).output()?;
    if !output.status.success() { bail!("Git rules could not resolve repository/ref state"); }
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}
fn branch_name(value: &str) -> Result<()> {
    if value.starts_with('-') || git(Path::new("."), &["check-ref-format", "--branch", value])? != value {
        bail!("invalid exact Git branch name");
    }
    Ok(())
}
fn pattern(value: &str) -> Result<regex::Regex> {
    if !value.starts_with('^') || !value.ends_with('$') { bail!("branch patterns must be anchored with ^ and $"); }
    regex::Regex::new(&format!(r"\A(?:{value})\z")).context("invalid branch pattern")
}
impl Selector {
    fn matches(&self, branch: &str) -> Result<bool> {
        Ok(match self { Self::Exact(v) => v.exact == branch, Self::Pattern(v) => pattern(&v.pattern)?.is_match(branch) })
    }
    fn label(&self) -> &str { match self { Self::Exact(v) => &v.exact, Self::Pattern(v) => &v.pattern } }
}
impl Ruleset {
    pub(crate) fn unrestricted() -> Self {
        Self { version: 1, branches: vec![BranchRule { selector: Selector::Pattern(Pattern { pattern: "^.+$".into() }), creation_bases: vec![], protected: false }] }
    }
    pub(crate) fn validate(&self) -> Result<()> {
        if self.version != 1 || self.branches.is_empty() { bail!("Git rules require version 1 and at least one branch rule"); }
        for rule in &self.branches {
            match &rule.selector {
                Selector::Exact(v) => branch_name(&v.exact)?,
                Selector::Pattern(v) => { pattern(&v.pattern)?; }
            }
            let mut bases = std::collections::BTreeSet::new();
            for base in &rule.creation_bases {
                branch_name(base)?;
                if !bases.insert(base) { bail!("duplicate creation base"); }
            }
        }
        self.validate_selector_languages()?;
        for rule in &self.branches {
            for base in &rule.creation_bases { self.rule(base).context("creation base is not an allowed branch")?; }
        }
        // Same bootstrap bound as repository policy: both are rendered into model context.
        if serde_json::to_vec_pretty(self)?.len() > crate::repository_policy::MAX_BYTES { bail!("Git rules exceed the 32 KiB repository instruction boundary"); }
        Ok(())
    }
    // Explore the regex engine's finite state graph once at installation. This
    // proves selectors disjoint, including regex/regex overlap, without samples
    // or a second rule evaluator. Empty-only selector languages are unusable.
    fn validate_selector_languages(&self) -> Result<()> {
        use regex_automata::{dfa::{dense, Automaton}, Input, MatchKind, Anchored};
        use std::collections::{HashSet, VecDeque};
        let patterns = self.branches.iter().map(|rule| match &rule.selector {
            Selector::Exact(v) => format!(r"\A(?:{})\z", regex::escape(&v.exact)),
            Selector::Pattern(v) => format!(r"\A(?:{})\z", v.pattern),
        }).collect::<Vec<_>>();
        let dfa = dense::Builder::new().configure(dense::Config::new().match_kind(MatchKind::All))
            .build_many(&patterns).context("branch selectors cannot be validated")?;
        let start = dfa.start_state_forward(&Input::new(b"").anchored(Anchored::Yes))?;
        let mut visited = HashSet::from([(start, false)]);
        let mut queue = VecDeque::from([(start, false)]);
        let mut matched = vec![false; patterns.len()];
        while let Some((state, nonempty)) = queue.pop_front() {
            let end = dfa.next_eoi_state(state);
            if nonempty && dfa.is_match_state(end) {
                if dfa.match_len(end) != 1 { bail!("ambiguous branch selectors"); }
                matched[dfa.match_pattern(end, 0).as_usize()] = true;
            }
            for byte in 0..=u8::MAX {
                let next = dfa.next_state(state, byte);
                if !dfa.is_dead_state(next) && visited.insert((next, true)) { queue.push_back((next, true)); }
            }
        }
        if matched.contains(&false) { bail!("branch selector cannot match a non-empty name"); }
        Ok(())
    }
    fn rule(&self, branch: &str) -> Result<&BranchRule> {
        branch_name(branch)?;
        let mut matches = self.branches.iter().filter_map(|rule| match rule.selector.matches(branch) { Ok(true) => Some(Ok(rule)), Ok(false) => None, Err(e) => Some(Err(e)) });
        let rule = matches.next().context("branch is not allowed by repository Git rules")??;
        if matches.next().is_some() { bail!("branch matches ambiguous repository Git rules"); }
        Ok(rule)
    }
    pub(crate) fn check_branch(&self, root: &Path, branch: &str, base: Option<&str>) -> Result<()> {
        let rule = self.rule(branch)?;
        if let Some(base) = base && !rule.creation_bases.is_empty() {
            let resolved = git(root, &["rev-parse", "--symbolic-full-name", "--verify", "--end-of-options", base])?;
            let name = resolved.strip_prefix("refs/heads/").context("creation requires a permitted local branch base, not an anonymous commit")?;
            if !rule.creation_bases.iter().any(|allowed| allowed == name) { bail!("branch creation base is not permitted by repository Git rules"); }
        }
        Ok(())
    }
    pub(crate) fn summary(&self) -> String {
        let entries = self.branches.iter().map(|r| format!("{} (create from {}; {})", r.selector.label(), if r.creation_bases.is_empty() { "any explicit base".into() } else { r.creation_bases.join(", ") }, if r.protected { "deletion protected" } else { "deletion allowed" })).collect::<Vec<_>>().join("; ");
        format!("Repository Git rules: {entries}. Publication is same-branch and fast-forward only. The pre-push hook is a client guard; --no-verify bypasses it and is not the supported publication path.")
    }
    pub(crate) fn check_pre_push(&self, root: &Path, input: &str) -> Result<()> {
        for line in input.lines() {
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.len() != 4 { bail!("invalid Git pre-push input"); }
            let [local_ref, local_sha, remote_ref, remote_sha] = fields.as_slice() else { unreachable!() };
            if ![local_sha, remote_sha].iter().all(|sha| matches!(sha.len(), 40 | 64) && sha.bytes().all(|b| b.is_ascii_hexdigit())) { bail!("invalid Git pre-push object identity"); }
            let branch = remote_ref.strip_prefix("refs/heads/").context("only branch publication is supported")?;
            let rule = self.rule(branch)?;
            if local_sha.bytes().all(|b| b == b'0') {
                if rule.protected { bail!("repository Git rules protect this branch from deletion"); }
                continue;
            }
            if local_ref != remote_ref { bail!("cross-branch publication is not allowed"); }
            if git(root, &["symbolic-ref", "--quiet", "HEAD"])? != *local_ref { bail!("publish only the current Workspace branch"); }
            if !remote_sha.bytes().all(|b| b == b'0') {
                let status = Command::new(crate::platform::git_program(None)).current_dir(root)
                    .args(["merge-base", "--is-ancestor", remote_sha, local_sha]).stderr(Stdio::null()).status()?;
                if !status.success() { bail!("remote branch is behind/diverged or its commit is unavailable; fetch and inspect before publication"); }
            }
        }
        Ok(())
    }
}

fn normal(path: &Path, directory: bool) -> Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() || (directory && !metadata.is_dir()) || (!directory && !metadata.is_file()) { bail!("Git rules paths must be regular files/directories, not symlinks"); }
    Ok(())
}
fn directory(root: &Path) -> Result<PathBuf> {
    let common = fs::canonicalize(git(root, &["rev-parse", "--path-format=absolute", "--git-common-dir"])?)?;
    let directory = common.join("developer");
    match fs::create_dir(&directory) { Ok(()) => {}, Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}, Err(e) => return Err(e.into()) }
    normal(&directory, true)?;
    Ok(directory)
}
fn lock(directory: &Path) -> Result<File> {
    let path = directory.join("ruleset.lock");
    if path.symlink_metadata().is_ok() { normal(&path, false)?; }
    let file = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(path)?;
    file.lock()?;
    Ok(file)
}
fn atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if path.symlink_metadata().is_ok() { normal(path, false)?; }
    let temporary = path.with_file_name(format!(".git-rules-{}", uuid::Uuid::new_v4()));
    let result = (|| {
        let mut file = OpenOptions::new().write(true).create_new(true).open(&temporary)?;
        file.write_all(bytes)?; file.sync_all()?;
        crate::platform::replace_file(&temporary, path)?;
        Ok(())
    })();
    let _ = fs::remove_file(temporary);
    result
}
fn install_hook(root: &Path, directory: &Path) -> Result<()> {
    let hooks = directory.join("hooks");
    if !hooks.exists() { fs::create_dir(&hooks)?; }
    normal(&hooks, true)?;
    let path = hooks.join("pre-push");
    atomic(&path, adapter()?.as_bytes())?;
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?; }
    git(root, &["config", "--local", "core.hooksPath", hooks.to_str().context("Git hook path is not UTF-8")?])?;
    if git(root, &["config", "--path", "--get", "core.hooksPath"])? != hooks.to_string_lossy() { bail!("a worktree hook override conflicts with the shared Developer hook; remove that override explicitly before retrying set_git_ruleset"); }
    Ok(())
}
fn verify_hook(root: &Path, directory: &Path) -> Result<()> {
    let hooks = directory.join("hooks"); normal(&hooks, true)?;
    let path = hooks.join("pre-push"); normal(&path, false)?;
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt;
        if fs::metadata(&path)?.permissions().mode() & 0o777 != 0o755 { bail!("Developer pre-push hook is not executable as installed; use set_git_ruleset to repair it"); }
    }
    if fs::metadata(&path)?.len() != adapter()?.len() as u64 { bail!("Developer pre-push hook content is inconsistent; use set_git_ruleset to repair it"); }
    if git(root, &["config", "--path", "--get", "core.hooksPath"])? != hooks.to_string_lossy() || fs::read_to_string(path)? != adapter()? { bail!("Developer Git hook configuration is inconsistent; use set_git_ruleset to reinstall it explicitly"); }
    Ok(())
}
pub(crate) fn load(root: &Path) -> Result<Ruleset> { load_installed(root, false) }

fn load_installed(root: &Path, onboarding: bool) -> Result<Ruleset> {
    let directory = directory(root)?; let _lock = lock(&directory)?;
    let path = directory.join("ruleset.json");
    if !path.exists() {
        if !onboarding && Command::new(crate::platform::git_program(None)).current_dir(root).args(["config", "--get", "core.hooksPath"]).output()?.status.success() { bail!("existing Git hooks require explicit migration through set_git_ruleset"); }
        let rules = Ruleset::unrestricted();
        install_hook(root, &directory)?;
        atomic(&path, &serde_json::to_vec_pretty(&rules)?)?;
    }
    normal(&path, false)?;
    let mut bytes = vec![];
    File::open(path)?.take((crate::repository_policy::MAX_BYTES + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > crate::repository_policy::MAX_BYTES { bail!("Git rules exceed the 32 KiB repository instruction boundary"); }
    let rules: Ruleset = serde_json::from_slice(&bytes).context("invalid repository Git rules")?;
    rules.validate()?; verify_hook(root, &directory)?;
    Ok(rules)
}
pub(crate) fn set(root: &Path, rules: Ruleset) -> Result<Ruleset> {
    rules.validate()?;
    let directory = directory(root)?; let _lock = lock(&directory)?;
    install_hook(root, &directory)?;
    atomic(&directory.join("ruleset.json"), &serde_json::to_vec_pretty(&rules)?)?;
    Ok(rules)
}
pub(crate) fn command(arguments: &[String]) -> Result<()> {
    if arguments.len() != 4 || arguments[1] != "check-pre-push" { bail!("usage: developer git-rules check-pre-push <remote-name> <remote-url>"); }
    let root = std::env::current_dir()?;
    let mut input = String::new(); std::io::stdin().read_to_string(&mut input)?;
    load(&root)?.check_pre_push(&root, &input)
}

/// Upgrade existing registered Git Projects through the same initialization path.
/// Non-Git legacy Projects remain usable, without pretending to have Git rules.
pub(crate) fn initialize_if_git(root: &Path) -> Result<Option<Ruleset>> {
    if root.join(".git").exists() { Ok(Some(load(root)?)) } else { Ok(None) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn command(root: &Path, args: &[&str]) -> String {
        let output = Command::new("git").current_dir(root).args(args).output().unwrap();
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).unwrap().trim().into()
    }
    fn fixture() -> PathBuf {
        let root = std::env::temp_dir().join(format!("developer-git-rules-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        command(&root, &["init", "--quiet", "--initial-branch=protected-fixture"]);
        command(&root, &["config", "user.name", "Fixture"]);
        command(&root, &["config", "user.email", "fixture@example.invalid"]);
        fs::write(root.join("tracked.txt"), b"baseline").unwrap();
        command(&root, &["add", "tracked.txt"]);
        command(&root, &["commit", "--quiet", "-m", "Fixture"]);
        root
    }
    fn restricted() -> Ruleset {
        serde_json::from_value(json!({"version":1,"branches":[
            {"selector":{"exact":"protected-fixture"},"creation_bases":[],"protected":true},
            {"selector":{"pattern":"^feature/[a-z0-9]+(?:-[a-z0-9]+)*$"},"creation_bases":["protected-fixture"],"protected":false}
        ]})).unwrap()
    }
    #[test]
    fn git_rules_shared_atomic_and_creation_contract() {
        let root = fixture();
        let default = load(&root).unwrap();
        assert_eq!(default.version, 1);
        assert_eq!(fs::read_to_string(directory(&root).unwrap().join("hooks/pre-push")).unwrap(), adapter().unwrap());
        let installed = set(&root, restricted()).unwrap();
        installed.check_branch(&root, "feature/alpha-one", Some("HEAD")).unwrap();
        for branch in ["feature/Bad", "feature/a--b", "feature/-a", "feature/a_", "unknown"] { assert!(installed.check_branch(&root, branch, Some("protected-fixture")).is_err()); }
        assert!(installed.check_branch(&root, "feature/alpha", Some(&command(&root, &["rev-parse", "HEAD"]))).is_err());
        command(&root, &["branch", "feature/other"]);
        assert!(installed.check_branch(&root, "feature/alpha", Some("feature/other")).is_err());
        let branch = root.parent().unwrap().join(format!("rules-worktree-{}", uuid::Uuid::new_v4()));
        command(&root, &["worktree", "add", "--quiet", "-b", "feature/alpha", branch.to_str().unwrap(), "protected-fixture"]);
        assert_eq!(directory(&root).unwrap(), directory(&branch).unwrap());
        assert_eq!(serde_json::to_value(load(&branch).unwrap()).unwrap(), serde_json::to_value(&installed).unwrap());
        // A branch-local tracked file cannot become an authority.
        fs::create_dir_all(branch.join(".developer")).unwrap();
        fs::write(branch.join(".developer/ruleset.json"), "not rules").unwrap();
        let before = fs::read(directory(&root).unwrap().join("ruleset.json")).unwrap();
        let mut bad = installed.clone(); bad.branches.push(bad.branches[0].clone());
        assert!(set(&root, bad).is_err());
        assert_eq!(before, fs::read(directory(&root).unwrap().join("ruleset.json")).unwrap());
        assert!(serde_json::from_value::<Ruleset>(json!({"version":1,"branches":[],"integration_edges":[]})).is_err());
        let mut bad = installed.clone(); bad.branches[1].selector = Selector::Pattern(Pattern {pattern:"[".into()});
        assert!(set(&root, bad).is_err());
        let mut ambiguous = installed.clone(); ambiguous.branches[1].selector = Selector::Pattern(Pattern {pattern:"^protected-.+$".into()});
        assert!(set(&root, ambiguous).is_err());
        let mut ambiguous = installed.clone();
        let mut overlapping = ambiguous.branches[1].clone();
        overlapping.selector = Selector::Pattern(Pattern {pattern:"^feature/[a-z]+$".into()});
        ambiguous.branches.push(overlapping);
        assert!(set(&root, ambiguous).is_err());
        let mut impossible = installed.clone();
        impossible.branches[1].selector = Selector::Pattern(Pattern {pattern:"^$".into()});
        assert!(set(&root, impossible).is_err());
        assert_eq!(before, fs::read(directory(&root).unwrap().join("ruleset.json")).unwrap());
        #[cfg(unix)] {
            use std::os::unix::fs::PermissionsExt;
            let hook = directory(&root).unwrap().join("hooks/pre-push");
            fs::set_permissions(&hook, fs::Permissions::from_mode(0o644)).unwrap();
            assert!(load(&branch).is_err());
            set(&root, installed.clone()).unwrap();
        }
        command(&root, &["config", "core.hooksPath", ".wrong-hooks"]);
        assert!(load(&branch).is_err());
        set(&root, installed).unwrap();
        load(&branch).unwrap();
        fs::remove_dir_all(&branch).unwrap(); fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn git_rules_pre_push_same_branch_protection_and_ancestry() {
        let root = fixture(); let rules = restricted(); rules.validate().unwrap();
        let initial = command(&root, &["rev-parse", "HEAD"]); let zero = "0".repeat(40);
        let update = |local: &str, sha: &str, remote: &str, old: &str| format!("{local} {sha} {remote} {old}\n");
        rules.check_pre_push(&root, &update("refs/heads/protected-fixture", &initial, "refs/heads/protected-fixture", &zero)).unwrap();
        assert!(rules.check_pre_push(&root, &update("(delete)", &zero, "refs/heads/protected-fixture", &initial)).is_err());
        assert!(rules.check_pre_push(&root, &update("refs/heads/protected-fixture", &initial, "refs/heads/feature/alpha", &zero)).is_err());
        assert!(rules.check_pre_push(&root, &update("refs/heads/unknown", &initial, "refs/heads/unknown", &zero)).is_err());
        command(&root, &["commit", "--quiet", "--allow-empty", "-m", "Next"]);
        let next = command(&root, &["rev-parse", "HEAD"]);
        rules.check_pre_push(&root, &update("refs/heads/protected-fixture", &next, "refs/heads/protected-fixture", &initial)).unwrap();
        assert!(rules.check_pre_push(&root, &update("refs/heads/protected-fixture", &initial, "refs/heads/protected-fixture", &next)).is_err());
        assert!(rules.check_pre_push(&root, "malformed\n").is_err());
        fs::remove_dir_all(root).unwrap();
    }
    // Spawned by ordinary Git pre-push in the publication regression. Only this
    // test shim replaces the executable adapter, never the evaluator or rules.
    #[test]
    fn git_rules_hook_process() {
        if std::env::var_os("DEVELOPER_GIT_RULES_TEST_HOOK").is_none() { return; }
        let root = std::env::current_dir().unwrap();
        let mut input = String::new(); std::io::stdin().read_to_string(&mut input).unwrap();
        if let Err(error) = load(&root).and_then(|rules| rules.check_pre_push(&root, &input)) {
            eprintln!("{error}"); std::process::exit(1);
        }
    }
    #[cfg(unix)]
    #[test]
    fn git_rules_active_publication_preserves_dirty_work_and_rejects_remote_advance() {
        let root = fixture(); set(&root, restricted()).unwrap();
        let remote = root.join("fixture-origin.git");
        command(&root, &["init", "--quiet", "--bare", remote.to_str().unwrap()]);
        command(&root, &["remote", "add", "origin", remote.to_str().unwrap()]);
        command(&root, &["checkout", "--quiet", "-b", "feature/alpha"]);
        let config = root.join("instance"); fs::create_dir(&config).unwrap();
        let push = |refspec: &str| Command::new("git").current_dir(&root)
            .args(["push", "origin", refspec]).output().unwrap();
        let first = crate::core::projects::publish_current_branch(&config, &root, Some("feature/alpha")).unwrap();
        assert_eq!(first["branch"], "feature/alpha");
        assert!(push("refs/heads/feature/alpha:refs/heads/feature/alpha").status.success());
        assert!(!push("refs/heads/feature/alpha:refs/heads/protected-fixture").status.success());
        command(&root, &["commit", "--quiet", "--allow-empty", "-m", "Committed"]);
        let head = command(&root, &["rev-parse", "HEAD"]);
        fs::write(root.join("untracked-wip.txt"), b"newer private WIP\0\xff").unwrap();
        let wip = fs::read(root.join("untracked-wip.txt")).unwrap();
        fs::write(root.join("tracked.txt"), b"newer tracked WIP").unwrap();
        let tracked = fs::read(root.join("tracked.txt")).unwrap();
        let index = fs::read(root.join(".git/index")).unwrap();
        assert!(push("refs/heads/feature/alpha:refs/heads/feature/alpha").status.success());
        let published = crate::core::projects::publish_current_branch(&config, &root, Some("feature/alpha")).unwrap();
        assert_eq!(published["commit"], head);
        assert_eq!(fs::read(root.join("tracked.txt")).unwrap(), tracked);
        assert_eq!(fs::read(root.join(".git/index")).unwrap(), index);
        assert_eq!(fs::read(root.join("untracked-wip.txt")).unwrap(), wip);
        assert_eq!(command(&root, &["rev-parse", "HEAD"]), head);
        // Native path must reject a remote advance, not rewrite it or require clean WIP.
        command(&root, &["commit", "--quiet", "--allow-empty", "-m", "Remote advancement fixture"]);
        assert!(push("refs/heads/feature/alpha:refs/heads/feature/alpha").status.success());
        command(&root, &["reset", "--soft", &head]); // Fixture setup only, never product publication.
        let failure = crate::core::projects::publish_current_branch(&config, &root, Some("feature/alpha")).unwrap_err();
        assert!(failure.to_string().contains("ahead or diverged"), "{failure}");
        assert_eq!(fs::read(root.join("untracked-wip.txt")).unwrap(), wip);
        assert_eq!(command(&root, &["rev-parse", "HEAD"]), head);
        fs::remove_dir_all(root).unwrap();
    }
}

/// Explicit create/clone/onboard owns installing the generic hook. Existing
/// registered repositories with bespoke hooks instead migrate through set.
pub(crate) fn onboard(root: &Path) -> Result<()> {
    if !root.join(".git").exists() { return Ok(()); }
    load_installed(root, true)?;
    Ok(())
}
