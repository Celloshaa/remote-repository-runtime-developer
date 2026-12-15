#!/bin/sh
# Install a verified, extracted Developer release. The provisioning input is
# supplied by the owner-side deployment process via stdin.
set -eu

if [ "$#" -ne 0 ]; then
    printf '%s\n' 'Usage: sudo ./install.sh < private-bootstrap.json' >&2
    exit 2
fi
test "$(id -u)" -eq 0 || { printf '%s\n' 'Installation requires root.' >&2; exit 1; }
release=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd -P)
exec python3 -c '
import ctypes
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import tempfile
from urllib.parse import urlsplit
from urllib.request import ProxyHandler, Request, build_opener

release = Path(sys.argv[1])
root = Path("/opt/developer")
state = Path("/var/lib/developer/instance")
unit = "developer@instance.service"

def fail(message):
    raise SystemExit(message)

def run(*args, data=None):
    subprocess.run([str(arg) for arg in args], input=data, check=True)

def digest(path):
    with path.open("rb") as source:
        h = hashlib.sha256()
        for block in iter(lambda: source.read(1024 * 1024), b""):
            h.update(block)
        return h.hexdigest()

def replace_pointer(target):
    with tempfile.TemporaryDirectory(dir=root, prefix=".activation-") as directory:
        link = Path(directory) / "current"
        link.symlink_to(target)
        os.replace(link, root / "current")

def complete_setup(listen, slug):
    opener = build_opener(ProxyHandler({}))
    base = f"http://{listen}/r/{slug}"

    def request(path, payload=None):
        if payload is None:
            target = base + path
        else:
            target = Request(base + path, json.dumps(payload).encode(),
                             {"Content-Type": "application/json"}, method="PUT")
        with opener.open(target) as response:
            return json.load(response)

    if not request("/projects").get("repository_root"):
        repositories = state.parent / "repositories"
        run("install", "-d", "-m", "0700", "-o", "developer", "-g", "developer", repositories)
        request("/projects", {"repository_root": str(repositories)})
    if not request("/onboarding").get("completed"):
        result = request("/onboarding", {"completed": True})
        if not result.get("completed"):
            fail("Developer setup is incomplete after installing the runtime prerequisites")

def install_file(path, content, mode):
    if path.exists() or path.is_symlink():
        if path.is_symlink() or path.read_text() != content or stat.S_IMODE(path.stat().st_mode) != mode:
            fail("Existing Developer file differs: " + str(path))
        return
    with tempfile.TemporaryDirectory(dir=path.parent, prefix=".stage-") as directory:
        staged = Path(directory) / path.name
        staged.write_text(content)
        staged.chmod(mode)
        staged.rename(path)

def ensure_runtime_dependencies():
    try:
        ctypes.CDLL("libatomic.so.1")
    except OSError:
        if not shutil.which("apt-get"):
            fail("Install libatomic1 before installing Developer")
        run("apt-get", "update")
        run("apt-get", "install", "-y", "--no-install-recommends", "libatomic1")
        try:
            ctypes.CDLL("libatomic.so.1")
        except OSError as error:
            fail("Developer Node runtime dependency libatomic.so.1 is unavailable after provisioning: " + str(error))
    chrome = Path("/usr/bin/google-chrome-stable")
    if chrome.is_file() and os.access(chrome, os.X_OK):
        return
    if not shutil.which("apt-get"):
        fail("Install Google Chrome Stable before installing Developer")
    with tempfile.TemporaryDirectory(prefix="developer-chrome-") as directory:
        package = Path(directory) / "google-chrome-stable_current_amd64.deb"
        request = Request(
            "https://dl.google.com/linux/direct/google-chrome-stable_current_amd64.deb",
            headers={"User-Agent": "Developer-Linux-Installer"},
        )
        opener = build_opener(ProxyHandler({}))
        with opener.open(request, timeout=120) as source, package.open("wb") as destination:
            shutil.copyfileobj(source, destination)
        run("apt-get", "update")
        run("apt-get", "install", "-y", "--no-install-recommends", package)
    if not chrome.is_file() or not os.access(chrome, os.X_OK):
        fail("Google Chrome Stable installation did not provide /usr/bin/google-chrome-stable")

def configure_browser_policy():
    directory = Path("/etc/opt/chrome/policies/managed")
    directory.mkdir(parents=True, exist_ok=True)
    directory.chmod(0o755)
    policy = json.dumps({
        "HighEfficiencyModeEnabled": True,
        "MemorySaverModeSavings": 1,
    }, indent=2, sort_keys=True) + "\n"
    install_file(directory / "developer-memory.json", policy, 0o644)

