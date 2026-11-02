//! Native Linux operational commands for the installed instance. systemd and
//! cloudflared own process/transport recovery; there is no separate supervisor.
use std::collections::HashSet;
use std::fs;
use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use reqwest::Url;
use serde_json::Value;

use crate::{install::Paths, plan, services};

pub const USAGE: &str = "developer [start|proxy HOST:PORT|status|restart|stop|logs|help] [--instance NAME]\n\
    developer                 start with the normal OS route (including any Windows VPN route)\n\
    developer proxy HOST:PORT start through an external HTTP CONNECT proxy\n\
    developer proxy socks5://HOST:PORT also accepts an explicit SOCKS5 proxy\n\
    developer restart         preserve the selected connection mode and restart both services\n\
    developer status          report live Runner and Tunnel readiness";

#[derive(Debug, PartialEq)]
pub enum Operation {
    Start(Option<String>),
    Status,
    Restart,
    Stop,
    Logs,
    Help,
}

pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<(String, Operation)> {
    let mut args = arguments.into_iter();
    let mut instance = "developer".to_owned();
    let mut positional = Vec::new();
    let mut selected_instance = false;
    while let Some(arg) = args.next() {
        if arg == "--instance" && !selected_instance {
            instance = args.next().context(USAGE)?;
            selected_instance = true;
        } else {
            positional.push(arg);
        }
    }
    if !plan::valid_instance(&instance) {
        bail!("invalid instance name\n{USAGE}");
    }
    let operation = match positional
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] | ["start"] => Operation::Start(None),
        ["proxy", endpoint] => Operation::Start(Some(proxy_url(endpoint)?)),
        ["status"] => Operation::Status,
        ["restart"] => Operation::Restart,
        ["stop"] => Operation::Stop,
        ["logs"] => Operation::Logs,
        ["help"] | ["--help"] | ["-h"] => Operation::Help,
        _ => bail!(USAGE),
    };
    Ok((instance, operation))
}

fn proxy_url(value: &str) -> Result<String> {
    let value = if value.contains("://") {
        value.to_owned()
    } else {
        format!("http://{value}")
    };
    let url = Url::parse(&value).context("proxy must be HOST:PORT or http/https/socks5 URL")?;
    if !matches!(url.scheme(), "http" | "https" | "socks5" | "socks5h")
        || url.host_str().is_none()
        || url.port_or_known_default().is_none_or(|port| port == 0)
        || !matches!(url.path(), "" | "/")
        || url.query().is_some()
        || url.fragment().is_some()
    {
        bail!("proxy must have a supported scheme, host and nonzero port, without a path/query");
    }
    // Keep an explicit port, including HTTP's default, for the native edge dialer.
    let host = url.host().context("missing proxy host")?.to_string();
    let authority = match url.password() {
        Some(password) => format!("{}:{password}@", url.username()),
        None if !url.username().is_empty() => format!("{}@", url.username()),
        None => String::new(),
    };
    Ok(format!(
        "{}://{authority}{host}:{}",
        url.scheme(),
        url.port_or_known_default().unwrap()
    ))
}

fn systemctl(args: &[&str]) -> Result<()> {
    let status = Command::new("systemctl")
        .args(args)
        .status()
        .context("cannot execute systemctl")?;
    if !status.success() {
        bail!("systemctl {} failed", args.join(" "));
    }
    Ok(())
}

