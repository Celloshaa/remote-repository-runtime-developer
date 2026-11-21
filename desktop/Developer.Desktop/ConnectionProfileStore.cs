using System.Collections.Concurrent;
using System.Net;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace Developer.Desktop;

public enum ConnectionProfileState
{
    Ready,
    ReauthenticationRequired
}

public sealed record ConnectionProfile(string Issuer, string Resource, string ClientId)
{
    public string Key => Convert.ToHexString(SHA256.HashData(JsonSerializer.SerializeToUtf8Bytes(new[]
    {
        RequireHttps(Issuer, nameof(Issuer)),
        RequireHttps(Resource, nameof(Resource)),
        RequireClientIdentity(ClientId)
    }))).ToLowerInvariant();

    public static ConnectionProfile Create(string issuer, string resource, string clientId) =>
        new(
            RequireHttps(issuer, nameof(issuer)),
            RequireHttps(resource, nameof(resource)),
            RequireClientIdentity(clientId));

    private static string RequireHttps(string value, string label)
    {
        if (string.IsNullOrWhiteSpace(value)
            || value != value.Trim()
            || !Uri.TryCreate(value, UriKind.Absolute, out var uri)
            || !string.Equals(uri.Scheme, Uri.UriSchemeHttps, StringComparison.OrdinalIgnoreCase)
            || string.IsNullOrWhiteSpace(uri.Host)
            || uri.Fragment.Length != 0)
        {
            throw new InvalidOperationException($"{label} must be an exact absolute HTTPS identity.");
        }
        return value;
    }

    private static string RequireClientIdentity(string value)
    {
        if (string.IsNullOrWhiteSpace(value)
            || value != value.Trim()
            || value.Length > 4096
            || value.Any(char.IsControl))
        {
            throw new InvalidOperationException("OAuth client identity is invalid.");
        }
        return value;
    }
}

public sealed record ConnectionProfileMetadata(
    ConnectionProfile Profile,
    ConnectionProfileState State,
    long UpdatedAtUnixSeconds,
    string? LastFailure);

public sealed class ConnectionReauthenticationRequiredException : Exception
{
    public ConnectionReauthenticationRequiredException(string message) : base(message) { }
}

public sealed class ConnectionProfileStore : IDisposable
{
    public static readonly TimeSpan AccessTokenLifetime = TimeSpan.FromDays(90);
    public static readonly TimeSpan RefreshGrantLifetime = TimeSpan.FromDays(365);
    public static readonly TimeSpan RefreshSkew = TimeSpan.FromMinutes(5);

    private const int SecretLimit = 256 * 1024;
    private const int ResponseLimit = 1024 * 1024;
    private const uint CryptProtectUiForbidden = 0x1;

    private static readonly JsonSerializerOptions JsonOptions = new(JsonSerializerDefaults.Web)
    {
        WriteIndented = true,
        Converters = { new JsonStringEnumConverter(JsonNamingPolicy.SnakeCaseLower) }
    };

    private readonly string _root;
    private readonly string _metadataPath;
    private readonly string _credentialRoot;
    private readonly DesktopConfiguration _configuration;
    private readonly HttpClient _http;
    private readonly bool _ownsHttp;
    private readonly Func<DateTimeOffset> _clock;
    private readonly object _metadataGate = new();
    private readonly ConcurrentDictionary<string, SemaphoreSlim> _refreshLocks = new(StringComparer.Ordinal);

    public ConnectionProfileStore(
        DesktopConfiguration configuration,
        HttpClient? httpClient = null,
        Func<DateTimeOffset>? clock = null)
    {
        _configuration = configuration;
        _root = Path.Combine(configuration.ConfigDirectory, "desktop", "oauth");
        _metadataPath = Path.Combine(_root, "connection-profiles.json");
        _credentialRoot = Path.Combine(_root, "credentials");
        _ownsHttp = httpClient is null;
        _http = httpClient ?? CreateHttpClient();
        _clock = clock ?? (() => DateTimeOffset.UtcNow);
    }

    internal HttpClient CreateHttpClient() =>
        DeveloperNetworkProxy.CreateClient(_configuration, TimeSpan.FromSeconds(30));

