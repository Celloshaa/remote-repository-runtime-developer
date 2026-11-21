using System.Net.Http.Headers;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;

namespace Developer.Desktop;

/// <summary>
/// Owner-only credential control for Developer Desktop.
///
/// Cloudflare credentials remain in the Agent-owned DPAPI files. Replacements are committed through
/// the existing remote_access_apply transaction so Desktop never becomes a second write authority.
/// Native credential operations delegate to the same Runner owner endpoint as the shared UI.
/// No Desktop operation writes a separate Cloudflare Worker secret.
/// </summary>
public sealed class CredentialCenterClient : IDisposable
{
    private const int SecretLimit = 16 * 1024;
    private readonly HttpClient _http;

    private static readonly HttpClient LocalOwnerHttp = new(new HttpClientHandler
    {
        AllowAutoRedirect = false,
        UseProxy = false
    }) { Timeout = System.Threading.Timeout.InfiniteTimeSpan };

    private readonly DesktopConfiguration _configuration;
    private readonly AgentControlClient _agent;

    public CredentialCenterClient(DesktopConfiguration configuration, AgentControlClient agent)
    {
        _configuration = configuration;
        _agent = agent;
        _http = DeveloperNetworkProxy.CreateClient(configuration, TimeSpan.FromSeconds(12), allowAutoRedirect: false);
    }

    public async Task<object> StatusAsync(CancellationToken cancellationToken = default)
    {
        var install = await ReadInstallAsync(cancellationToken);
        var apiState = File.Exists(Path.Combine(_configuration.ConfigDirectory, "cloudflare-api.dpapi"))
            ? "saved"
            : "missing";
        var tunnelState = File.Exists(Path.Combine(_configuration.ConfigDirectory, "tunnel-token.dpapi"))
            ? "saved"
            : "missing";

        var githubState = "unavailable";
        try
        {
            using var response = await LocalOwnerHttp.GetAsync(new Uri(_configuration.LocalRunnerOrigin, $"r/{_configuration.Slug}/projects"), cancellationToken);
            response.EnsureSuccessStatusCode();
            using var metadata = JsonDocument.Parse(await response.Content.ReadAsStringAsync(cancellationToken));
            githubState = metadata.RootElement.GetProperty("github_credential_configured").GetBoolean() ? "saved" : "missing";
        }
        catch { /* Local owner service recovery remains available without claiming credentials ready. */ }

        return new
        {
            kind = "credentials",
            metadata = install.Metadata,
            credentials = new
            {
                github = new { state = githubState },
                cloudflare_api = new { state = apiState },
                tunnel = new { state = tunnelState }
            }
        };
    }

    public async Task<object> RevealAsync(string kind, CancellationToken cancellationToken = default)
    {
        var install = await ReadInstallAsync(cancellationToken);
        var value = kind switch
        {
            "cloudflare_api" => await ReadProtectedSecretAsync("cloudflare-api.dpapi", "Cloudflare API token", cancellationToken),
            "tunnel" => await ReadProtectedSecretAsync("tunnel-token.dpapi", "Cloudflare Tunnel token", cancellationToken),
            "github" => await ReadGitHubTokenAsync(cancellationToken),
            _ => throw new InvalidOperationException("Unknown credential.")
        };
        return new { kind, value };
    }

    public async Task<object> ValidateAsync(string kind, string? candidate, CancellationToken cancellationToken = default)
    {
        var install = await ReadInstallAsync(cancellationToken);
        var value = string.IsNullOrWhiteSpace(candidate)
            ? await RevealValueAsync(kind, install, cancellationToken)
            : ValidateSecretShape(candidate, kind);

        return kind switch
        {
            "cloudflare_api" => await ValidateCloudflareApiAsync(install, value, cancellationToken),
            "github" => await ValidateGitHubAsync(value, cancellationToken),
            "tunnel" => ValidateTunnel(install, value),
            _ => throw new InvalidOperationException("Unknown credential.")
        };
    }

