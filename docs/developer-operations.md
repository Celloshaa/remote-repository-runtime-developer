# Installed Developer commands (Linux/systemd)

The installer installs its native operator executable as `developer`. It controls
the existing `repository-runner@INSTANCE` and `repository-tunnel@INSTANCE` units.
There is no recovery wrapper, proxy daemon, VPN client, or transparent redirect.

```sh
developer                             # select the normal OS route and start
developer proxy 192.168.1.100:10808    # select an external HTTP CONNECT proxy
developer proxy socks5://HOST:PORT    # select an external SOCKS5 proxy
developer status                      # current local Runner + 4 Tunnel connections
developer restart                     # restart both; keep the selected mode
developer stop                        # stop both; do not delete data
developer logs                        # recent logs from both services
developer help
```

The instance defaults to `developer`; pass `--instance NAME` for another installed
instance. Invalid commands fail before configuration changes. Repeating the
selected start command leaves active services running. Changing the mode restarts
both services so their environments cannot retain the preceding proxy selection.

The selected mode is stored only in `INSTANCE/connection.env` (owner-only), read
by both existing systemd units. `restart`, automatic process recovery and boot keep
that selection. Running bare `developer` explicitly clears it. Loopback origin
traffic remains local. Upstream proxy credentials, if supplied in a URL, are not
printed by status. HTTP(S)/ALL_PROXY environment variables also reach Runner's
child processes; those programs must themselves support the chosen proxy scheme.

## Windows and WSL

Developer follows the OS network route in both modes; an explicit proxy is reached
through that same route. It cannot force an arbitrary Windows VPN to route WSL
traffic if that VPN excludes WSL. Configure the Windows/WSL network, not a second
VPN inside Linux.

In WSL NAT mode, `127.0.0.1` is Linux loopback. Use the Windows LAN address and
enable the Windows proxy's Allow LAN option. For native Windows localhost access
and improved Windows VPN compatibility, Microsoft provides mirrored networking:

```ini
# %UserProfile%\.wslconfig
[wsl2]
networkingMode=mirrored
dnsTunneling=true
autoProxy=false
```

Keep other existing settings. Activating a WSL network-mode change requires a WSL
shutdown/restart, which also terminates any agent running inside it. With mirrored
networking active, use `developer proxy 127.0.0.1:10808`. Windows firewall/VPN policy
still applies. `autoProxy=false` leaves proxy selection explicit in Developer.

The proxy must preserve cloudflared's selected edge address. TLS sniffing that
replaces it with `h2.cftunnel.com` can send traffic to a different destination;
use routing-only sniffing or disable destination override in that external proxy.

## Native connection and recovery

Stock cloudflared does not honor HTTP_PROXY for its edge connection. The Linux
package therefore embeds the existing pinned Cloudflare source with the small
`patches/cloudflared-edge-proxy.patch` applied. Its version carries
`+developer.proxy1`; setup verifies the embedded client hash rather than accepting
an unrelated stock binary with matching version text. The release build checks
out `cloudflared.linux_tag_commit`, applies the patch and builds with the pinned
Go toolchain. Mobile is unchanged.

The patch adds HTTP CONNECT/HTTPS/SOCKS5 dialing at the existing TCP edge dialer.
Explicit proxy mode selects HTTP/2, bypasses direct-only prechecks, and never
silently falls back to a direct edge connection. Direct mode retains cloudflared's
normal QUIC-to-HTTP/2 selection.

Transport recovery stays inside cloudflared. HTTP/2 uses standard PING health
checks with cloudflared's existing QUIC liveness constants (one second idle before
a probe; five seconds to await its answer). Reconnection retains upstream's
backoff. systemd restarts failed processes without a start-rate lockout; its
five-second restart delay follows Cloudflare's own Linux service template.
No disconnected link can be guaranteed to reconnect while its upstream is down.

`status` checks Runner `/version` and the running cloudflared process's actual
loopback `/ready` listener. That listener uses an OS-assigned port to avoid
per-instance port conflicts. Zero connections is unhealthy; one to three is
degraded; four plus a healthy Runner is healthy. Failure returns a nonzero exit.
Start and restart wait for all four connections within the unit's existing
systemd startup timeout; status reports the current state immediately.
This local readiness check does not claim that every public client can reach the
domain; external end-to-end operations must be verified separately.

References: [Cloudflare source edge dialer](https://github.com/cloudflare/cloudflared/blob/2026.8.1/edgediscovery/dial.go),
[Microsoft WSL networking](https://learn.microsoft.com/en-us/windows/wsl/networking).