    public IReadOnlyList<ConnectionProfileMetadata> List()
    {
        lock (_metadataGate)
        {
            return LoadIndex().Profiles
                .OrderBy(profile => profile.Profile.Resource, StringComparer.Ordinal)
                .ThenBy(profile => profile.Profile.Issuer, StringComparer.Ordinal)
                .ThenBy(profile => profile.Profile.ClientId, StringComparer.Ordinal)
                .ToArray();
        }
    }

    public async Task SaveAuthorizationAsync(
        ConnectionProfile profile,
        string accessToken,
        string refreshToken,
        string? clientSecret,
        long? expiresInSeconds = null,
        CancellationToken cancellationToken = default)
    {
        profile = ConnectionProfile.Create(profile.Issuer, profile.Resource, profile.ClientId);
        var now = _clock().ToUnixTimeSeconds();
        var credentials = new CredentialEnvelope
        {
            Issuer = profile.Issuer,
            Resource = profile.Resource,
            ClientId = profile.ClientId,
            AccessToken = RequireSecret(accessToken, "access token"),
            RefreshToken = RequireSecret(refreshToken, "refresh token"),
            ClientSecret = OptionalSecret(clientSecret, "client secret"),
            TokenReceivedAt = now,
            AccessExpiresAt = checked(now + (expiresInSeconds ?? (long)AccessTokenLifetime.TotalSeconds)),
            RefreshExpiresAt = checked(now + (long)RefreshGrantLifetime.TotalSeconds)
        };
        await SaveCredentialsAsync(profile, credentials, cancellationToken);
        SetState(profile, ConnectionProfileState.Ready, null);
    }

    internal async Task<string?> LoadClientSecretAsync(
        ConnectionProfile profile,
        CancellationToken cancellationToken = default)
    {
        profile = ConnectionProfile.Create(profile.Issuer, profile.Resource, profile.ClientId);
        var credentials = await LoadCredentialsAsync(profile, cancellationToken)
            ?? throw new ConnectionReauthenticationRequiredException(
                "OAuth client registration credentials are missing.");
        return credentials.ClientSecret;
    }

    public async Task<string> GetAccessTokenAsync(
        ConnectionProfile profile,
        Uri tokenEndpoint,
        CancellationToken cancellationToken = default)
    {
        profile = ConnectionProfile.Create(profile.Issuer, profile.Resource, profile.ClientId);
        RequireTokenEndpoint(profile, tokenEndpoint);

        var current = await LoadCredentialsAsync(profile, cancellationToken)
            ?? throw Reauthentication(profile, "OAuth credentials are missing.");
        if (!NeedsRefresh(current))
            return current.AccessToken;

        var refreshLock = _refreshLocks.GetOrAdd(profile.Key, _ => new SemaphoreSlim(1, 1));
        await refreshLock.WaitAsync(cancellationToken);
        try
        {
            current = await LoadCredentialsAsync(profile, cancellationToken)
                ?? throw Reauthentication(profile, "OAuth credentials are missing.");
            if (!NeedsRefresh(current))
                return current.AccessToken;

            var now = _clock().ToUnixTimeSeconds();
            if (now >= current.RefreshExpiresAt)
                throw Reauthentication(profile, "OAuth refresh authorization expired.");

            try
            {
                var refreshed = await RefreshAsync(profile, tokenEndpoint, current, cancellationToken);
                await SaveCredentialsAsync(profile, refreshed, cancellationToken);
                SetState(profile, ConnectionProfileState.Ready, null);
                return refreshed.AccessToken;
            }
            catch (ConnectionReauthenticationRequiredException)
            {
                throw;
            }
            catch
            {
                // Network/provider outages must not delete or invalidate durable credentials.
                throw;
            }
        }
        finally
        {
            refreshLock.Release();
        }
    }

    private bool NeedsRefresh(CredentialEnvelope credentials)
    {
        var now = _clock().ToUnixTimeSeconds();
        return credentials.AccessExpiresAt - now <= (long)RefreshSkew.TotalSeconds;
    }

