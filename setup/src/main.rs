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

const USAGE: &str = "usage: repository-setup <desktop-readiness|desktop-bootstrap --config-dir <dir> --install-root <dir> [--media-root <dir>] [--jobs-root <dir>] [--temp-root <dir>] [--workspaces-root <dir>] [--browser-profile-root <dir>] [--webview-profile-root <dir>]|desktop-onboarding --config-dir <dir>>";

#[derive(Debug, PartialEq, Eq)]
enum Action {
    Bootstrap {
        config_dir: PathBuf,
        install_root: PathBuf,
        media_root: Option<PathBuf>,
        relocation: Box<desktop_bootstrap::RelocationRoots>,
    },
    Readiness {
        config_dir: PathBuf,
        install_root: PathBuf,
        media_root: Option<PathBuf>,
        relocation: Box<desktop_bootstrap::RelocationRoots>,
    },
    Onboarding {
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
        "desktop-bootstrap" | "desktop-readiness" => {
            let readiness = command == "desktop-readiness";
            if arguments.next().as_deref() != Some("--config-dir") {
                bail!(USAGE);
            }
            let config_dir = arguments.next().map(PathBuf::from).context(USAGE)?;
            if arguments.next().as_deref() != Some("--install-root") {
                bail!(USAGE);
            }
            let install_root = arguments.next().map(PathBuf::from).context(USAGE)?;
            let mut media_root = None;
            let mut relocation = desktop_bootstrap::RelocationRoots::default();
            while let Some(flag) = arguments.next() {
                let value = arguments.next().map(PathBuf::from).context(USAGE)?;
                if flag == "--media-root" {
                    if media_root.replace(value).is_some() {
                        bail!("duplicate media root option");
                    }
                    continue;
                }
                let slot = match flag.as_str() {
                    "--jobs-root" => &mut relocation.jobs,
                    "--temp-root" => &mut relocation.temp,
                    "--workspaces-root" => &mut relocation.workspaces,
                    "--browser-profile-root" => &mut relocation.browser_profile,
                    "--webview-profile-root" => &mut relocation.webview_profile,
                    _ => bail!(USAGE),
                };
                if slot.replace(value).is_some() {
                    bail!("duplicate relocation root option {flag}");
                }
            }
            if readiness {
                Ok(Action::Readiness {
                    config_dir,
                    install_root,
                    media_root,
                    relocation: Box::new(relocation),
                })
            } else {
                Ok(Action::Bootstrap {
                    config_dir,
                    install_root,
                    media_root,
                    relocation: Box::new(relocation),
                })
            }
        }
        "desktop-onboarding" => {
            if arguments.next().as_deref() != Some("--config-dir") {
                bail!(USAGE);
            }
            let config_dir = arguments.next().map(PathBuf::from).context(USAGE)?;
            if arguments.next().is_some() {
                bail!(USAGE);
            }
            Ok(Action::Onboarding { config_dir })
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
        Action::Bootstrap {
            config_dir,
            install_root,
            media_root,
            relocation,
        } => desktop_bootstrap::run(
            &config_dir,
            &install_root,
            media_root.as_deref(),
            &relocation,
        ),
        Action::Readiness {
            config_dir,
            install_root,
            media_root,
            relocation,
        } => desktop_bootstrap::readiness(
            &config_dir,
            &install_root,
            media_root.as_deref(),
            &relocation,
        ),
        Action::Onboarding { config_dir } => {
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
    fn cli_exposes_windows_readiness_bootstrap_and_onboarding() {
        assert!(matches!(
            arguments_from([
                "desktop-bootstrap".into(),
                "--config-dir".into(),
                "C:\\state".into(),
                "--install-root".into(),
                "C:\\Developer".into(),
            ])
            .unwrap(),
            Action::Bootstrap { .. }
        ));
        assert!(matches!(
            arguments_from([
                "desktop-readiness".into(),
                "--config-dir".into(),
                "C:\\state".into(),
                "--install-root".into(),
                "C:\\Developer".into(),
            ])
            .unwrap(),
            Action::Readiness { .. }
        ));
        assert!(matches!(
            arguments_from([
                "desktop-bootstrap".into(),
                "--config-dir".into(),
                "C:\\state".into(),
                "--install-root".into(),
                "C:\\Developer".into(),
                "--media-root".into(),
                "D:\\DeveloperMedia".into(),
                "--jobs-root".into(),
                "D:\\jobs".into(),
                "--temp-root".into(),
                "E:\\temp".into(),
                "--browser-profile-root".into(),
                "F:\\browser-profile".into(),
                "--webview-profile-root".into(),
                "G:\\webview-profile".into(),
            ])
            .unwrap(),
            Action::Bootstrap { media_root, relocation, .. }
                if media_root == Some(PathBuf::from("D:\\DeveloperMedia"))
                    && relocation.jobs == Some(PathBuf::from("D:\\jobs"))
                    && relocation.temp == Some(PathBuf::from("E:\\temp"))
                    && relocation.browser_profile == Some(PathBuf::from("F:\\browser-profile"))
                    && relocation.webview_profile == Some(PathBuf::from("G:\\webview-profile"))
        ));
        assert!(matches!(
            arguments_from([
                "desktop-onboarding".into(),
                "--config-dir".into(),
                "C:\\state".into(),
            ])
            .unwrap(),
            Action::Onboarding { .. }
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