fn property(unit: &str, name: &str) -> Result<String> {
    let out = Command::new("systemctl")
        .args(["show", unit, "-p", name, "--value"])
        .output()?;
    if !out.status.success() {
        bail!("cannot inspect {unit}");
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn paths(instance: &str) -> Result<Paths> {
    let runner = services::runner_service(instance);
    let home = property(&runner, "WorkingDirectory")?;
    if home.is_empty() {
        bail!("no installed Developer instance {instance:?}");
    }
    let paths = Paths::resolve(Path::new(&home), instance);
    let installed = paths
        .read_install()?
        .context("installed instance metadata is missing")?;
    if installed.instance != instance {
        bail!("installed instance identity does not match");
    }
    Ok(paths)
}

fn write_connection(paths: &Paths, proxy: Option<&str>) -> Result<bool> {
    if proxy.is_some() {
        let out = Command::new(&paths.cloudflared_binary)
            .arg("--version")
            .output()?;
        if !out.status.success()
            || !String::from_utf8_lossy(&out.stdout).contains("+developer.proxy1")
        {
            bail!("installed cloudflared does not support an edge proxy; update Developer first");
        }
    }
    let content = connection_environment(proxy);
    if fs::read_to_string(paths.config_dir.join("connection.env"))
        .ok()
        .as_deref()
        == Some(&content)
    {
        return Ok(false);
    }
    let tmp = paths.config_dir.join("connection.env.new");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    use std::io::Write;
    let mut file = options.open(&tmp)?;
    file.write_all(content.as_bytes())?;
    file.sync_all()?;
    fs::rename(tmp, paths.config_dir.join("connection.env"))?;
    Ok(true)
}

fn connection_environment(proxy: Option<&str>) -> String {
    let proxy = proxy.unwrap_or("");
    // systemd EnvironmentFile uses double-quoted values, not shell evaluation.
    let quoted = proxy
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('`', "\\`")
        .replace('$', "\\$");
    format!(
        "TUNNEL_EDGE_PROXY=\"{quoted}\"\nHTTP_PROXY=\"{quoted}\"\nHTTPS_PROXY=\"{quoted}\"\nALL_PROXY=\"{quoted}\"\n\
         http_proxy=\"{quoted}\"\nhttps_proxy=\"{quoted}\"\nall_proxy=\"{quoted}\"\n\
         NO_PROXY=localhost,127.0.0.1,::1\nno_proxy=localhost,127.0.0.1,::1\n\
         TUNNEL_TRANSPORT_PROTOCOL={}\nTUNNEL_NO_PRECHECKS={}\n",
        if proxy.is_empty() { "auto" } else { "http2" },
        !proxy.is_empty()
    )
}

// Discover cloudflared's actual listening socket, avoiding another persisted
// port setting and conflicts between installed instances. Only its own sockets
// bound to IPv4 loopback are considered.
fn metrics_address(pid: u32) -> Result<SocketAddr> {
    let inodes: HashSet<_> = fs::read_dir(format!("/proc/{pid}/fd"))?
        .filter_map(|entry| fs::read_link(entry.ok()?.path()).ok())
        .filter_map(|path| {
            path.to_str()?
                .strip_prefix("socket:[")?
                .strip_suffix(']')
                .map(str::to_owned)
        })
        .collect();
    let tcp = fs::read_to_string(format!("/proc/{pid}/net/tcp"))?;
    metrics_from_sockets(&tcp, &inodes)
}

fn metrics_from_sockets(tcp: &str, inodes: &HashSet<String>) -> Result<SocketAddr> {
    for line in tcp.lines().skip(1) {
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() > 9 && fields[3] == "0A" && inodes.contains(fields[9]) {
            let (host, port) = fields[1]
                .split_once(':')
                .context("invalid kernel socket address")?;
            if host == "0100007F" {
                return Ok(SocketAddr::new(
                    IpAddr::from([127, 0, 0, 1]),
                    u16::from_str_radix(port, 16)?,
                ));
            }
        }
    }
    bail!("cloudflared loopback readiness listener is unavailable")
}

async fn status(paths: &Paths, instance: &str, wait_for_ha: bool) -> Result<()> {
    let installed = paths.read_install()?.context("missing install metadata")?;
    let runner = services::runner_service(instance);
    let tunnel = services::tunnel_service(instance);
    let runner_state = property(&runner, "ActiveState")?;
    let tunnel_state = property(&tunnel, "ActiveState")?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(8))
        .build()?;
    let version = async {
        client
            .get(format!("http://{}/version", installed.listen))
            .send()
            .await?
            .error_for_status()?
            .json::<Value>()
            .await
    }
    .await;
    let runner_ok = runner_state == "active"
        && version.is_ok_and(|v| {
            v.get("release_version").and_then(Value::as_str) == Some(installed.release.as_str())
        });
    let ready = async {
        // systemd's notify readiness is the first registered connection. A
        // completed start/restart additionally waits for the normal HA set,
        // bounded by this unit's existing startup timeout, not a new budget.
        let timeout = if wait_for_ha {
            let span = property(&tunnel, "TimeoutStartUSec")?;
            let out = Command::new("systemd-analyze")
                .args(["timespan", &span])
                .output()?;
            let text = String::from_utf8(out.stdout)?;
            let micros = text
                .lines()
                .find_map(|line| line.trim().strip_prefix("μs:"))
                .context("cannot read systemd startup timeout")?
                .trim()
                .parse::<u64>()?;
            Duration::from_micros(micros)
        } else {
            Duration::ZERO
        };
        let deadline = tokio::time::Instant::now() + timeout;
        let pid = property(&tunnel, "MainPID")?.parse()?;
        let address = metrics_address(pid)?;
        loop {
            let ready = client
                .get(format!("http://{address}/ready"))
                .send()
                .await?
                .json::<Value>()
                .await?;
            if ready.get("readyConnections").and_then(Value::as_u64) == Some(4)
                || tokio::time::Instant::now() >= deadline
            {
                break Ok::<_, anyhow::Error>(ready);
            }
            // cloudflared launches its HA connections at one-second intervals.
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
    .await;
    let connections = ready
        .ok()
        .and_then(|v| v.get("readyConnections").and_then(Value::as_u64))
        .unwrap_or(0);
    let tunnel_ok = tunnel_state == "active" && connections == 4;
    let mode = fs::read_to_string(paths.config_dir.join("connection.env"))
        .unwrap_or_default()
        .lines()
        .find_map(|line| line.strip_prefix("TUNNEL_EDGE_PROXY=\"").map(str::to_owned));
    println!("instance={instance} runner={}", installed.slug);
    // Never echo credentials from a saved proxy URL.
    let mode = mode.as_deref().unwrap_or("").trim_end_matches('"');
    let display = Url::parse(mode).ok().map(|u| {
        format!(
            "{}://{}:{}",
            u.scheme(),
            u.host().unwrap(),
            u.port_or_known_default().unwrap_or(0)
        )
    });
    println!(
        "connection={}",
        display.as_deref().unwrap_or("direct (OS route)")
    );
    println!(
        "runner={} service={runner_state}",
        if runner_ok { "healthy" } else { "unhealthy" }
    );
    println!(
        "tunnel={} service={tunnel_state} registered_connections={connections}/4",
        if tunnel_ok {
            "healthy"
        } else if connections > 0 {
            "degraded"
        } else {
            "unhealthy"
        }
    );
    if !runner_ok || !tunnel_ok {
        bail!("Developer connectivity is unhealthy");
    }
    Ok(())
}

#[cfg_attr(windows, allow(unreachable_code, unused_variables))]
pub async fn run(instance: String, operation: Operation) -> Result<()> {
    if operation == Operation::Help {
        println!("{USAGE}");
        return Ok(());
    }
    #[cfg(windows)]
    bail!("Developer operational CLI is Linux/WSL-only; use the native Windows Desktop controls");
    #[cfg(unix)]
    if unsafe { libc::geteuid() } != 0 {
        let exit = Command::new("sudo")
            .arg(std::env::current_exe()?)
            .args(std::env::args().skip(1))
            .status()?;
        std::process::exit(exit.code().unwrap_or(1));
    }
    let paths = paths(&instance)?;
    let runner = services::runner_service(&instance);
    let tunnel = services::tunnel_service(&instance);
    match operation {
        Operation::Start(proxy) => {
            if let Some(proxy) = proxy.as_deref() {
                let url = Url::parse(proxy)?;
                if url
                    .host_str()
                    .is_some_and(|h| matches!(h, "127.0.0.1" | "localhost" | "[::1]"))
                    && fs::read_to_string("/proc/sys/kernel/osrelease")
                        .unwrap_or_default()
                        .to_lowercase()
                        .contains("microsoft")
                {
                    eprintln!(
                        "WSL: loopback reaches Windows only with mirrored networking; in NAT mode use the Windows LAN address and enable Allow LAN."
                    );
                }
            }
            let changed = write_connection(&paths, proxy.as_deref())?;
            // A mode change needs fresh service environments. Repeating the
            // current start command leaves an already running instance alone.
            let started = systemctl(&[if changed { "restart" } else { "start" }, &runner, &tunnel]);
            let health = status(&paths, &instance, started.is_ok()).await;
            started?;
            health
        }
        Operation::Restart => {
            let restarted = systemctl(&["restart", &runner, &tunnel]);
            let health = status(&paths, &instance, restarted.is_ok()).await;
            restarted?;
            health
        }
        Operation::Status => status(&paths, &instance, false).await,
        Operation::Stop => systemctl(&["stop", &tunnel, &runner]),
        Operation::Logs => {
            let exit = Command::new("journalctl")
                .args(["-u", &runner, "-u", &tunnel, "-n", "140", "--no-pager"])
                .stdout(Stdio::inherit())
                .status()?;
            if !exit.success() {
                bail!("journalctl failed");
            }
            Ok(())
        }
        Operation::Help => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(args: &[&str]) -> Result<(String, Operation)> {
        parse(args.iter().map(|s| s.to_string()))
    }
    #[test]
    fn operator_commands_have_unambiguous_mode_selection() {
        assert_eq!(
            args(&[]).unwrap(),
            ("developer".into(), Operation::Start(None))
        );
        assert_eq!(
            args(&["proxy", "192.0.2.1:10808"]).unwrap().1,
            Operation::Start(Some("http://192.0.2.1:10808".into()))
        );
        assert_eq!(
            args(&["--instance", "test", "restart"]).unwrap(),
            ("test".into(), Operation::Restart)
        );
        for args in [
            ["proxy", ""],
            ["proxy", "host:0"],
            ["proxy", "http://host/path"],
            ["status", "extra"],
            ["proxy", "ftp://host:21"],
        ] {
            assert!(super::tests::args(&args).is_err(), "{args:?}");
        }
        assert_eq!(
            proxy_url("socks5://[::1]:1080").unwrap(),
            "socks5://[::1]:1080"
        );
    }
    #[test]
    fn mode_file_clears_all_proxy_spellings_and_keeps_loopback_local() {
        let direct = connection_environment(None);
        for key in [
            "TUNNEL_EDGE_PROXY",
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "http_proxy",
            "https_proxy",
            "all_proxy",
        ] {
            assert!(direct.contains(&format!("{key}=\"\"\n")));
        }
        assert!(direct.contains("TUNNEL_TRANSPORT_PROTOCOL=auto\n"));
        let proxy = connection_environment(Some("http://192.0.2.1:10808"));
        assert!(proxy.contains("TUNNEL_TRANSPORT_PROTOCOL=http2\n"));
        assert!(proxy.contains("NO_PROXY=localhost,127.0.0.1,::1\n"));
    }
    #[test]
    fn readiness_discovery_uses_only_the_target_process_socket() {
        let tcp = "header\n0: 0100007F:4F11 00000000:0000 0A 0:0 0:0 0 0 0 123\n1: 00000000:4F12 00000000:0000 0A 0:0 0:0 0 0 0 456\n2: 0100007F:4F13 00000000:0000 01 0:0 0:0 0 0 0 456\n3: 0100007F:4F14 00000000:0000 0A 0:0 0:0 0 0 0 456\n";
        let inodes = HashSet::from(["456".to_owned()]);
        assert_eq!(
            metrics_from_sockets(tcp, &inodes).unwrap(),
            "127.0.0.1:20244".parse().unwrap()
        );
        assert!(metrics_from_sockets(tcp, &HashSet::new()).is_err());
    }
}
