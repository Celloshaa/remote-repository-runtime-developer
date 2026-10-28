using System.Net;
using System.Net.Sockets;
using System.Text.Json;
using System.Text.RegularExpressions;

namespace Developer.Desktop;

public sealed record DesktopConfiguration(string ConfigDirectory, string Slug, string Listen)
{
    private static readonly Regex SlugPattern = new("^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$", RegexOptions.CultureInvariant);

    public string WebViewProfileDirectory => Path.Combine(ConfigDirectory, "desktop", "webview2");
    public string StaticContentDirectory => Path.Combine(AppContext.BaseDirectory, "wwwroot");
    public Uri LocalRunnerOrigin => new($"http://{Listen}/", UriKind.Absolute);

    public static DesktopConfiguration Load(string[] args)
    {
        var channel = ChannelConfiguration.Load();
        var configDirectory = Path.GetFullPath(ResolveConfigDirectory(args, channel));
        var installPath = Path.Combine(configDirectory, "install.json");
        if (!File.Exists(installPath))
        {
            var defaultDirectory = Path.GetFullPath(channel.DefaultConfigDirectory);
            if (!string.Equals(configDirectory, defaultDirectory, StringComparison.OrdinalIgnoreCase))
                throw new InvalidOperationException($"Developer instance configuration is missing: {installPath}");
            CreateLocalOnlyInstance(configDirectory, installPath, channel);
        }

        // Read through the text decoder rather than parsing raw bytes. Existing/owner-authored
        // instance metadata may legitimately carry a UTF BOM (for example PowerShell 5.1
        // Set-Content -Encoding UTF8). JsonDocument.Parse(ReadOnlyMemory<byte>) treats that BOM
        // as JSON data and crashes Desktop before diagnostics/UI can start.
        using var document = JsonDocument.Parse(File.ReadAllText(installPath));
        var root = document.RootElement;
        var slug = root.GetProperty("slug").GetString() ?? "";
        var listen = root.GetProperty("listen").GetString() ?? "";

        if (!SlugPattern.IsMatch(slug))
            throw new InvalidOperationException("Developer instance slug is invalid.");
        if (!TryValidateLoopbackListen(listen))
            throw new InvalidOperationException("Developer Desktop requires a loopback-only Agent listener.");

        return new DesktopConfiguration(Path.GetFullPath(configDirectory), slug, listen);
    }

    private static string ResolveConfigDirectory(string[] args, ChannelConfiguration channel)
    {
        for (var i = 0; i + 1 < args.Length; i++)
            if (string.Equals(args[i], "--config-dir", StringComparison.Ordinal))
                return args[i + 1];

        var fromEnvironment = Environment.GetEnvironmentVariable("DEVELOPER_CONFIG_DIR");
        if (!string.IsNullOrWhiteSpace(fromEnvironment))
            return fromEnvironment;

        var executable = Environment.ProcessPath;
        if (!string.IsNullOrEmpty(executable))
        {
            var bin = Path.GetDirectoryName(executable);
            var root = bin is null ? null : Directory.GetParent(bin)?.FullName;
            if (root is not null)
            {
                var adjacent = Path.Combine(root, "instance");
                if (File.Exists(Path.Combine(adjacent, "install.json")))
                    return adjacent;
            }
        }

        return channel.DefaultConfigDirectory;
    }

    private static void CreateLocalOnlyInstance(
        string configDirectory,
        string installPath,
        ChannelConfiguration channel)
    {
        Directory.CreateDirectory(configDirectory);
        var listen = $"127.0.0.1:{ChooseLoopbackPort(channel.PreferredPort)}";
        var json = JsonSerializer.Serialize(new
        {
            state_version = 2,
            instance = channel.Slug,
            slug = channel.Slug,
            listen
        }, new JsonSerializerOptions { WriteIndented = true });
        File.WriteAllText(installPath, json + Environment.NewLine);
    }

    private static int ChooseLoopbackPort(int preferred)
    {
        try
        {
            using var preferredListener = new TcpListener(IPAddress.Loopback, preferred);
            preferredListener.Start();
            return preferred;
        }
        catch (SocketException)
        {
            using var fallback = new TcpListener(IPAddress.Loopback, 0);
            fallback.Start();
            return ((IPEndPoint)fallback.LocalEndpoint).Port;
        }
    }

    private static bool TryValidateLoopbackListen(string listen)
    {
        if (!Uri.TryCreate($"http://{listen}/", UriKind.Absolute, out var uri))
            return false;
        if (uri.Port is <= 0 or > 65535)
            return false;
        return uri.Host is "127.0.0.1" or "localhost" or "::1";
    }
}