    private async Task<CredentialEnvelope> RefreshAsync(
        ConnectionProfile profile,
        Uri tokenEndpoint,
        CredentialEnvelope current,
        CancellationToken cancellationToken)
    {
        var values = new List<KeyValuePair<string, string>>
        {
            new("grant_type", "refresh_token"),
            new("refresh_token", current.RefreshToken),
            new("client_id", profile.ClientId),
            new("resource", profile.Resource)
        };
        if (!string.IsNullOrEmpty(current.ClientSecret))
            values.Add(new("client_secret", current.ClientSecret));

        using var request = new HttpRequestMessage(HttpMethod.Post, tokenEndpoint)
        {
            Content = new FormUrlEncodedContent(values)
        };
        using var response = await _http.SendAsync(
            request,
            HttpCompletionOption.ResponseHeadersRead,
            cancellationToken);
        var bytes = await ReadBoundedAsync(response.Content, cancellationToken);

        if (!response.IsSuccessStatusCode)
        {
            var error = ParseOAuthError(bytes);
            if (response.StatusCode == HttpStatusCode.BadRequest
                && string.Equals(error, "invalid_grant", StringComparison.Ordinal))
            {
                throw Reauthentication(profile, "OAuth refresh grant was rejected.");
            }

            throw new HttpRequestException(
                $"OAuth token refresh failed with HTTP {(int)response.StatusCode}.",
                null,
                response.StatusCode);
        }

        using var document = JsonDocument.Parse(bytes);
        var root = document.RootElement;
        var accessToken = root.TryGetProperty("access_token", out var access)
            && access.ValueKind == JsonValueKind.String
            ? access.GetString()
            : null;
        if (string.IsNullOrWhiteSpace(accessToken))
            throw new InvalidOperationException("OAuth refresh response did not contain an access token.");

        var refreshToken = root.TryGetProperty("refresh_token", out var refresh)
            && refresh.ValueKind == JsonValueKind.String
            && !string.IsNullOrWhiteSpace(refresh.GetString())
            ? refresh.GetString()!
            : current.RefreshToken;

        var expiresIn = root.TryGetProperty("expires_in", out var expires)
            && expires.TryGetInt64(out var seconds)
            && seconds > 0
            ? seconds
            : (long)AccessTokenLifetime.TotalSeconds;

        var now = _clock().ToUnixTimeSeconds();
        return current with
        {
            AccessToken = RequireSecret(accessToken, "access token"),
            RefreshToken = RequireSecret(refreshToken, "refresh token"),
            TokenReceivedAt = now,
            AccessExpiresAt = checked(now + expiresIn)
        };
    }

    private ConnectionReauthenticationRequiredException Reauthentication(
        ConnectionProfile profile,
        string message)
    {
        SetState(profile, ConnectionProfileState.ReauthenticationRequired, message);
        return new ConnectionReauthenticationRequiredException(message);
    }

    private async Task<CredentialEnvelope?> LoadCredentialsAsync(
        ConnectionProfile profile,
        CancellationToken cancellationToken)
    {
        var path = CredentialPath(profile);
        if (!File.Exists(path))
            return null;
        var protectedBytes = await File.ReadAllBytesAsync(path, cancellationToken);
        if (protectedBytes.Length is 0 or > SecretLimit)
            throw new InvalidOperationException("Protected OAuth credential envelope is invalid.");

        var plain = Unprotect(protectedBytes);
        try
        {
            var credentials = JsonSerializer.Deserialize<CredentialEnvelope>(plain, JsonOptions)
                ?? throw new InvalidOperationException("OAuth credential envelope is empty.");
            if (!string.Equals(credentials.Issuer, profile.Issuer, StringComparison.Ordinal)
                || !string.Equals(credentials.Resource, profile.Resource, StringComparison.Ordinal)
                || !string.Equals(credentials.ClientId, profile.ClientId, StringComparison.Ordinal))
            {
                throw new InvalidOperationException("OAuth credential envelope does not match the exact ConnectionProfile.");
            }
            return credentials;
        }
        finally
        {
            CryptographicOperations.ZeroMemory(plain);
        }
    }

    private async Task SaveCredentialsAsync(
        ConnectionProfile profile,
        CredentialEnvelope credentials,
        CancellationToken cancellationToken)
    {
        Directory.CreateDirectory(_credentialRoot);
        var plain = JsonSerializer.SerializeToUtf8Bytes(credentials, JsonOptions);
        if (plain.Length > SecretLimit)
            throw new InvalidOperationException("OAuth credential envelope is too large.");
        try
        {
            var protectedBytes = Protect(plain);
            await WriteAtomicAsync(CredentialPath(profile), protectedBytes, cancellationToken);
        }
        finally
        {
            CryptographicOperations.ZeroMemory(plain);
        }
    }