def configure_ingress(host, listen, channel):
    if not shutil.which("caddy") or not shutil.which("git"):
        if not shutil.which("apt-get"):
            fail("Install Caddy and Git using the system package manager before installing Developer")
        if not shutil.which("caddy"):
            run("systemctl", "mask", "--runtime", "caddy.service")
            try:
                run("apt-get", "update")
                run("apt-get", "install", "-y", "--no-install-recommends", "caddy", "git")
            finally:
                run("systemctl", "unmask", "--runtime", "caddy.service")
        else:
            run("apt-get", "install", "-y", "--no-install-recommends", "git")
    directory = Path("/etc/developer-server")
    if not directory.exists():
        directory.mkdir()
        directory.chmod(0o755)
    config = directory / "Caddyfile"
    install_file(config, f"""{{
    admin off
}}
{host} {{
    @developer header X-Developer-Transport-Token {{$DEVELOPER_TRANSPORT_TOKEN}}
    handle @developer {{
        reverse_proxy {listen} {{
            header_up -X-Developer-Transport-Token
            header_up -CF-Access-Client-Id
            header_up -CF-Access-Client-Secret
        }}
    }}
    handle {{
        respond Unauthorized 401
    }}
}}
""", 0o644)
    environment = directory / "transport.env"
    install_file(environment, "DEVELOPER_TRANSPORT_TOKEN=" + channel + "\n", 0o600)
    install_file(Path("/etc/systemd/system/developer-ingress.service"), f"""[Unit]
Description=Developer direct HTTPS ingress
After=network-online.target {unit}
Wants=network-online.target {unit}

[Service]
User=caddy
Group=caddy
EnvironmentFile={environment}
ExecStart={shutil.which("caddy")} run --config {config} --adapter caddyfile
AmbientCapabilities=CAP_NET_BIND_SERVICE
CapabilityBoundingSet=CAP_NET_BIND_SERVICE
NoNewPrivileges=true
PrivateTmp=true
UMask=0077
ProtectSystem=strict
ProtectHome=true
ReadWritePaths=/var/lib/caddy
Restart=on-failure

[Install]
WantedBy=multi-user.target
""", 0o644)

manifest = json.loads((release / "release.json").read_bytes())
source = manifest["source_commit"]
if (manifest.get("purpose") != "developer-linux-release"
        or not re.fullmatch(r"[a-f0-9]{40}", source)
        or manifest.get("target") != "x86_64-unknown-linux-gnu"
        or os.uname().machine != "x86_64"):
    fail("Unsupported Linux release package or architecture")
for name, field in (
        ("developer", "binary_sha256"),
        ("developer@.service", "service_sha256"),
        ("install.sh", "installer_sha256"),
        ("update-release.py", "updater_sha256"),
        ("root_access.py", "root_access_sha256"),
        ("components/linux-components.json", "component_manifest_sha256"),
    ):
    if digest(release / name) != manifest[field]:
        fail("Release checksum mismatch: " + name)
for command in ("systemctl", "runuser", "useradd", "getent", "install"):
    if shutil.which(command) is None:
        fail("Missing system prerequisite: " + command)

try:
    bootstrap = json.loads(sys.stdin.buffer.read(16385))
    slug, origin, channel = (bootstrap[key] for key in ("slug", "public_origin", "machine_channel_token"))
    ingress_host = bootstrap["ingress_host"]
    credentials = bootstrap["credentials"]
    public = urlsplit(origin)
    if (not re.fullmatch(r"[a-z0-9](?:[a-z0-9-]*[a-z0-9])?", slug)
            or origin != f"https://{public.hostname}" or not public.hostname
            or not re.fullmatch(r"(?:[a-z0-9](?:[a-z0-9-]*[a-z0-9])?\.)+[a-z][a-z0-9-]*", ingress_host)
            or ingress_host == public.hostname
            or not re.fullmatch(r"[A-Za-z0-9_-]+", channel) or not isinstance(credentials, dict)):
        fail("Invalid machine identity or credential bootstrap")
except (TypeError, ValueError, KeyError, AttributeError):
    fail("Invalid private bootstrap document")

