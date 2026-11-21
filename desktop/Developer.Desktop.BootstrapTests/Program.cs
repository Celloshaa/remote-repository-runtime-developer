using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using Developer.Desktop;

if (args.FirstOrDefault() is "generation-host" or "windows-generation")
    return await AgentStartupRegression.RunChildAsync(args);

static string Sha256(string path)
{
    using var stream = File.OpenRead(path);
    return Convert.ToHexString(SHA256.HashData(stream)).ToLowerInvariant();
}

static object FileResource(string path, string release) => new
{
    management = "developer",
    kind = "file",
    path,
    version = release,
    sha256 = Sha256(path)
};

const string release = "bootstrap-test-release";
var tempRoot = Path.Combine(Path.GetTempPath(), "developer-desktop-bootstrap-" + Guid.NewGuid().ToString("N"));
var install = Path.Combine(tempRoot, "install.json");
var startup = Path.Combine(tempRoot, "startup.json");
var runner = Path.Combine(tempRoot, "relocated", "repository-runner.exe");
var setup = Path.Combine(tempRoot, "tools", "repository-setup.exe");
var webview = Path.Combine(tempRoot, "bootstrap", "MicrosoftEdgeWebview2Setup.exe");
var staticRoot = Path.Combine(tempRoot, "web", "wwwroot");
var profile = Path.Combine(tempRoot, "state", "browser-profile");
Directory.CreateDirectory(Path.GetDirectoryName(runner)!);
Directory.CreateDirectory(Path.GetDirectoryName(setup)!);
Directory.CreateDirectory(Path.GetDirectoryName(webview)!);
Directory.CreateDirectory(staticRoot);
File.WriteAllText(runner, "runner");
File.WriteAllText(setup, "setup");
File.WriteAllText(webview, "webview");
var desktop = Environment.ProcessPath
    ?? throw new InvalidOperationException("Bootstrap test has no process executable.");

try
{
    var bom = new UTF8Encoding(encoderShouldEmitUTF8Identifier: true);
    File.WriteAllText(
        install,
        JsonSerializer.Serialize(new
        {
            state_version = 2,
            instance = "desktop-test",
            slug = "desktop-test",
            listen = "127.0.0.1:59999",
            release
        }, new JsonSerializerOptions { WriteIndented = true }) + Environment.NewLine,
        bom);

    var resources = new Dictionary<string, object>
    {
        ["core.desktop"] = FileResource(desktop, release),
        ["core.runner"] = FileResource(runner, release),
        ["core.setup"] = FileResource(setup, release),
        ["desktop.webview2-bootstrapper"] = FileResource(webview, release),
        ["desktop.static"] = new
        {
            management = "developer",
            kind = "directory",
            path = staticRoot,
            version = release
        },
        ["desktop.webview-profile"] = new
        {
            management = "developer",
            kind = "state-directory",
            path = Path.Combine(tempRoot, "webview")
        },
        ["browser.profile"] = new
        {
            management = "developer",
            kind = "state-directory",
            path = profile
        }
    };
    File.WriteAllText(
        startup,
        JsonSerializer.Serialize(new
        {
            schema = 1,
            release,
            resources
        }, new JsonSerializerOptions { WriteIndented = true }) + Environment.NewLine,
        bom);

    var configuration = DesktopConfiguration.Load(["--config-dir", tempRoot]);
    if (configuration.Slug != "desktop-test")
        throw new InvalidOperationException($"Unexpected instance slug {configuration.Slug}.");
    if (configuration.Listen != "127.0.0.1:59999")
        throw new InvalidOperationException($"Unexpected listen address {configuration.Listen}.");
    if (!string.Equals(configuration.RunnerExecutable, Path.GetFullPath(runner), StringComparison.OrdinalIgnoreCase))
        throw new InvalidOperationException("Runner did not resolve from startup authority.");
    if (!Directory.Exists(configuration.WebViewProfileDirectory))
        throw new InvalidOperationException("Browser profile authority was not materialized.");

    File.AppendAllText(runner, "-tampered");
    try
    {
        _ = DesktopConfiguration.Load(["--config-dir", tempRoot]);
        throw new InvalidOperationException("Tampered Runner was accepted.");
    }
    catch (InvalidOperationException error) when (error.Message.Contains("SHA-256", StringComparison.Ordinal))
    {
        // Expected integrity failure.
    }

    Console.WriteLine("BOOTSTRAP_STARTUP_AUTHORITY=PASS");
    Console.WriteLine("BOOTSTRAP_INTEGRITY_REJECTION=PASS");
    await AgentStartupRegression.RunAsync();
}
finally
{
    try { Directory.Delete(tempRoot, recursive: true); } catch { }
}
return 0;
