# Developer operations

Developer is operated from the Windows product. There is no installed Linux/systemd or Termux operator CLI.

## Startup and restart

`Developer.exe` is the public startup authority. Desktop supervises the internal Runner and exposes product recovery/restart actions. Runner lifecycle is not controlled by a separate shell-installed `developer` command.

Closing the Desktop window may hide it to the tray; it does not redefine installation or release authority.

## Network and proxy

Developer supports the product's configured network modes through the Windows control plane. An explicit external HTTP CONNECT, HTTPS, or SOCKS5 proxy is reached through the current Windows route.

When a repository execution target is WSL 2, Windows/WSL networking rules still apply. In NAT mode, Linux loopback is not Windows loopback. Mirrored networking may make Windows localhost reachable from WSL, subject to Windows firewall/VPN policy. This is execution-environment networking, not a Linux Developer service.

Proxy credentials remain in the secure credential authority and must not be printed in status, logs, Activity, URLs, or ordinary configuration.

## Cloudflared

The Windows package builds the pinned Cloudflare source with `patches/cloudflared-edge-proxy.patch` applied. Its version carries `+developer.proxy1`.

The Windows packaging flow pins:

- `cloudflared.release`;
- `cloudflared.tag_commit`;
- `cloudflared.build_go`.

The resulting Windows binary is verified before packaging. There is no separate Linux or Termux Cloudflared package authority.

The patch adds HTTP CONNECT/HTTPS/SOCKS5 dialing at the existing edge dialer. Explicit proxy mode must not silently fall back to a direct route when the selected proxy fails.

## Diagnostics

Use Developer/Runner diagnostics from the Windows owner control plane.

A Runner diagnosis reports current Runner reachability, Tunnel state/connections, failure layer, and Windows recovery guidance. Recovery does not return systemd, service-daemon, or Termux commands.

Local readiness does not prove public end-to-end reachability; public transport and OAuth must be verified separately.

## WSL execution

WSL 2 is an execution target of the Windows product.

Developer may package Linux-format Node/mcpls/helper bytes under its Windows installation for execution inside the selected WSL distribution. Those resources have no independent installer, service manager, release artifact, or operator lifecycle.

Changing WSL networking mode is an owner/system operation and can terminate processes inside WSL. Developer does not automatically perform machine-global `wsl --shutdown` as an ordinary repository-target switch.