    public async Task<object> ReplaceAsync(string kind, string value, CancellationToken cancellationToken = default)
    {
        value = ValidateSecretShape(value, kind);
        var install = await ReadInstallAsync(cancellationToken);

        switch (kind)
        {
            case "cloudflare_api":
            {
                var validation = await ValidateCloudflareApiAsync(install, value, cancellationToken);
                if (!(bool)validation.valid)
                    throw new InvalidOperationException((string)validation.message);
                await ReplaceLocalRemoteCredentialAsync(value, null, cancellationToken);
                break;
            }
            case "tunnel":
            {
                var validation = ValidateTunnel(install, value);
                if (!(bool)validation.valid)
                    throw new InvalidOperationException((string)validation.message);
                await ReplaceLocalRemoteCredentialAsync(null, value, cancellationToken);
                break;
            }
            case "github":
            {
                await ReplaceGitHubTokenAsync(value, cancellationToken);
                break;
            }
            default:
                throw new InvalidOperationException("Unknown credential.");
        }

        return new { kind, replaced = true };
    }

    private async Task<string> RevealValueAsync(string kind, CredentialInstall install, CancellationToken cancellationToken)
    {
        return kind switch
        {
            "cloudflare_api" => await ReadProtectedSecretAsync("cloudflare-api.dpapi", "Cloudflare API token", cancellationToken),
            "tunnel" => await ReadProtectedSecretAsync("tunnel-token.dpapi", "Cloudflare Tunnel token", cancellationToken),
            "github" => await ReadGitHubTokenAsync(cancellationToken),
            _ => throw new InvalidOperationException("Unknown credential.")
        };
    }

    private async Task<JsonElement> OwnerCredentialsAsync(object? mutation, CancellationToken cancellationToken)
    {
        var endpoint = new Uri(_configuration.LocalRunnerOrigin, $"r/{_configuration.Slug}/credentials");
        using var request = new HttpRequestMessage(mutation is null ? HttpMethod.Get : HttpMethod.Post, endpoint);
        if (mutation is not null)
            request.Content = new StringContent(JsonSerializer.Serialize(mutation), Encoding.UTF8, "application/json");
        using var response = await LocalOwnerHttp.SendAsync(request, cancellationToken);
        if (!response.IsSuccessStatusCode)
            throw new InvalidOperationException("Owner credential operation failed. Review the canonical credential surface.");
        using var document = JsonDocument.Parse(await response.Content.ReadAsStringAsync(cancellationToken));
        return document.RootElement.Clone();
    }

    private async Task ReplaceLocalRemoteCredentialAsync(string? apiToken, string? tunnelToken, CancellationToken cancellationToken)
    {
        string prefix = "remote.active";
        var response = await _agent.SendAsync("cloudflare_profiles", cancellationToken: cancellationToken);
        if (response.TryGetProperty("cloudflare_profiles", out var snapshot) && snapshot.TryGetProperty("profiles", out var profiles))
            foreach (var profile in profiles.EnumerateArray())
                if (profile.TryGetProperty("active", out var active) && active.GetBoolean())
                    prefix = "remote.profile." + profile.GetProperty("id").GetString();
        var value = apiToken ?? tunnelToken ?? throw new InvalidOperationException("Replacement required.");
        await OwnerCredentialsAsync(new {
            action = "save", id = prefix + (apiToken is null ? ".tunnel" : ".api"),
            provider = apiToken is null ? "cloudflare_tunnel" : "cloudflare", label = "Remote credential", value
        }, cancellationToken);
    }

    private async Task<string> ReadGitHubTokenAsync(CancellationToken cancellationToken)
    {
        return await ReadGitHubTokenOptionalAsync(cancellationToken)
            ?? throw new InvalidOperationException("GitHub token is not configured.");
    }

    private async Task<string?> ReadGitHubTokenOptionalAsync(CancellationToken cancellationToken)
    {
        var snapshot = await OwnerCredentialsAsync(null, cancellationToken);
        foreach (var entry in snapshot.GetProperty("entries").EnumerateArray())
            if (entry.GetProperty("id").GetString() == "github.owner")
                return entry.GetProperty("value").GetString();
        return null;
    }