root.mkdir(mode=0o755, exist_ok=True)
os.umask(0o077)
with (root / ".install.lock").open("a") as lock:
    fcntl.flock(lock, fcntl.LOCK_EX)
    current = root / "current"
    previous = os.readlink(current) if current.is_symlink() else None
    destination = root / "releases" / source
    if previous and current.resolve() != destination:
        fail("An existing different release is active. Use the release update procedure.")
    if current.exists() and not current.is_symlink():
        fail("Unexpected Developer activation path")
    if subprocess.run(["getent", "passwd", "developer"], stdout=subprocess.DEVNULL).returncode:
        run("useradd", "--system", "--user-group", "--home-dir", "/var/lib/developer",
            "--shell", "/usr/sbin/nologin", "developer")
    run("install", "-d", "-m", "0700", "-o", "developer", "-g", "developer", state.parent, state)
    if not destination.parent.exists():
        destination.parent.mkdir()
        destination.parent.chmod(0o755)
    if not destination.exists():
        with tempfile.TemporaryDirectory(dir=destination.parent, prefix=".stage-") as stage:
            staged = Path(stage) / "release"
            shutil.copytree(release, staged, symlinks=True)
            staged.chmod(0o755)
            staged.rename(destination)
    if (digest(destination / "developer") != manifest["binary_sha256"]
            or digest(destination / "developer@.service") != manifest["service_sha256"]):
        fail("Installed release does not match the verified package")
    skill_assets = destination / "skills" / "efficient-continuous-delivery"
    skill_target = state / "skills" / skill_assets.name
    if not (skill_assets / "SKILL.md").is_file():
        fail("The verified package is missing the required Developer skill")
    run("runuser", "-u", "developer", "--", "mkdir", "-p", skill_target.parent)
    if skill_target.is_symlink() or skill_target.is_file():
        skill_target.unlink()
    elif skill_target.exists():
        shutil.rmtree(skill_target)
    run("runuser", "-u", "developer", "--", "cp", "-R", skill_assets, skill_target)
    if not (skill_target / "SKILL.md").is_file():
        fail("The installed Developer skill is incomplete")
    ensure_runtime_dependencies()
    configure_browser_policy()
    binary = destination / "developer"
    owner = ("runuser", "-u", "developer", "--", binary)
    listen = "127.0.0.1:58724"
    if (state / "install.json").exists():
        identity = json.loads((state / "install.json").read_bytes())
        if any(identity.get(key) != value for key, value in
               (("slug", slug), ("transport", "server"), ("listen", listen), ("public_origin", origin))):
            fail("Existing Developer identity differs from the bootstrap")
    else:
        run(*owner, "init", "--config-dir", state, "--slug", slug, "--listen", listen,
            "--public-origin", origin)
    token_path = state / "server-channel.token"
    if token_path.exists() or token_path.is_symlink():
        meta = token_path.lstat()
        if (not stat.S_ISREG(meta.st_mode) or meta.st_mode & 0o077
                or token_path.read_text().strip() != channel):
            fail("Existing machine channel token differs or has invalid permissions")
    else:
        run("runuser", "-u", "developer", "--", sys.executable, "-c",
            "import os,sys; fd=os.open(sys.argv[1],os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600); "
            "f=os.fdopen(fd,\"wb\"); f.write(sys.stdin.buffer.read()); f.close()", token_path,
            data=(channel + "\n").encode())
    run(*owner, "configure-components", "--config-dir", state, "--bundle", destination / "components",
        "--manifest-sha256", manifest["component_manifest_sha256"],
        "--artifact-sha256", manifest["component_archive_sha256"])
    run(*owner, "import-credentials", "--config-dir", state, data=json.dumps(credentials).encode())
    run(sys.executable, destination / "root_access.py", "--state", state)
    target_unit = Path("/etc/systemd/system/developer@.service")
    if target_unit.exists() and digest(target_unit) != manifest["service_sha256"]:
        fail("Existing systemd unit differs from the verified package")
    if not target_unit.exists():
        run("install", "-m", "0644", destination / "developer@.service", target_unit)
    configure_ingress(ingress_host, listen, channel)
    replace_pointer(destination)
    run("systemctl", "daemon-reload")
    run("systemctl", "start", unit, "developer-ingress.service")
    run(*owner, "diagnose", "--config-dir", state)
    complete_setup(listen, slug)
    run("install", "-m", "0755", destination / "update-release.py", root / "update-release.py")
    run("install", "-m", "0755", destination / "root_access.py", root / "root-access.py")
    run("systemctl", "enable", unit, "developer-ingress.service")
' "$release"