    private string CredentialPath(ConnectionProfile profile) =>
        Path.Combine(_credentialRoot, profile.Key + ".dpapi");

    private void SetState(
        ConnectionProfile profile,
        ConnectionProfileState state,
        string? failure)
    {
        lock (_metadataGate)
        {
            var index = LoadIndex();
            var metadata = new ConnectionProfileMetadata(
                profile,
                state,
                _clock().ToUnixTimeSeconds(),
                failure);
            var existing = index.Profiles.FindIndex(item => item.Profile.Key == profile.Key);
            if (existing >= 0)
                index.Profiles[existing] = metadata;
            else
                index.Profiles.Add(metadata);
            SaveIndex(index);
        }
    }

    private MetadataIndex LoadIndex()
    {
        if (!File.Exists(_metadataPath))
            return new MetadataIndex();
        var bytes = File.ReadAllBytes(_metadataPath);
        var index = JsonSerializer.Deserialize<MetadataIndex>(bytes, JsonOptions)
            ?? throw new InvalidOperationException("ConnectionProfile metadata is empty.");
        if (index.Schema != 1)
            throw new InvalidOperationException("ConnectionProfile metadata schema is unsupported.");
        foreach (var item in index.Profiles)
            _ = ConnectionProfile.Create(
                item.Profile.Issuer,
                item.Profile.Resource,
                item.Profile.ClientId).Key;
        return index;
    }

    private void SaveIndex(MetadataIndex index)
    {
        Directory.CreateDirectory(_root);
        var bytes = JsonSerializer.SerializeToUtf8Bytes(index, JsonOptions);
        WriteAtomic(_metadataPath, bytes);
    }

    private static void RequireTokenEndpoint(ConnectionProfile profile, Uri endpoint)
    {
        if (!endpoint.IsAbsoluteUri
            || !string.Equals(endpoint.Scheme, Uri.UriSchemeHttps, StringComparison.OrdinalIgnoreCase))
        {
            throw new InvalidOperationException("OAuth token endpoint must use HTTPS.");
        }

        var issuer = new Uri(profile.Issuer, UriKind.Absolute);
        if (!string.Equals(issuer.Scheme, endpoint.Scheme, StringComparison.OrdinalIgnoreCase)
            || !string.Equals(issuer.Host, endpoint.Host, StringComparison.OrdinalIgnoreCase)
            || issuer.Port != endpoint.Port)
        {
            throw new InvalidOperationException("OAuth token endpoint must match the ConnectionProfile issuer origin.");
        }
    }

    private static string RequireSecret(string value, string label)
    {
        if (string.IsNullOrWhiteSpace(value)
            || value.Length > SecretLimit
            || value.Any(char.IsControl))
        {
            throw new InvalidOperationException($"OAuth {label} is invalid.");
        }
        return value;
    }

    private static string? OptionalSecret(string? value, string label) =>
        string.IsNullOrEmpty(value) ? null : RequireSecret(value, label);

    private static string? ParseOAuthError(byte[] bytes)
    {
        try
        {
            using var document = JsonDocument.Parse(bytes);
            return document.RootElement.TryGetProperty("error", out var error)
                && error.ValueKind == JsonValueKind.String
                ? error.GetString()
                : null;
        }
        catch (JsonException)
        {
            return null;
        }
    }

    private static async Task<byte[]> ReadBoundedAsync(
        HttpContent content,
        CancellationToken cancellationToken)
    {
        await using var stream = await content.ReadAsStreamAsync(cancellationToken);
        using var buffer = new MemoryStream();
        var chunk = new byte[16 * 1024];
        while (true)
        {
            var read = await stream.ReadAsync(chunk, cancellationToken);
            if (read == 0)
                break;
            if (buffer.Length + read > ResponseLimit)
                throw new InvalidOperationException("OAuth token response is too large.");
            buffer.Write(chunk, 0, read);
        }
        return buffer.ToArray();
    }