    private async Task ReplaceGitHubTokenAsync(string token, CancellationToken cancellationToken)
    {
        await OwnerCredentialsAsync(new {action = "save", id = "github.owner", provider = "github", label = "GitHub token", value = token}, cancellationToken);
    }

    private async Task<dynamic> ValidateCloudflareApiAsync(
        CredentialInstall install,
        string token,
        CancellationToken cancellationToken)
    {
        if (string.IsNullOrWhiteSpace(install.AccountId))
            return new { kind = "cloudflare_api", valid = false, message = "Cloudflare Account ID is not configured." };

        var endpoint =
            $"https://api.cloudflare.com/client/v4/accounts/{Uri.EscapeDataString(install.AccountId)}/tokens/verify";
        using var request = new HttpRequestMessage(HttpMethod.Get, endpoint);
        request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", token);
        using var response = await _http.SendAsync(request, cancellationToken);

        if (!response.IsSuccessStatusCode)
            return new
            {
                kind = "cloudflare_api",
                valid = false,
                message = $"Cloudflare rejected this API token (HTTP {(int)response.StatusCode})."
            };

        var body = await response.Content.ReadAsStringAsync(cancellationToken);
        try
        {
            using var document = JsonDocument.Parse(body);
            if (document.RootElement.TryGetProperty("success", out var success)
                && success.ValueKind == JsonValueKind.True)
            {
                return new { kind = "cloudflare_api", valid = true, message = "Cloudflare API token verified." };
            }
        }
        catch (JsonException)
        {
            // Status plus provider body is authoritative; unreadable success response is not accepted.
        }

        return new { kind = "cloudflare_api", valid = false, message = "Cloudflare API token could not be verified." };
    }

    private async Task<dynamic> ValidateGitHubAsync(string token, CancellationToken cancellationToken)
    {
        using var request = new HttpRequestMessage(HttpMethod.Get, "https://api.github.com/user");
        request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", token);
        request.Headers.UserAgent.ParseAdd("Developer-Desktop");
        request.Headers.Accept.ParseAdd("application/vnd.github+json");

        using var response = await _http.SendAsync(request, cancellationToken);
        if (!response.IsSuccessStatusCode)
            return new
            {
                kind = "github",
                valid = false,
                message = $"GitHub rejected this token (HTTP {(int)response.StatusCode})."
            };

        return new { kind = "github", valid = true, message = "GitHub token verified." };
    }

    public void Dispose() => _http.Dispose();

    private static dynamic ValidateTunnel(CredentialInstall install, string token)
    {
        try
        {
            var normalized = token.Replace('-', '+').Replace('_', '/');
            normalized += (normalized.Length % 4) switch
            {
                2 => "==",
                3 => "=",
                _ => string.Empty
            };
            var decoded = Convert.FromBase64String(normalized);
            using var document = JsonDocument.Parse(decoded);
            var root = document.RootElement;
            var tunnelId = root.TryGetProperty("t", out var tunnel) ? tunnel.GetString() : null;
            var accountTag = root.TryGetProperty("a", out var account) ? account.GetString() : null;
            var secret = root.TryGetProperty("s", out var secretValue) ? secretValue.GetString() : null;
            if (string.IsNullOrWhiteSpace(tunnelId)
                || string.IsNullOrWhiteSpace(accountTag)
                || string.IsNullOrWhiteSpace(secret))
            {
                return new { kind = "tunnel", valid = false, message = "Cloudflare Tunnel token structure is invalid." };
            }
            if (!string.IsNullOrWhiteSpace(install.TunnelId)
                && !string.Equals(tunnelId, install.TunnelId, StringComparison.OrdinalIgnoreCase))
            {
                return new { kind = "tunnel", valid = false, message = "This token belongs to a different Cloudflare Tunnel." };
            }
            return new
            {
                kind = "tunnel",
                valid = true,
                message = "Tunnel token structure and Tunnel ID match this Developer instance."
            };
        }
        catch (Exception error) when (error is FormatException or JsonException)
        {
            return new { kind = "tunnel", valid = false, message = "Cloudflare Tunnel token structure is invalid." };
        }
    }

