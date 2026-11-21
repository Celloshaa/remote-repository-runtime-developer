using System.Diagnostics;
using System.Net;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;

namespace Developer.Desktop;

internal sealed class DeveloperNetworkProxy : IWebProxy, ICredentials
{
    private readonly string _configDirectory;

    public DeveloperNetworkProxy(DesktopConfiguration configuration) =>
        _configDirectory = configuration.ConfigDirectory;

    internal static HttpClient CreateClient(DesktopConfiguration configuration, TimeSpan timeout,
        bool allowAutoRedirect = true) =>
        new(new HttpClientHandler { Proxy = new DeveloperNetworkProxy(configuration), UseProxy = true,
            AllowAutoRedirect = allowAutoRedirect })
        { Timeout = timeout };

    private JsonElement Network()
    {
        var path = Path.Combine(_configDirectory, "instance-settings.json");
        if (!File.Exists(path))
            return JsonSerializer.SerializeToElement(new { mode = "system" });
        using var document = JsonDocument.Parse(File.ReadAllBytes(path));
        return document.RootElement.TryGetProperty("network", out var network)
            ? network.Clone()
            : JsonSerializer.SerializeToElement(new { mode = "system" });
    }

    private static string Mode(JsonElement network) =>
        network.TryGetProperty("mode", out var mode) ? mode.GetString() ?? "system" : "system";

    private static Uri ProxyUri(JsonElement network)
    {
        var manual = network.GetProperty("manual");
        var scheme = manual.GetProperty("scheme").GetString();
        if (scheme is not ("http" or "https"))
            throw new InvalidOperationException("Developer manual proxy scheme is invalid.");
        return new UriBuilder(scheme, manual.GetProperty("host").GetString(),
            manual.GetProperty("port").GetInt32()).Uri;
    }

    public Uri GetProxy(Uri destination)
    {
        var network = Network();
        if (Bypassed(destination, network))
            return destination;
        return Mode(network) == "manual"
            ? ProxyUri(network)
            : HttpClient.DefaultProxy.GetProxy(destination) ?? destination;
    }

    public bool IsBypassed(Uri destination) => Bypassed(destination, Network());

    private static bool Bypassed(Uri destination, JsonElement network)
    {
        if (destination.IsLoopback || Mode(network) == "direct")
            return true;
        if (Mode(network) == "system")
            return HttpClient.DefaultProxy.IsBypassed(destination);
        if (Mode(network) != "manual")
            throw new InvalidOperationException("Developer proxy mode is invalid.");
        var manual = network.GetProperty("manual");
        if (!manual.TryGetProperty("bypass", out var bypass))
            return false;
        foreach (var item in bypass.EnumerateArray())
        {
            var entry = item.GetString() ?? "";
            if (entry == "*")
                return true;
            var domain = entry.TrimStart('*', '.');
            if (destination.DnsSafeHost.Equals(domain, StringComparison.OrdinalIgnoreCase)
                || destination.DnsSafeHost.EndsWith("." + domain, StringComparison.OrdinalIgnoreCase))
                return true;
            if (IPNetwork.TryParse(entry, out var subnet)
                && IPAddress.TryParse(destination.DnsSafeHost.Trim('[', ']'), out var address)
                && subnet.Contains(address))
                return true;
        }
        return false;
    }

    public ICredentials? Credentials
    {
        get => this;
        set => throw new NotSupportedException("Developer proxy credentials are Vault-owned.");
    }

    public NetworkCredential? GetCredential(Uri uri, string authType)
    {
        var network = Network();
        if (Mode(network) == "system")
            return HttpClient.DefaultProxy.Credentials?.GetCredential(uri, authType);
        if (Mode(network) != "manual")
            return null;
        var manual = network.GetProperty("manual");
        if (!manual.TryGetProperty("username", out var name) || string.IsNullOrEmpty(name.GetString()))
            return null;
        var index = Path.Combine(_configDirectory, "vault.json");
        if (!File.Exists(index))
            return null;
        using var vault = JsonDocument.Parse(File.ReadAllBytes(index));
        foreach (var credential in vault.RootElement.EnumerateArray())
        {
            if (credential.GetProperty("id").GetString() != "network.proxy.password")
                continue;
            var protectedBytes = File.ReadAllBytes(credential.GetProperty("source_path").GetString()!);
            var plain = AgentControlClient.Dpapi.Unprotect(protectedBytes);
            try { return new NetworkCredential(name.GetString(), Encoding.UTF8.GetString(plain)); }
            finally { CryptographicOperations.ZeroMemory(plain); }
        }
        return null;
    }

    internal void ApplyTo(ProcessStartInfo start)
    {
        var network = Network();
        var mode = Mode(network);
        start.Environment.Remove("TUNNEL_EDGE_PROXY");
        if (mode == "system")
            return;
        foreach (var name in new[] { "HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "NO_PROXY",
            "http_proxy", "https_proxy", "all_proxy", "no_proxy" })
            start.Environment.Remove(name);
        if (mode == "direct")
        {
            start.Environment["NO_PROXY"] = "*";
            return;
        }
        if (mode != "manual")
            throw new InvalidOperationException("Developer proxy mode is invalid.");
        var uri = new UriBuilder(ProxyUri(network));
        var credential = GetCredential(uri.Uri, "Basic");
        if (credential is not null)
        {
            uri.UserName = credential.UserName;
            uri.Password = credential.Password;
        }
        foreach (var name in new[] { "HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY" })
            start.Environment[name] = uri.Uri.AbsoluteUri.TrimEnd('/');
        var bypass = new List<string> { "localhost", "127.0.0.1", "::1" };
        if (network.GetProperty("manual").TryGetProperty("bypass", out var entries))
            bypass.AddRange(entries.EnumerateArray().Select(item => item.GetString()!).Where(item => !string.IsNullOrEmpty(item)));
        start.Environment["NO_PROXY"] = string.Join(',', bypass.Distinct(StringComparer.OrdinalIgnoreCase));
    }
}
