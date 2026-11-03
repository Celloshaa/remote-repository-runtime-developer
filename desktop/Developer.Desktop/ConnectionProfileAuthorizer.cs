using System.Net;
using System.Net.Sockets;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;

namespace Developer.Desktop;

public sealed class ConnectionProfileAuthorizer : IDisposable
{
    private static readonly TimeSpan AuthorizationTimeout = TimeSpan.FromMinutes(5);
    private const int ResponseLimit = 1024 * 1024;

    private readonly ConnectionProfileStore _store;
    private readonly HttpClient _http;
    private readonly bool _ownsHttp;

    public ConnectionProfileAuthorizer(
        ConnectionProfileStore store,
        HttpClient? httpClient = null)
    {
        _store = store;
        _ownsHttp = httpClient is null;
        _http = httpClient ?? new HttpClient { Timeout = TimeSpan.FromSeconds(30) };
    }

    public async Task<ConnectionProfileMetadata> AuthorizeAsync(
        Uri publicOrigin,
        string? profileKey,
        Func<Uri, Task> launchBrowser,
        CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(publicOrigin);
        ArgumentNullException.ThrowIfNull(launchBrowser);
        RequireHttpsOrigin(publicOrigin, "public origin");

        var resourceMetadata = await ReadJsonAsync(
            new Uri(publicOrigin, "/.well-known/oauth-protected-resource"),
            cancellationToken);
        var resource = RequiredHttpsIdentity(resourceMetadata, "resource");
        var issuers = RequiredStringArray(resourceMetadata, "authorization_servers");
        if (issuers.Count != 1)
            throw new InvalidOperationException("OAuth resource metadata must expose exactly one authorization server.");
        var issuer = ConnectionProfile.Create(
            issuers[0],
            resource,
            "discovery-placeholder").Issuer;

        var issuerUri = new Uri(issuer, UriKind.Absolute);
        var serverMetadata = await ReadJsonAsync(
            new Uri(issuerUri, "/.well-known/oauth-authorization-server"),
            cancellationToken);
        var advertisedIssuer = RequiredHttpsIdentity(serverMetadata, "issuer");
        if (!string.Equals(advertisedIssuer, issuer, StringComparison.Ordinal))
            throw new InvalidOperationException("OAuth authorization metadata issuer does not match the resource metadata.");

        var authorizationEndpoint = RequiredIssuerEndpoint(
            issuerUri,
            RequiredHttpsIdentity(serverMetadata, "authorization_endpoint"),
            "authorization endpoint");
        var tokenEndpoint = RequiredIssuerEndpoint(
            issuerUri,
            RequiredHttpsIdentity(serverMetadata, "token_endpoint"),
            "token endpoint");
        var registrationEndpoint = RequiredIssuerEndpoint(
            issuerUri,
            RequiredHttpsIdentity(serverMetadata, "registration_endpoint"),
            "registration endpoint");

        await using var callback = await LoopbackCallback.StartAsync(cancellationToken);
        var redirectUri = callback.RedirectUri;

        var matchingProfiles = _store.List()
            .Where(item =>
                string.Equals(item.Profile.Issuer, issuer, StringComparison.Ordinal)
                && string.Equals(item.Profile.Resource, resource, StringComparison.Ordinal))
            .Select(item => item.Profile)
            .ToArray();

        ConnectionProfile? existingProfile = null;
        if (!string.IsNullOrWhiteSpace(profileKey))
        {
            existingProfile = matchingProfiles
                .SingleOrDefault(profile =>
                    string.Equals(profile.Key, profileKey, StringComparison.Ordinal))
                ?? throw new InvalidOperationException(
                    "Requested ConnectionProfile does not match discovered issuer/resource.");
        }
        else if (matchingProfiles.Length == 1)
        {
            existingProfile = matchingProfiles[0];
        }
        else if (matchingProfiles.Length > 1)
        {
            throw new InvalidOperationException(
                "Multiple ConnectionProfiles match this issuer/resource; select the exact profile.");
        }

        string clientId;
        string? clientSecret;
        if (existingProfile is not null)
        {
            clientId = existingProfile.ClientId;
            clientSecret = await _store.LoadClientSecretAsync(existingProfile, cancellationToken);
        }
        else
        {
            var registration = await RegisterClientAsync(
                registrationEndpoint,
                redirectUri,
                cancellationToken);
            clientId = registration.ClientId;
            clientSecret = registration.ClientSecret;
        }

        var profile = ConnectionProfile.Create(issuer, resource, clientId);
        var state = RandomUrlSafe(32);
        var verifier = RandomUrlSafe(64);
        var challenge = Base64Url(SHA256.HashData(Encoding.ASCII.GetBytes(verifier)));
        var authorizeUri = BuildUri(
            authorizationEndpoint,
            new Dictionary<string, string>
            {
                ["response_type"] = "code",
                ["client_id"] = clientId,
                ["redirect_uri"] = redirectUri.ToString(),
                ["code_challenge"] = challenge,
                ["code_challenge_method"] = "S256",
                ["state"] = state,
                ["resource"] = resource
            });

        await launchBrowser(authorizeUri);
        var result = await callback.WaitAsync(state, AuthorizationTimeout, cancellationToken);
        if (!string.IsNullOrWhiteSpace(result.Error))
            throw new ConnectionReauthenticationRequiredException("OAuth authorization was not completed.");
        if (string.IsNullOrWhiteSpace(result.Code))
            throw new InvalidOperationException("OAuth authorization callback did not contain a code.");

        var token = await ExchangeCodeAsync(
            tokenEndpoint,
            profile,
            redirectUri,
            result.Code,
            verifier,
            clientSecret,
            cancellationToken);

        await _store.SaveAuthorizationAsync(
            profile,
            token.AccessToken,
            token.RefreshToken,
            clientSecret,
            token.ExpiresIn,
            cancellationToken);

        return _store.List().Single(item => item.Profile.Key == profile.Key);
    }

