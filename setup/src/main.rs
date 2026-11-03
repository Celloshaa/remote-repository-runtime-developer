//! `repository-setup`: install or forward-update one exact Repository Runtime instance.
//!
//! Fresh install is interactive. `update --instance <name>` is non-interactive and consumes
//! only the exact persisted identity/credentials of that instance. Update never invents a new deployment identity.

mod access;
mod cloudflare;
mod desktop_bootstrap;
mod embedded;
mod install;
mod onboarding;
mod operations;
mod plan;
mod prereq;
mod services;
mod terminal;
mod tunnel;
mod verify;
mod worker;

use crate::cloudflare::Cloudflare;
use crate::install::Paths;
use anyhow::{Context, Result, bail};

const USAGE: &str = "usage: repository-setup [desktop-bootstrap --config-dir <dir> --install-root <dir>|desktop-onboarding --config-dir <dir>|update --instance <instance> [--allow-release-rebase]|edge-update --instance <instance>]";

enum Action {
    Operate {
        instance: String,
        operation: operations::Operation,
    },
    Install,
    Update {
        instance: String,
        allow_release_rebase: bool,
    },
    EdgeUpdate {
        instance: String,
    },
    DesktopBootstrap {
        config_dir: std::path::PathBuf,
        install_root: std::path::PathBuf,
    },
    DesktopOnboarding {
        config_dir: std::path::PathBuf,
    },
    InternalVerifyLocal {
        listen: String,
        slug: String,
    },
}

fn arguments_from<I>(arguments: I) -> Result<Action>
where
    I: IntoIterator<Item = String>,
{
    let mut arguments = arguments.into_iter();
    let Some(command) = arguments.next() else {
        return Ok(Action::Install);
    };
    if command == "desktop-bootstrap" {
        if arguments.next().as_deref() != Some("--config-dir") {
            bail!(USAGE);
        }
        let config_dir = arguments
            .next()
            .map(std::path::PathBuf::from)
            .context(USAGE)?;
        if arguments.next().as_deref() != Some("--install-root") {
            bail!(USAGE);
        }
        let install_root = arguments
            .next()
            .map(std::path::PathBuf::from)
            .context(USAGE)?;
        if arguments.next().is_some() {
            bail!(USAGE);
        }
        return Ok(Action::DesktopBootstrap {
            config_dir,
            install_root,
        });
    }
    if command == "desktop-onboarding" {
        if arguments.next().as_deref() != Some("--config-dir") {
            bail!(USAGE);
        }
        let config_dir = arguments
            .next()
            .map(std::path::PathBuf::from)
            .context(USAGE)?;
        if arguments.next().is_some() {
            bail!(USAGE);
        }
        return Ok(Action::DesktopOnboarding { config_dir });
    }
    if command == "__verify-local" {
        if arguments.next().as_deref() != Some("--listen") {
            bail!(USAGE);
        }
        let listen = arguments.next().context(USAGE)?;
        if arguments.next().as_deref() != Some("--slug") {
            bail!(USAGE);
        }
        let slug = arguments.next().context(USAGE)?;
        if arguments.next().is_some() || !plan::valid_slug(&slug) {
            bail!(USAGE);
        }
        let address: std::net::SocketAddr = listen.parse().context(USAGE)?;
        if !matches!(address, std::net::SocketAddr::V4(v4) if *v4.ip() == std::net::Ipv4Addr::LOCALHOST && v4.port() != 0)
        {
            bail!(USAGE);
        }
        return Ok(Action::InternalVerifyLocal { listen, slug });
    }
    if !matches!(command.as_str(), "update" | "edge-update")
        || arguments.next().as_deref() != Some("--instance")
    {
        bail!(USAGE);
    }
    let instance = arguments.next().context(USAGE)?;
    if !plan::valid_instance(&instance) {
        bail!(USAGE);
    }
    let allow_release_rebase = match (command.as_str(), arguments.next().as_deref()) {
        ("update", Some("--allow-release-rebase")) => true,
        (_, None) => false,
        _ => bail!(USAGE),
    };
    if arguments.next().is_some() {
        bail!(USAGE);
    }
    Ok(if command == "update" {
        Action::Update {
            instance,
            allow_release_rebase,
        }
    } else if allow_release_rebase {
        bail!(USAGE)
    } else {
        Action::EdgeUpdate { instance }
    })
}

