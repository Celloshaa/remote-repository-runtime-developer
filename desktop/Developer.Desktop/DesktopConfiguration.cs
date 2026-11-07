using System.Text.Json;
using System.Text.RegularExpressions;
using Microsoft.Win32;
using Windows.ApplicationModel;

namespace Developer.Desktop;

public sealed record DesktopConfiguration(
    string ConfigDirectory,
    string Slug,
    string Listen,
    string Release,
    string RunnerExecutable,
    string SetupHelperExecutable,
    string StaticContentDirectory,
    string WebViewProfileDirectory,
    string WebViewBootstrapperExecutable)
{
    private const string BootstrapRegistryRoot = @"Software\OpenAI\Developer\Installations";
    private static readonly Regex SlugPattern = new("^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$", RegexOptions.CultureInvariant);

    public Uri LocalRunnerOrigin => new($"http://{Listen}/", UriKind.Absolute);

    public static DesktopConfiguration Load(string[] args)
    {
        var configDirectory = ResolveConfigDirectory(args);
        var installPath = Path.Combine(configDirectory, "install.json");
        if (!File.Exists(installPath))
            throw new InvalidOperationException($"Developer instance configuration is missing: {installPath}");

        using var document = JsonDocument.Parse(File.ReadAllText(installPath));
        var root = document.RootElement;
        var slug = root.GetProperty("slug").GetString() ?? "";
        var listen = root.GetProperty("listen").GetString() ?? "";
        var installRelease = root.TryGetProperty("release", out var releaseValue)
            ? releaseValue.GetString()
            : null;

        if (!SlugPattern.IsMatch(slug))
            throw new InvalidOperationException("Developer instance slug is invalid.");
        if (!TryValidateLoopbackListen(listen))
            throw new InvalidOperationException("Developer Desktop requires a loopback-only Agent listener.");

        var startup = StartupResourceResolver.Load(configDirectory);
        if (string.IsNullOrWhiteSpace(installRelease)
            || !string.Equals(installRelease, startup.Release, StringComparison.Ordinal))
        {
            throw new InvalidOperationException(
                $"Developer instance release is not compatible with startup authority {startup.Release}.");
        }

        var desktopExecutable = startup.RequireFile("core.desktop");
        var processPath = Environment.ProcessPath
            ?? throw new InvalidOperationException("Developer cannot determine its executable identity.");
        if (!SamePath(desktopExecutable, processPath))
            throw new InvalidOperationException("Developer was not launched from the registered core.desktop resource.");

        return new DesktopConfiguration(
            configDirectory,
            slug,
            listen,
            startup.Release,
            startup.RequireFile("core.runner"),
            startup.RequireFile("core.setup"),
            startup.RequireDirectory("desktop.static"),
            startup.RequireStateDirectory("desktop.webview-profile"),
            startup.RequireFile("desktop.webview2-bootstrapper"));
    }

    private static string ResolveConfigDirectory(string[] args)
    {
        for (var i = 0; i < args.Length; i++)
        {
            if (!string.Equals(args[i], "--config-dir", StringComparison.Ordinal))
                continue;
            if (i + 1 >= args.Length || string.IsNullOrWhiteSpace(args[i + 1]))
                throw new InvalidOperationException("--config-dir requires an absolute instance directory.");
            return RequireAbsolute(args[i + 1], "Developer --config-dir");
        }

        string packageName;
        try
        {
            packageName = Package.Current.Id.Name;
        }
        catch (Exception error)
        {
            throw new InvalidOperationException(
                "Developer has no explicit config directory and no registered package identity bootstrap.",
                error);
        }

        using var key = Registry.CurrentUser.OpenSubKey($@"{BootstrapRegistryRoot}\{packageName}", writable: false);
        var configured = key?.GetValue("ConfigDirectory") as string;
        if (string.IsNullOrWhiteSpace(configured))
            throw new InvalidOperationException(
                $"Developer bootstrap pointer is missing for package {packageName}. Re-run DeveloperSetup.");
        return RequireAbsolute(configured, "Developer bootstrap ConfigDirectory");
    }

    private static string RequireAbsolute(string value, string label)
    {
        if (!Path.IsPathFullyQualified(value))
            throw new InvalidOperationException($"{label} must be an absolute path.");
        return Path.GetFullPath(value);
    }

    private static bool SamePath(string left, string right) =>
        string.Equals(Path.GetFullPath(left), Path.GetFullPath(right), StringComparison.OrdinalIgnoreCase);

    private static bool TryValidateLoopbackListen(string listen)
    {
        if (!Uri.TryCreate($"http://{listen}/", UriKind.Absolute, out var uri))
            return false;
        if (uri.Port is <= 0 or > 65535)
            return false;
        return uri.Host is "127.0.0.1" or "localhost" or "::1";
    }
}