    private async Task<ClientRegistration> RegisterClientAsync(
        Uri endpoint,
        Uri redirectUri,
        CancellationToken cancellationToken)
    {
        var body = JsonSerializer.SerializeToUtf8Bytes(new
        {
            client_name = "Developer Desktop",
            redirect_uris = new[] { redirectUri.ToString() },
            grant_types = new[] { "authorization_code", "refresh_token" },
            response_types = new[] { "code" },
            token_endpoint_auth_method = "none",
            application_type = "native"
        });

        using var request = new HttpRequestMessage(HttpMethod.Post, endpoint)
        {
            Content = new ByteArrayContent(body)
        };
        request.Content.Headers.ContentType =
            new System.Net.Http.Headers.MediaTypeHeaderValue("application/json");
        using var response = await _http.SendAsync(
            request,
            HttpCompletionOption.ResponseHeadersRead,
            cancellationToken);
        var responseBytes = await ReadBoundedAsync(response.Content, cancellationToken);
        if (!response.IsSuccessStatusCode)
            throw new HttpRequestException(
                $"OAuth client registration failed with HTTP {(int)response.StatusCode}.",
                null,
                response.StatusCode);

        using var document = JsonDocument.Parse(responseBytes);
        var root = document.RootElement;
        var clientId = RequiredString(root, "client_id");
        var clientSecret = root.TryGetProperty("client_secret", out var secret)
            && secret.ValueKind == JsonValueKind.String
            && !string.IsNullOrWhiteSpace(secret.GetString())
            ? secret.GetString()
            : null;
        return new ClientRegistration(clientId, clientSecret);
    }

    private async Task<TokenExchange> ExchangeCodeAsync(
        Uri endpoint,
        ConnectionProfile profile,
        Uri redirectUri,
        string code,
        string verifier,
        string? clientSecret,
        CancellationToken cancellationToken)
    {
        var values = new List<KeyValuePair<string, string>>
        {
            new("grant_type", "authorization_code"),
            new("code", code),
            new("client_id", profile.ClientId),
            new("redirect_uri", redirectUri.ToString()),
            new("code_verifier", verifier),
            new("resource", profile.Resource)
        };
        if (!string.IsNullOrEmpty(clientSecret))
            values.Add(new("client_secret", clientSecret));

        using var request = new HttpRequestMessage(HttpMethod.Post, endpoint)
        {
            Content = new FormUrlEncodedContent(values)
        };
        using var response = await _http.SendAsync(
            request,
            HttpCompletionOption.ResponseHeadersRead,
            cancellationToken);
        var bytes = await ReadBoundedAsync(response.Content, cancellationToken);
        if (!response.IsSuccessStatusCode)
            throw new HttpRequestException(
                $"OAuth authorization-code exchange failed with HTTP {(int)response.StatusCode}.",
                null,
                response.StatusCode);

        using var document = JsonDocument.Parse(bytes);
        var root = document.RootElement;
        var accessToken = RequiredString(root, "access_token");
        var refreshToken = RequiredString(root, "refresh_token");
        var expiresIn = root.TryGetProperty("expires_in", out var expires)
            && expires.TryGetInt64(out var seconds)
            && seconds > 0
            ? seconds
            : (long)ConnectionProfileStore.AccessTokenLifetime.TotalSeconds;
        return new TokenExchange(accessToken, refreshToken, expiresIn);
    }