fn main() {
    let operational = std::env::args().next().is_some_and(|path| {
        std::path::Path::new(&path)
            .file_stem()
            .is_some_and(|name| name == "developer")
    });
    let parsed = if operational {
        operations::parse(std::env::args().skip(1)).map(|(instance, operation)| Action::Operate {
            instance,
            operation,
        })
    } else {
        arguments_from(std::env::args().skip(1))
    };
    let action = match parsed {
        Ok(action) => action,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("setup cannot start: {error}");
            std::process::exit(1);
        }
    };
    let result = match action {
        Action::Operate {
            instance,
            operation,
        } => runtime.block_on(operations::run(instance, operation)),
        Action::Install => runtime.block_on(setup()),
        Action::Update {
            instance,
            allow_release_rebase,
        } => runtime.block_on(update(instance, allow_release_rebase)),
        Action::EdgeUpdate { instance } => runtime.block_on(edge_update(instance)),
        Action::DesktopBootstrap {
            config_dir,
            install_root,
        } => desktop_bootstrap::run(&config_dir, &install_root),
        Action::DesktopOnboarding { config_dir } => runtime.block_on(onboarding::run(&config_dir)),
        Action::InternalVerifyLocal { listen, slug } => {
            runtime.block_on(verify::probe_local_runtime(&listen, &slug))
        }
    };
    if let Err(error) = result {
        eprintln!(
            "\n{} failed: {error:#}",
            if operational {
                "Developer command"
            } else {
                "setup"
            }
        );
        std::process::exit(1);
    }
}

async fn bootstrap(
    repair_mode: prereq::RepairMode,
) -> Result<(prereq::Environment, prereq::Prerequisites)> {
    embedded::require_packaged()?;
    let environment = prereq::detect()?;
    prereq::escalate(&environment)?;
    let prerequisites = prereq::ensure(&environment, repair_mode).await?;
    Ok((environment, prerequisites))
}

async fn setup() -> Result<()> {
    terminal::line(&format!(
        "Remote Repository Runtime {} setup",
        embedded::RELEASE
    ));
    let (environment, prerequisites) = bootstrap(prereq::RepairMode::Prompt).await?;

    terminal::heading("Cloudflare");
    let account_id = terminal::prompt("Cloudflare Account ID", None)?;
    let token = terminal::prompt_secret("Cloudflare API token")?;
    let api = Cloudflare::new(token.clone())?;
    cloudflare::verify_token(&api, &account_id).await?;
    let account = cloudflare::account_name(&api, &account_id).await?;
    terminal::line(&format!("Account: {account}"));

    let instance = plan::choose_instance(&environment)?;
    let paths = Paths::resolve(&environment.home, &instance);
    let existing = paths.read_install()?;
    let zone = plan::choose_zone(&api, &account_id, existing.as_ref()).await?;
    cloudflare::preflight(&api, &account_id, &zone.id).await?;

    let plan = plan::decide(&api, &environment, zone, instance, existing.as_ref()).await?;
    if !plan::confirm(&plan)? {
        terminal::line("Stopped before the first change. Nothing was created.");
        return Ok(());
    }
    let install = plan::persist(&paths, &plan, &account_id, &token, existing.as_ref())?;

    let _existing_worker = worker::guard_release(&api, &account_id, &plan).await?;
    tunnel::preflight(
        &api,
        &account_id,
        &plan,
        existing.as_ref().map(|install| install.tunnel_id.as_str()),
        None,
    )
    .await?;

    terminal::heading("Provisioning Cloudflare.");
    let access = access::ensure(&api, &account_id, &plan).await?;
    let credential = tunnel::ensure(&api, &account_id, &plan, &access, None).await?;
    let install = install::Install {
        tunnel_id: credential.tunnel_id.clone(),
        ..install
    };
    paths
        .write_install(&install)
        .context("cannot record the dedicated Tunnel identity")?;

    worker::ensure(
        &api,
        &account_id,
        &token,
        &plan,
        &access,
        &credential.tunnel_id,
    )
    .await?;

    services::install(
        &environment,
        &prerequisites,
        &paths,
        &plan,
        &credential.token,
    )?;
    verify::run(&api, &environment, &plan, &install).await
}

async fn edge_update(instance: String) -> Result<()> {
    terminal::line(&format!(
        "Remote Repository Runtime {} Edge-only update",
        embedded::RELEASE
    ));
    embedded::require_edge_packaged()?;
    let environment = prereq::detect()?;
    let paths = Paths::resolve(&environment.home, &instance);
    let installed = paths
        .read_install()?
        .with_context(|| format!("EdgeUpdateTargetNotFound: no existing instance {instance:?}"))?;
    if installed.instance != instance {
        bail!("stored instance identity does not match requested Edge update instance");
    }
    install::guard_update(&installed.release, embedded::RELEASE, false)?;
    if installed.state_version > install::current_state_version_value() {
        bail!(
            "StateVersionUnsupported: installed state {} is newer than supported {}",
            installed.state_version,
            install::current_state_version_value()
        );
    }

    let cloudflare_token = paths.read_secret(&paths.cloudflare_token)?;
    let api = Cloudflare::new(cloudflare_token.clone())?;
    cloudflare::verify_token(&api, &installed.account_id).await?;
    let zone = plan::zone_for_install(&api, &installed.account_id, &installed).await?;
    let plan = plan::from_install(&installed, zone)?;
    if !worker::guard_release(&api, &installed.account_id, &plan).await? {
        bail!("EdgeUpdateTargetMissing: the recorded Worker no longer exists");
    }

    worker::update_edge_only(
        &api,
        &installed.account_id,
        &cloudflare_token,
        &plan,
        &installed.tunnel_id,
    )
    .await?;
    terminal::line(
        "Edge-only update complete; local Runner release and services were not changed.",
    );
    Ok(())
}

