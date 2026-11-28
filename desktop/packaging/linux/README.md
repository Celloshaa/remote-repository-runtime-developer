# Developer on Linux

Developer runs headlessly as `developer@instance.service`. Caddy terminates HTTPS for the machine origin and passes authenticated traffic to the Runner at `127.0.0.1:58724`. Cloudflare serves the public Developer UI and routes each registered machine to its own transport. A Linux installation always uses direct HTTPS.

## Install or repeat setup

1. Use the `developer-linux-release-x86_64` artifact from the successful GitHub Actions package run. Check the artifact digest, the `SHA256.txt` entry for the tarball, and the source and run IDs in `provenance.json` before extracting it.
2. Register the machine's dedicated HTTPS origin in the Developer Worker and point its DNS-only record at the host. Permit inbound TCP 80 and 443 for Caddy. Use the machine's existing slug, origin and channel token when recovering a registration. If a reinstall erased the channel token, replace that machine's token in the Worker and on the host together.
3. Run `sudo ./install.sh` from the extracted package. The owner-side deployment process supplies the bootstrap over standard input using the saved GitHub and Workers AI credentials. The package contains no owner credentials. The installer expects `slug`, `public_origin`, `ingress_host`, `machine_channel_token`, and `credentials`. `credentials` contains `github_token` and `workers_ai`, whose accounts each supply `account_id` and `api_token` and whose provider state comes from the saved configuration.

The installer targets x86-64 Linux with systemd and Python 3. It installs missing Caddy and Git on APT-based hosts. Google Chrome is a separate system dependency for headless browsing. The bundled Caddy service needs ports 80 and 443 available on the host.

Run the same package and bootstrap again to verify or resume setup. Existing identity, credentials, and active service processes are reused. The installer rejects a conflicting registration or active release. State lives in `/var/lib/developer/instance` and verified releases in `/opt/developer/releases`. Preserve the state directory across OS reinstalls if local projects or browser state must survive.

## Operate

```sh
sudo systemctl status developer@instance.service developer-ingress.service
sudo -u developer /opt/developer/current/developer diagnose --config-dir /var/lib/developer/instance
sudo journalctl -u developer@instance.service -u developer-ingress.service -n 100 --no-pager
sudo systemctl restart developer@instance.service
```

`diagnose` checks the local Runner. Check the same machine in the Developer UI to verify the full Cloudflare-to-Runner path. GitHub Actions builds and tests the artifact. SSH installs it on the Linux host.

## Connect an MCP client

Connect to `https://developer.7x0.ir`. Developer resolves the saved owner-selected Runner, defaulting to `developer` for a new owner. Use `select_runner` with a registered machine name to change the default for future work. Open a repository and use its returned lease for subsequent operations. The online UI reads and writes the same authenticated owner selection. Existing leases keep their original machine when the default changes.