    private async Task<CredentialInstall> ReadInstallAsync(CancellationToken cancellationToken)
    {
        var path = Path.Combine(_configuration.ConfigDirectory, "install.json");
        if (!File.Exists(path))
            throw new InvalidOperationException("Developer installation metadata is unavailable.");

        var text = await File.ReadAllTextAsync(path, cancellationToken);
        using var document = JsonDocument.Parse(text);
        var root = document.RootElement;
        var raw = root.Clone();

        string? Value(string name) =>
            root.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.String
                ? value.GetString()
                : null;

        var accountId = Value("account_id") ?? string.Empty;
        var zoneId = Value("zone_id") ?? string.Empty;
        var zoneName = Value("zone_name") ?? string.Empty;
        var publicOrigin = Value("public_origin") ?? string.Empty;
        var runnerOrigin = Value("runner_origin") ?? string.Empty;
        var workerScript = Value("worker_script") ?? string.Empty;
        var tunnelName = Value("tunnel_name") ?? string.Empty;
        var tunnelId = Value("tunnel_id") ?? string.Empty;
        var listen = Value("listen") ?? string.Empty;
        var slug = Value("slug") ?? _configuration.Slug;

        return new CredentialInstall(
            raw,
            accountId,
            publicOrigin,
            workerScript,
            tunnelId,
            new
            {
                account_id = accountId,
                zone_id = zoneId,
                zone_name = zoneName,
                public_origin = publicOrigin,
                runner_origin = runnerOrigin,
                worker_script = workerScript,
                tunnel_name = tunnelName,
                tunnel_id = tunnelId,
                listen,
                slug
            });
    }

    private async Task<string> ReadProtectedSecretAsync(
        string fileName,
        string label,
        CancellationToken cancellationToken)
    {
        var path = Path.Combine(_configuration.ConfigDirectory, fileName);
        if (!File.Exists(path))
            throw new InvalidOperationException($"{label} is not configured.");

        var protectedValue = await File.ReadAllBytesAsync(path, cancellationToken);
        var plaintext = AgentControlClient.Dpapi.Unprotect(protectedValue);
        try
        {
            var value = Encoding.UTF8.GetString(plaintext).Trim();
            return ValidateSecretShape(value, label);
        }
        finally
        {
            CryptographicOperations.ZeroMemory(plaintext);
        }
    }

    private static string ValidateSecretShape(string value, string label)
    {
        var trimmed = value.Trim();
        if (trimmed.Length == 0
            || trimmed.Length > SecretLimit
            || trimmed.Any(char.IsControl))
        {
            throw new InvalidOperationException($"{label} is invalid.");
        }
        return trimmed;
    }

    private static async Task EnsureCloudflareSuccessAsync(
        HttpResponseMessage response,
        string operation,
        CancellationToken cancellationToken)
    {
        var body = await response.Content.ReadAsStringAsync(cancellationToken);
        if (!response.IsSuccessStatusCode)
            throw new InvalidOperationException($"{operation} failed with Cloudflare HTTP {(int)response.StatusCode}.");

        try
        {
            using var document = JsonDocument.Parse(body);
            if (document.RootElement.TryGetProperty("success", out var success)
                && success.ValueKind == JsonValueKind.True)
                return;
        }
        catch (JsonException)
        {
            // Cloudflare success responses are JSON. Anything else is treated as failure.
        }

        throw new InvalidOperationException($"{operation} did not receive a successful Cloudflare response.");
    }

    private sealed record CredentialInstall(
        JsonElement Raw,
        string AccountId,
        string PublicOrigin,
        string WorkerScript,
        string TunnelId,
        object Metadata);
}