async fn update(instance: String, allow_release_rebase: bool) -> Result<()> {
    terminal::line(&format!(
        "Remote Repository Runtime {} update",
        embedded::RELEASE
    ));
    let (environment, prerequisites) = bootstrap(prereq::RepairMode::Automatic).await?;
    let paths = Paths::resolve(&environment.home, &instance);
    let mut installed = paths
        .read_install()?
        .with_context(|| format!("UpdateTargetNotFound: no existing instance {instance:?}"))?;
    if installed.instance != instance {
        bail!("stored instance identity does not match requested update instance");
    }
    let cloudflare_token = paths.read_secret(&paths.cloudflare_token)?;
    let tunnel_token = paths.read_secret(&paths.tunnel_token)?;

    install::guard_update(&installed.release, embedded::RELEASE, allow_release_rebase)?;
    if installed.state_version > install::current_state_version_value() {
        bail!(
            "StateVersionUnsupported: installed state {} is newer than supported {}",
            installed.state_version,
            install::current_state_version_value()
        );
    }

    let api = Cloudflare::new(cloudflare_token.clone())?;
    cloudflare::verify_token(&api, &installed.account_id).await?;
    let zone = plan::zone_for_install(&api, &installed.account_id, &installed).await?;
    cloudflare::preflight(&api, &installed.account_id, &zone.id).await?;
    let plan = plan::from_install(&installed, zone)?;

    if !worker::guard_release(&api, &installed.account_id, &plan).await? {
        bail!("UpdateTargetMissing: the recorded Worker no longer exists");
    }
    tunnel::preflight(
        &api,
        &installed.account_id,
        &plan,
        Some(&installed.tunnel_id),
        None,
    )
    .await?;

    terminal::heading("Updating existing deployment.");
    let access = access::ensure(&api, &installed.account_id, &plan).await?;
    let credential = tunnel::ensure(
        &api,
        &installed.account_id,
        &plan,
        &access,
        Some(&tunnel_token),
    )
    .await?;
    if credential.tunnel_id != installed.tunnel_id {
        bail!("TunnelIdentityChanged: update resolved a different Tunnel ID");
    }

    installed.state_version = install::current_state_version_value();
    paths.write_install(&installed)?;
    services::stop_instance(&environment, &instance)?;
    services::install(&environment, &prerequisites, &paths, &plan, &tunnel_token)
        .context("local candidate service cutover failed before Worker update")?;
    verify::run_local(&environment, &plan)
        .await
        .context("local candidate verification failed before Worker update")?;

    worker::ensure(
        &api,
        &installed.account_id,
        &cloudflare_token,
        &plan,
        &access,
        &installed.tunnel_id,
    )
    .await?;

    verify::run(&api, &environment, &plan, &installed)
        .await
        .context("updated deployment verification failed")?;

    installed.release = embedded::RELEASE.to_string();
    installed.state_version = install::current_state_version_value();
    paths
        .write_install(&installed)
        .context("cannot commit updated release metadata")?;

    terminal::line(&format!(
        "Updated instance {} to release {} without resetting persistent state.",
        instance,
        embedded::RELEASE
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_distinguishes_fresh_install_and_explicit_update() {
        assert!(matches!(
            arguments_from(Vec::<String>::new()).unwrap(),
            Action::Install
        ));
        assert!(matches!(
            arguments_from(["update".into(), "--instance".into(), "developer".into()]).unwrap(),
            Action::Update { instance, allow_release_rebase: false } if instance == "developer"
        ));
        assert!(matches!(
            arguments_from(["edge-update".into(), "--instance".into(), "developer".into()]).unwrap(),
            Action::EdgeUpdate { instance } if instance == "developer"
        ));
        assert!(matches!(
            arguments_from([
                "update".into(),
                "--instance".into(),
                "developer".into(),
                "--allow-release-rebase".into(),
            ])
            .unwrap(),
            Action::Update { instance, allow_release_rebase: true } if instance == "developer"
        ));
        assert!(arguments_from(["update".into()]).is_err());
    }

    #[test]
    fn internal_local_probe_accepts_only_loopback_and_safe_slug() {
        assert!(matches!(
            arguments_from([
                "__verify-local".into(),
                "--listen".into(),
                "127.0.0.1:43123".into(),
                "--slug".into(),
                "runner-1".into(),
            ])
            .unwrap(),
            Action::InternalVerifyLocal { .. }
        ));
        assert!(
            arguments_from([
                "__verify-local".into(),
                "--listen".into(),
                "0.0.0.0:43123".into(),
                "--slug".into(),
                "runner-1".into(),
            ])
            .is_err()
        );
    }
}