    private async Task<JsonElement> ReadJsonAsync(Uri uri, CancellationToken cancellationToken)
    {
        using var response = await _http.GetAsync(
            uri,
            HttpCompletionOption.ResponseHeadersRead,
            cancellationToken);
        var bytes = await ReadBoundedAsync(response.Content, cancellationToken);
        if (!response.IsSuccessStatusCode)
            throw new HttpRequestException(
                $"OAuth metadata discovery failed with HTTP {(int)response.StatusCode}.",
                null,
                response.StatusCode);
        using var document = JsonDocument.Parse(bytes);
        return document.RootElement.Clone();
    }

    private static string RequiredHttpsIdentity(JsonElement root, string name)
    {
        var value = RequiredString(root, name);
        if (!Uri.TryCreate(value, UriKind.Absolute, out var uri)
            || !string.Equals(uri.Scheme, Uri.UriSchemeHttps, StringComparison.OrdinalIgnoreCase)
            || uri.Fragment.Length != 0)
        {
            throw new InvalidOperationException($"OAuth {name} must be an absolute HTTPS identity.");
        }
        return value;
    }

    private static IReadOnlyList<string> RequiredStringArray(JsonElement root, string name)
    {
        if (!root.TryGetProperty(name, out var value)
            || value.ValueKind != JsonValueKind.Array)
            throw new InvalidOperationException($"OAuth {name} is required.");
        var result = value.EnumerateArray()
            .Where(item => item.ValueKind == JsonValueKind.String)
            .Select(item => item.GetString())
            .Where(item => !string.IsNullOrWhiteSpace(item))
            .Cast<string>()
            .ToArray();
        if (result.Length == 0)
            throw new InvalidOperationException($"OAuth {name} is empty.");
        return result;
    }

    private static string RequiredString(JsonElement root, string name)
    {
        if (!root.TryGetProperty(name, out var value)
            || value.ValueKind != JsonValueKind.String
            || string.IsNullOrWhiteSpace(value.GetString()))
            throw new InvalidOperationException($"OAuth {name} is required.");
        return value.GetString()!;
    }

    private static Uri RequiredIssuerEndpoint(Uri issuer, string value, string label)
    {
        var endpoint = new Uri(value, UriKind.Absolute);
        if (!string.Equals(endpoint.Scheme, issuer.Scheme, StringComparison.OrdinalIgnoreCase)
            || !string.Equals(endpoint.Host, issuer.Host, StringComparison.OrdinalIgnoreCase)
            || endpoint.Port != issuer.Port)
        {
            throw new InvalidOperationException($"OAuth {label} must remain on the exact issuer origin.");
        }
        return endpoint;
    }

    private static void RequireHttpsOrigin(Uri value, string label)
    {
        if (!value.IsAbsoluteUri
            || !string.Equals(value.Scheme, Uri.UriSchemeHttps, StringComparison.OrdinalIgnoreCase)
            || value.Fragment.Length != 0
            || value.Query.Length != 0
            || value.AbsolutePath != "/")
        {
            throw new InvalidOperationException($"OAuth {label} must be an exact HTTPS origin.");
        }
    }

    private static Uri BuildUri(Uri endpoint, IReadOnlyDictionary<string, string> values)
    {
        var query = string.Join(
            "&",
            values.Select(pair =>
                $"{Uri.EscapeDataString(pair.Key)}={Uri.EscapeDataString(pair.Value)}"));
        var builder = new UriBuilder(endpoint) { Query = query };
        return builder.Uri;
    }

    private static string RandomUrlSafe(int bytes)
    {
        var buffer = RandomNumberGenerator.GetBytes(bytes);
        return Base64Url(buffer);
    }

