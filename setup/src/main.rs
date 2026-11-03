//! Windows-only Developer setup helper.
//!
//! This executable is not a general installer. The Windows installer uses `desktop-bootstrap`
//! to materialize startup authority and Developer Desktop uses `desktop-onboarding` for
//! Cloudflare provisioning. No standalone Linux/Android installation or update CLI exists.

#[cfg(not(windows))]
compile_error!("repository-setup is a Windows-only product helper");

mod access;
mod cloudflare;
mod desktop_bootstrap;
mod embedded;
mod install;
mod onboarding;
mod plan;
mod tunnel;
mod worker;

use std::path::PathBuf;

use anyhow::{Context, Result, bail};

const USAGE: &str = "usage: repository-setup <desktop-bootstrap --config-dir <dir> --install-root <dir>|desktop-onboarding --config-dir <dir>>";

#[derive(Debug, PartialEq, Eq)]
enum Action {
    DesktopBootstrap {
        config_dir: PathBuf,
        install_root: PathBuf,
    },
    DesktopOnboarding {
        config_dir: PathBuf,
    },
}

fn arguments_from<I>(arguments: I) -> Result<Action>
where
    I: IntoIterator<Item = String>,
{
    let mut arguments = arguments.into_iter();
    let command = arguments.next().context(USAGE)?;
    match command.as_str() {
        "desktop-bootstrap" => {
            if arguments.next().as_deref() != Some("--config-dir") {
                bail!(USAGE);
            }
            let config_dir = arguments.next().map(PathBuf::from).context(USAGE)?;
            if arguments.next().as_deref() != Some("--install-root") {
                bail!(USAGE);
            }
            let install_root = arguments.next().map(PathBuf::from).context(USAGE)?;
            if arguments.next().is_some() {
                bail!(USAGE);
            }
            Ok(Action::DesktopBootstrap {
                config_dir,
                install_root,
            })
        }
        "desktop-onboarding" => {
            if arguments.next().as_deref() != Some("--config-dir") {
                bail!(USAGE);
            }
            let config_dir = arguments.next().map(PathBuf::from).context(USAGE)?;
            if arguments.next().is_some() {
                bail!(USAGE);
            }
            Ok(Action::DesktopOnboarding { config_dir })
        }
        _ => bail!(USAGE),
    }
}

fn main() {
    let action = match arguments_from(std::env::args().skip(1)) {
        Ok(action) => action,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };

    let result = match action {
        Action::DesktopBootstrap {
            config_dir,
            install_root,
        } => desktop_bootstrap::run(&config_dir, &install_root),
        Action::DesktopOnboarding { config_dir } => {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .context("Windows onboarding runtime could not start");
            match runtime {
                Ok(runtime) => runtime.block_on(onboarding::run(&config_dir)),
                Err(error) => Err(error),
            }
        }
    };

    if let Err(error) = result {
        eprintln!("\nWindows setup helper failed: {error:#}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_exposes_only_windows_bootstrap_and_onboarding() {
        assert!(matches!(
            arguments_from([
                "desktop-bootstrap".into(),
                "--config-dir".into(),
                "C:\\state".into(),
                "--install-root".into(),
                "C:\\Developer".into(),
            ])
            .unwrap(),
            Action::DesktopBootstrap { .. }
        ));
        assert!(matches!(
            arguments_from([
                "desktop-onboarding".into(),
                "--config-dir".into(),
                "C:\\state".into(),
            ])
            .unwrap(),
            Action::DesktopOnboarding { .. }
        ));

        for removed in [
            Vec::<String>::new(),
            vec!["update".into()],
            vec!["edge-update".into()],
            vec!["install".into()],
            vec!["__verify-local".into()],
        ] {
            assert!(arguments_from(removed).is_err());
        }
    }
}