    private static async Task WriteAtomicAsync(
        string path,
        byte[] bytes,
        CancellationToken cancellationToken)
    {
        var directory = Path.GetDirectoryName(path)
            ?? throw new InvalidOperationException("Credential path has no directory.");
        Directory.CreateDirectory(directory);
        var temporary = Path.Combine(directory, "." + Path.GetFileName(path) + "." + Guid.NewGuid().ToString("N") + ".tmp");
        try
        {
            await using (var stream = new FileStream(
                temporary,
                FileMode.CreateNew,
                FileAccess.Write,
                FileShare.None,
                16 * 1024,
                FileOptions.WriteThrough | FileOptions.Asynchronous))
            {
                await stream.WriteAsync(bytes, cancellationToken);
                await stream.FlushAsync(cancellationToken);
                stream.Flush(true);
            }
            File.Move(temporary, path, overwrite: true);
        }
        finally
        {
            if (File.Exists(temporary))
                File.Delete(temporary);
        }
    }

    private static void WriteAtomic(string path, byte[] bytes)
    {
        var directory = Path.GetDirectoryName(path)
            ?? throw new InvalidOperationException("Metadata path has no directory.");
        Directory.CreateDirectory(directory);
        var temporary = Path.Combine(directory, "." + Path.GetFileName(path) + "." + Guid.NewGuid().ToString("N") + ".tmp");
        try
        {
            using (var stream = new FileStream(
                temporary,
                FileMode.CreateNew,
                FileAccess.Write,
                FileShare.None,
                16 * 1024,
                FileOptions.WriteThrough))
            {
                stream.Write(bytes);
                stream.Flush(true);
            }
            File.Move(temporary, path, overwrite: true);
        }
        finally
        {
            if (File.Exists(temporary))
                File.Delete(temporary);
        }
    }

    private static byte[] Protect(byte[] input) => Crypt(input, protect: true);
    private static byte[] Unprotect(byte[] input) => Crypt(input, protect: false);

    private static byte[] Crypt(byte[] input, bool protect)
    {
        var pinned = GCHandle.Alloc(input, GCHandleType.Pinned);
        try
        {
            var inputBlob = new DataBlob
            {
                Size = input.Length,
                Data = pinned.AddrOfPinnedObject()
            };
            var outputBlob = new DataBlob();
            var ok = protect
                ? CryptProtectData(
                    ref inputBlob,
                    null,
                    IntPtr.Zero,
                    IntPtr.Zero,
                    IntPtr.Zero,
                    CryptProtectUiForbidden,
                    ref outputBlob)
                : CryptUnprotectData(
                    ref inputBlob,
                    IntPtr.Zero,
                    IntPtr.Zero,
                    IntPtr.Zero,
                    IntPtr.Zero,
                    CryptProtectUiForbidden,
                    ref outputBlob);
            if (!ok)
                throw new InvalidOperationException($"Windows DPAPI failed with error {Marshal.GetLastWin32Error()}.");
            try
            {
                var output = new byte[outputBlob.Size];
                Marshal.Copy(outputBlob.Data, output, 0, output.Length);
                return output;
            }
            finally
            {
                if (outputBlob.Data != IntPtr.Zero)
                    _ = LocalFree(outputBlob.Data);
            }
        }
        finally
        {
            pinned.Free();
        }
    }

    public void Dispose()
    {
        foreach (var refreshLock in _refreshLocks.Values)
            refreshLock.Dispose();
        if (_ownsHttp)
            _http.Dispose();
    }

    private sealed class MetadataIndex
    {
        public int Schema { get; set; } = 1;
        public List<ConnectionProfileMetadata> Profiles { get; set; } = [];
    }

    private sealed record CredentialEnvelope
    {
        public required string Issuer { get; init; }
        public required string Resource { get; init; }
        public required string ClientId { get; init; }
        public required string AccessToken { get; init; }
        public required string RefreshToken { get; init; }
        public string? ClientSecret { get; init; }
        public long TokenReceivedAt { get; init; }
        public long AccessExpiresAt { get; init; }
        public long RefreshExpiresAt { get; init; }
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct DataBlob
    {
        public int Size;
        public IntPtr Data;
    }

    [DllImport("crypt32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool CryptProtectData(
        ref DataBlob dataIn,
        string? description,
        IntPtr optionalEntropy,
        IntPtr reserved,
        IntPtr prompt,
        uint flags,
        ref DataBlob dataOut);

    [DllImport("crypt32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool CryptUnprotectData(
        ref DataBlob dataIn,
        IntPtr description,
        IntPtr optionalEntropy,
        IntPtr reserved,
        IntPtr prompt,
        uint flags,
        ref DataBlob dataOut);

    [DllImport("kernel32.dll")]
    private static extern IntPtr LocalFree(IntPtr memory);
}