    private static string Base64Url(byte[] bytes) =>
        Convert.ToBase64String(bytes).TrimEnd('=').Replace('+', '-').Replace('/', '_');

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
                throw new InvalidOperationException("OAuth response is too large.");
            buffer.Write(chunk, 0, read);
        }
        return buffer.ToArray();
    }

    public void Dispose()
    {
        if (_ownsHttp)
            _http.Dispose();
    }

    private sealed record ClientRegistration(string ClientId, string? ClientSecret);
    private sealed record TokenExchange(string AccessToken, string RefreshToken, long ExpiresIn);

    private sealed class LoopbackCallback : IAsyncDisposable
    {
        private readonly TcpListener _listener;
        private readonly CancellationTokenSource _lifetime = new();

        private LoopbackCallback(TcpListener listener)
        {
            _listener = listener;
            var endpoint = (IPEndPoint)listener.LocalEndpoint;
            RedirectUri = new Uri($"http://127.0.0.1:{endpoint.Port}/oauth/callback");
        }

        public Uri RedirectUri { get; }

        public static Task<LoopbackCallback> StartAsync(CancellationToken cancellationToken)
        {
            cancellationToken.ThrowIfCancellationRequested();
            var listener = new TcpListener(IPAddress.Loopback, 0);
            listener.Start(1);
            return Task.FromResult(new LoopbackCallback(listener));
        }

        public async Task<CallbackResult> WaitAsync(
            string expectedState,
            TimeSpan timeout,
            CancellationToken cancellationToken)
        {
            using var linked = CancellationTokenSource.CreateLinkedTokenSource(
                cancellationToken,
                _lifetime.Token);
            linked.CancelAfter(timeout);

            while (true)
            {
                using var client = await _listener.AcceptTcpClientAsync(linked.Token);
                await using var stream = client.GetStream();
                using var reader = new StreamReader(
                    stream,
                    Encoding.ASCII,
                    detectEncodingFromByteOrderMarks: false,
                    leaveOpen: true);
                var requestLine = await reader.ReadLineAsync(linked.Token);
                string? line;
                do
                {
                    line = await reader.ReadLineAsync(linked.Token);
                }
                while (!string.IsNullOrEmpty(line));

                if (string.IsNullOrWhiteSpace(requestLine))
                {
                    await WriteResponseAsync(stream, 400, "Invalid OAuth callback.", linked.Token);
                    continue;
                }

                var parts = requestLine.Split(' ', 3, StringSplitOptions.RemoveEmptyEntries);
                if (parts.Length < 2 || !string.Equals(parts[0], "GET", StringComparison.Ordinal))
                {
                    await WriteResponseAsync(stream, 405, "Invalid OAuth callback method.", linked.Token);
                    continue;
                }

                var uri = new Uri(RedirectUri, parts[1]);
                if (!string.Equals(uri.AbsolutePath, RedirectUri.AbsolutePath, StringComparison.Ordinal))
                {
                    await WriteResponseAsync(stream, 404, "OAuth callback path not found.", linked.Token);
                    continue;
                }

                var query = ParseQuery(uri.Query);
                query.TryGetValue("state", out var state);
                if (!string.Equals(state, expectedState, StringComparison.Ordinal))
                {
                    await WriteResponseAsync(stream, 400, "OAuth callback state did not match.", linked.Token);
                    continue;
                }

                await WriteResponseAsync(
                    stream,
                    200,
                    "Authorization received. You can return to Developer.",
                    linked.Token);
                query.TryGetValue("code", out var code);
                query.TryGetValue("error", out var error);
                return new CallbackResult(code, state, error);
            }
        }

        private static async Task WriteResponseAsync(
            NetworkStream stream,
            int status,
            string message,
            CancellationToken cancellationToken)
        {
            var body = Encoding.UTF8.GetBytes(
                $"<!doctype html><meta charset=\"utf-8\"><title>Developer</title><p>{WebUtility.HtmlEncode(message)}</p>");
            var reason = status == 200 ? "OK" : "Bad Request";
            var headers = Encoding.ASCII.GetBytes(
                $"HTTP/1.1 {status} {reason}\r\n" +
                "Content-Type: text/html; charset=utf-8\r\n" +
                $"Content-Length: {body.Length}\r\n" +
                "Connection: close\r\n" +
                "Cache-Control: no-store\r\n\r\n");
            await stream.WriteAsync(headers, cancellationToken);
            await stream.WriteAsync(body, cancellationToken);
            await stream.FlushAsync(cancellationToken);
        }

        private static Dictionary<string, string> ParseQuery(string query)
        {
            var result = new Dictionary<string, string>(StringComparer.Ordinal);
            foreach (var pair in query.TrimStart('?').Split('&', StringSplitOptions.RemoveEmptyEntries))
            {
                var separator = pair.IndexOf('=');
                var key = separator >= 0 ? pair[..separator] : pair;
                var value = separator >= 0 ? pair[(separator + 1)..] : string.Empty;
                result[Uri.UnescapeDataString(key.Replace('+', ' '))] =
                    Uri.UnescapeDataString(value.Replace('+', ' '));
            }
            return result;
        }

        public ValueTask DisposeAsync()
        {
            _lifetime.Cancel();
            _listener.Stop();
            _lifetime.Dispose();
            return ValueTask.CompletedTask;
        }

        public sealed record CallbackResult(string? Code, string? State, string? Error);
    }
}
