using System.Net;
using System.Text;
using System.Text.Json;
using Developer.Desktop;

static void Check(bool value, string message)
{
    if (!value) throw new InvalidOperationException(message);
}

var root = Path.Combine(Path.GetTempPath(), "developer-connection-profile-" + Guid.NewGuid().ToString("N"));
Directory.CreateDirectory(root);
try
{
    var configuration = new DesktopConfiguration(
        root,
        "fixture",
        "127.0.0.1:1",
        "7.0.0",
        Path.Combine(root, "runner.exe"),
        Path.Combine(root, "setup.exe"),
        root,
        Path.Combine(root, "profile"),
        Path.Combine(root, "webview.exe"));

    // Exercise actual HTTP routing while changing the canonical settings under one client.
    using (var routed = DeveloperNetworkProxy.CreateClient(configuration, TimeSpan.FromSeconds(5)))
    {
        for (var attempt = 0; attempt < 2; attempt++)
        {
            using var listener = new System.Net.Sockets.TcpListener(IPAddress.Loopback, 0);
            listener.Start();
            var port = ((IPEndPoint)listener.LocalEndpoint).Port;
            File.WriteAllText(Path.Combine(root, "instance-settings.json"), JsonSerializer.Serialize(new
            {
                network = new { mode = "manual", manual = new { scheme = "http", host = "127.0.0.1", port,
                    bypass = new[] { "localhost", "127.0.0.1", "::1" } } }
            }));
            var responseTask = routed.GetStringAsync("http://developer-proxy-test.invalid/check");
            using var connection = await listener.AcceptTcpClientAsync().WaitAsync(TimeSpan.FromSeconds(5));
            using var stream = connection.GetStream();
            using var reader = new StreamReader(stream, Encoding.ASCII, false, 1024, leaveOpen: true);
            var request = await reader.ReadLineAsync();
            Check(request == "GET http://developer-proxy-test.invalid/check HTTP/1.1", "Saved proxy must receive the real request without external DNS or environment proxy.");
            while (!string.IsNullOrEmpty(await reader.ReadLineAsync())) { }
            await stream.WriteAsync(Encoding.ASCII.GetBytes("HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"));
            Check(await responseTask == "ok", "Changing saved proxy must route the next request to the new listener.");
        }
        var start = new System.Diagnostics.ProcessStartInfo();
        start.Environment["HTTPS_PROXY"] = "http://unrelated.invalid:1";
        new DeveloperNetworkProxy(configuration).ApplyTo(start);
        Check(start.Environment["HTTPS_PROXY"]!.StartsWith("http://127.0.0.1:"), "Onboarding child must use Developer settings instead of inherited proxy.");
        File.WriteAllText(Path.Combine(root, "instance-settings.json"), "{\"network\":{\"mode\":\"direct\"}}");
        var policy = new DeveloperNetworkProxy(configuration);
        policy.ApplyTo(start);
        Check(!start.Environment.ContainsKey("HTTPS_PROXY") && start.Environment["NO_PROXY"] == "*", "Direct mode must remove inherited proxies from onboarding.");
        Check(policy.IsBypassed(new Uri("https://example.invalid")), "Direct mode must bypass the proxy.");
        File.Delete(Path.Combine(root, "instance-settings.json"));
    }

    long now = 1_800_000_000;
    var handler = new RefreshHandler();
    using var http = new HttpClient(handler);

    var profileA = ConnectionProfile.Create(
        "https://issuer.example",
        "https://resource-a.example",
        "client-a");
    var profileB = ConnectionProfile.Create(
        "https://issuer.example",
        "https://resource-b.example",
        "client-b");
    var otherIssuer = ConnectionProfile.Create(
        "https://issuer-2.example",
        "https://resource-a.example",
        "client-a");
    var otherClient = ConnectionProfile.Create(
        "https://issuer.example",
        "https://resource-a.example",
        "client-a-2");

    Check(profileA.Key != profileB.Key, "resource must participate in ConnectionProfile identity");
    Check(profileA.Key != otherIssuer.Key, "issuer must participate in ConnectionProfile identity");
    Check(profileA.Key != otherClient.Key, "client identity must participate in ConnectionProfile identity");

    Check(
        ConnectionProfileStore.AccessTokenLifetime == TimeSpan.FromDays(90),
        "client access-token policy fallback must remain 90 days");
    Check(
        ConnectionProfileStore.RefreshGrantLifetime == TimeSpan.FromDays(365),
        "client refresh-grant policy must remain 365 days");

    using (var store = new ConnectionProfileStore(
        configuration,
        http,
        () => DateTimeOffset.FromUnixTimeSeconds(now)))
    {
        await store.SaveAuthorizationAsync(
            profileA,
            "access-a-1",
            "refresh-a-1",
            "secret-a",
            expiresInSeconds: 1);
        await store.SaveAuthorizationAsync(
            profileB,
            "access-b-1",
            "refresh-b-1",
            null,
            expiresInSeconds: 3600);
    }

    using (var restarted = new ConnectionProfileStore(
        configuration,
        http,
        () => DateTimeOffset.FromUnixTimeSeconds(now)))
    {
        var metadata = restarted.List();
        Check(metadata.Count == 2, "restart must retain independently stored profiles");
        Check(metadata.All(item => item.State == ConnectionProfileState.Ready), "restart must retain ready state");
        Check(metadata.Any(item => item.Profile.ClientId == "client-a"), "OAuth client identity must persist");
    }

    now += 10;
    handler.Mode = RefreshMode.Success;
    handler.ExpectedRefreshToken = "refresh-a-1";
    using (var store = new ConnectionProfileStore(
        configuration,
        http,
        () => DateTimeOffset.FromUnixTimeSeconds(now)))
    {
        var baseline = handler.RequestCount;
        var tasks = Enumerable.Range(0, 8)
            .Select(_ => store.GetAccessTokenAsync(profileA, new Uri("https://issuer.example/token")))
            .ToArray();
        var tokens = await Task.WhenAll(tasks);
        Check(tokens.All(token => token == "access-a-2"), "concurrent callers must receive the same refreshed token");
        Check(handler.RequestCount - baseline == 1, "refresh must be single-flight per ConnectionProfile");

        var b = await store.GetAccessTokenAsync(profileB, new Uri("https://issuer.example/token"));
        Check(b == "access-b-1", "unexpired unrelated profile must remain usable");
        Check(handler.RequestCount - baseline == 1, "unexpired unrelated profile must not trigger refresh");
    }

    // Force another refresh without issuing a replacement refresh token. The previous token
    // must have been retained from the first response.
    now += 4000;
    handler.ExpectedRefreshToken = "refresh-a-1";
    using (var store = new ConnectionProfileStore(
        configuration,
        http,
        () => DateTimeOffset.FromUnixTimeSeconds(now)))
    {
        var baseline = handler.RequestCount;
        var token = await store.GetAccessTokenAsync(profileA, new Uri("https://issuer.example/token"));
        Check(token == "access-a-2", "second refresh must still succeed with retained refresh token");
        Check(handler.RequestCount - baseline == 1, "expired profile should issue exactly one refresh exchange");
    }

    var metadataPath = Path.Combine(root, "desktop", "oauth", "connection-profiles.json");
    var metadataText = await File.ReadAllTextAsync(metadataPath);
    foreach (var secret in new[]
    {
        "access-a-1", "access-a-2", "refresh-a-1", "secret-a", "access-b-1", "refresh-b-1"
    })
    {
        Check(!metadataText.Contains(secret, StringComparison.Ordinal), "metadata must not contain secret material");
    }

    foreach (var credential in Directory.GetFiles(
        Path.Combine(root, "desktop", "oauth", "credentials"),
        "*.dpapi"))
    {
        var bytes = await File.ReadAllBytesAsync(credential);
        var printable = Encoding.UTF8.GetString(bytes);
        Check(!printable.Contains("refresh-a-1", StringComparison.Ordinal), "DPAPI file contains plaintext refresh token");
        Check(!printable.Contains("access-a-2", StringComparison.Ordinal), "DPAPI file contains plaintext access token");
    }

    using (var store = new ConnectionProfileStore(
        configuration,
        http,
        () => DateTimeOffset.FromUnixTimeSeconds(now)))
    {
        await store.SaveAuthorizationAsync(
            profileA,
            "access-a-expired",
            "refresh-a-invalid",
            "secret-a",
            expiresInSeconds: 1);
    }
    now += 10;
    handler.Mode = RefreshMode.InvalidGrant;
    handler.ExpectedRefreshToken = "refresh-a-invalid";
    using (var store = new ConnectionProfileStore(
        configuration,
        http,
        () => DateTimeOffset.FromUnixTimeSeconds(now)))
    {
        try
        {
            _ = await store.GetAccessTokenAsync(profileA, new Uri("https://issuer.example/token"));
            throw new InvalidOperationException("invalid_grant should require reauthentication");
        }
        catch (ConnectionReauthenticationRequiredException)
        {
        }

        var metadata = store.List();
        Check(
            metadata.Single(item => item.Profile.Key == profileA.Key).State
                == ConnectionProfileState.ReauthenticationRequired,
            "invalid_grant must mark only the exact profile");
        Check(
            metadata.Single(item => item.Profile.Key == profileB.Key).State
                == ConnectionProfileState.Ready,
            "invalid_grant must not invalidate unrelated profiles");
    }

    using (var store = new ConnectionProfileStore(
        configuration,
        http,
        () => DateTimeOffset.FromUnixTimeSeconds(now)))
    {
        await store.SaveAuthorizationAsync(
            profileA,
            "access-a-outage",
            "refresh-a-outage",
            null,
            expiresInSeconds: 1);
    }
    now += 10;
    handler.Mode = RefreshMode.Outage;
    handler.ExpectedRefreshToken = "refresh-a-outage";
    using (var store = new ConnectionProfileStore(
        configuration,
        http,
        () => DateTimeOffset.FromUnixTimeSeconds(now)))
    {
        try
        {
            _ = await store.GetAccessTokenAsync(profileA, new Uri("https://issuer.example/token"));
            throw new InvalidOperationException("provider outage should surface as retryable failure");
        }
        catch (HttpRequestException)
        {
        }
        Check(
            store.List().Single(item => item.Profile.Key == profileA.Key).State
                == ConnectionProfileState.Ready,
            "provider outage must preserve profile state and credentials");
    }

    handler.Mode = RefreshMode.Success;
    handler.ExpectedRefreshToken = "refresh-a-outage";
    using (var store = new ConnectionProfileStore(
        configuration,
        http,
        () => DateTimeOffset.FromUnixTimeSeconds(now)))
    {
        var recovered = await store.GetAccessTokenAsync(profileA, new Uri("https://issuer.example/token"));
        Check(recovered == "access-a-2", "credentials must remain usable after provider outage");
    }


    var authorizationRoot = Path.Combine(root, "native-authorization");
    Directory.CreateDirectory(authorizationRoot);
    var authorizationConfiguration = new DesktopConfiguration(
        authorizationRoot,
        "fixture-auth",
        "127.0.0.1:1",
        "7.0.0",
        Path.Combine(authorizationRoot, "runner.exe"),
        Path.Combine(authorizationRoot, "setup.exe"),
        authorizationRoot,
        Path.Combine(authorizationRoot, "profile"),
        Path.Combine(authorizationRoot, "webview.exe"));
    var authorizationHandler = new AuthorizationHandler();
    using var authorizationHttp = new HttpClient(authorizationHandler);

    async Task LaunchAuthorizationCallback(Uri authorizeUri)
    {
        var query = AuthorizationHandler.ParseQuery(authorizeUri.Query);
        Check(query["client_id"] == "client-native", "authorization must use durable registered client identity");
        Check(query["resource"] == "https://resource-c.example", "authorization must bind exact resource");
        Check(query["code_challenge_method"] == "S256", "authorization must use PKCE S256");
        var redirect = new Uri(query["redirect_uri"]);
        var state = query["state"];
        _ = Task.Run(async () =>
        {
            await Task.Delay(25);
            using var callbackClient = new HttpClient();
            var wrongCallback = new UriBuilder(redirect)
            {
                Query = "code=attacker-code&state=wrong-state"
            }.Uri;
            using (var wrongResponse = await callbackClient.GetAsync(wrongCallback))
            {
                Check(
                    wrongResponse.StatusCode == HttpStatusCode.BadRequest,
                    "wrong-state loopback callback must be rejected without consuming authorization");
            }

            var callback = new UriBuilder(redirect)
            {
                Query = "code=fixture-code&state=" + Uri.EscapeDataString(state)
            }.Uri;
            using var response = await callbackClient.GetAsync(callback);
            response.EnsureSuccessStatusCode();
        });
        await Task.CompletedTask;
    }

    string firstAuthorizedKey;
    using (var authorizationStore = new ConnectionProfileStore(
        authorizationConfiguration,
        authorizationHttp,
        () => DateTimeOffset.FromUnixTimeSeconds(now)))
    using (var authorizer = new ConnectionProfileAuthorizer(
        authorizationStore,
        authorizationHttp))
    {
        var authorized = await authorizer.AuthorizeAsync(
            new Uri("https://resource-c.example/"),
            null,
            LaunchAuthorizationCallback);
        Check(authorized.Profile.Issuer == "https://issuer-c.example", "discovered issuer must become profile identity");
        Check(authorized.Profile.Resource == "https://resource-c.example", "discovered resource must become profile identity");
        Check(authorized.Profile.ClientId == "client-native", "DCR client identity must become profile identity");
        firstAuthorizedKey = authorized.Profile.Key;
    }
    Check(authorizationHandler.RegistrationCount == 1, "first native authorization must register exactly one OAuth client");
    Check(authorizationHandler.TokenExchangeCount == 1, "first native authorization must exchange exactly one code");

    // Restart and authorize again without an explicit profile key. The unique exact issuer/resource
    // match must reuse the registered client rather than issuing another DCR request.
    using (var restartedAuthorizationStore = new ConnectionProfileStore(
        authorizationConfiguration,
        authorizationHttp,
        () => DateTimeOffset.FromUnixTimeSeconds(now)))
    using (var restartedAuthorizer = new ConnectionProfileAuthorizer(
        restartedAuthorizationStore,
        authorizationHttp))
    {
        var reauthorized = await restartedAuthorizer.AuthorizeAsync(
            new Uri("https://resource-c.example/"),
            null,
            LaunchAuthorizationCallback);
        Check(reauthorized.Profile.Key == firstAuthorizedKey, "restart reauthorization must preserve exact ConnectionProfile identity");
    }
    Check(authorizationHandler.RegistrationCount == 1, "restart reauthorization must not register a new OAuth client");
    Check(authorizationHandler.TokenExchangeCount == 2, "restart reauthorization must perform only the new authorization-code exchange");
    Console.WriteLine("CONNECTION_PROFILE_EXACT_IDENTITY=PASS");
    Console.WriteLine("CONNECTION_PROFILE_RESTART=PASS");
    Console.WriteLine("CONNECTION_PROFILE_SINGLE_FLIGHT=PASS");
    Console.WriteLine("CONNECTION_PROFILE_REFRESH_RETENTION=PASS");
    Console.WriteLine("CONNECTION_PROFILE_INVALID_GRANT_ISOLATION=PASS");
    Console.WriteLine("CONNECTION_PROFILE_OUTAGE_PRESERVATION=PASS");
    Console.WriteLine("CONNECTION_PROFILE_DPAPI=PASS");
    Console.WriteLine("CONNECTION_PROFILE_NATIVE_AUTHORIZATION=PASS");
    Console.WriteLine("CONNECTION_PROFILE_CLIENT_REUSE=PASS");
    Console.WriteLine("CONNECTION_PROFILE_90_365_POLICY=PASS");
    Console.WriteLine("CONNECTION_PROFILE_CALLBACK_STATE=PASS");
}
finally
{
    try { Directory.Delete(root, recursive: true); } catch { }
}

enum RefreshMode
{
    Success,
    InvalidGrant,
    Outage
}

sealed class RefreshHandler : HttpMessageHandler
{
    public int RequestCount;
    public RefreshMode Mode;
    public string ExpectedRefreshToken = string.Empty;

    protected override async Task<HttpResponseMessage> SendAsync(
        HttpRequestMessage request,
        CancellationToken cancellationToken)
    {
        Interlocked.Increment(ref RequestCount);
        await Task.Delay(60, cancellationToken);

        if (request.RequestUri is null
            || !string.Equals(request.RequestUri.GetLeftPart(UriPartial.Authority), "https://issuer.example", StringComparison.Ordinal))
        {
            throw new InvalidOperationException("refresh request escaped exact issuer origin");
        }

        Check(
            !request.RequestUri.Query.Contains("refresh", StringComparison.OrdinalIgnoreCase),
            "secret material must not enter URL query");

        var body = await request.Content!.ReadAsStringAsync(cancellationToken);
        var expectedRefresh = Uri.EscapeDataString(ExpectedRefreshToken);
        Check(
            body.Contains("refresh_token=" + expectedRefresh, StringComparison.Ordinal),
            "refresh exchange did not use the expected durable refresh token");
        Check(
            body.Contains("resource=https%3A%2F%2Fresource-a.example", StringComparison.Ordinal),
            "refresh exchange did not carry exact resource indicator");

        return Mode switch
        {
            RefreshMode.Success => Json(
                HttpStatusCode.OK,
                """{"access_token":"access-a-2","token_type":"Bearer","expires_in":3600}"""),
            RefreshMode.InvalidGrant => Json(
                HttpStatusCode.BadRequest,
                """{"error":"invalid_grant"}"""),
            _ => Json(
                HttpStatusCode.ServiceUnavailable,
                """{"error":"temporarily_unavailable"}""")
        };
    }

    private static HttpResponseMessage Json(HttpStatusCode status, string content) =>
        new(status)
        {
            Content = new StringContent(content, Encoding.UTF8, "application/json")
        };

    private static void Check(bool value, string message)
    {
        if (!value) throw new InvalidOperationException(message);
    }
}

sealed class AuthorizationHandler : HttpMessageHandler
{
    public int RegistrationCount;
    public int TokenExchangeCount;

    protected override async Task<HttpResponseMessage> SendAsync(
        HttpRequestMessage request,
        CancellationToken cancellationToken)
    {
        var uri = request.RequestUri
            ?? throw new InvalidOperationException("authorization request has no URI");

        if (request.Method == HttpMethod.Get
            && uri == new Uri("https://resource-c.example/.well-known/oauth-protected-resource"))
        {
            return Json(
                HttpStatusCode.OK,
                """{"resource":"https://resource-c.example","authorization_servers":["https://issuer-c.example"]}""");
        }

        if (request.Method == HttpMethod.Get
            && uri == new Uri("https://issuer-c.example/.well-known/oauth-authorization-server"))
        {
            return Json(
                HttpStatusCode.OK,
                """{"issuer":"https://issuer-c.example","authorization_endpoint":"https://issuer-c.example/authorize","token_endpoint":"https://issuer-c.example/token","registration_endpoint":"https://issuer-c.example/register"}""");
        }

        if (request.Method == HttpMethod.Post
            && uri == new Uri("https://issuer-c.example/register"))
        {
            Interlocked.Increment(ref RegistrationCount);
            var body = await request.Content!.ReadAsStringAsync(cancellationToken);
            using var registration = JsonDocument.Parse(body);
            var redirect = registration.RootElement
                .GetProperty("redirect_uris")[0]
                .GetString()
                ?? throw new InvalidOperationException("DCR redirect URI missing");
            Check(
                Uri.TryCreate(redirect, UriKind.Absolute, out var redirectUri)
                    && redirectUri.Host == "127.0.0.1"
                    && redirectUri.AbsolutePath == "/oauth/callback",
                "DCR must register the native loopback callback");
            Check(
                registration.RootElement.GetProperty("application_type").GetString() == "native",
                "DCR must register a native client");
            return Json(
                HttpStatusCode.Created,
                """{"client_id":"client-native","token_endpoint_auth_method":"none"}""");
        }

        if (request.Method == HttpMethod.Post
            && uri == new Uri("https://issuer-c.example/token"))
        {
            Interlocked.Increment(ref TokenExchangeCount);
            var body = await request.Content!.ReadAsStringAsync(cancellationToken);
            Check(
                body.Contains("grant_type=authorization_code", StringComparison.Ordinal),
                "native authorization must exchange an authorization code");
            Check(
                body.Contains("client_id=client-native", StringComparison.Ordinal),
                "native authorization must reuse the registered client ID");
            Check(
                body.Contains("resource=https%3A%2F%2Fresource-c.example", StringComparison.Ordinal),
                "native authorization must bind the exact resource");
            Check(
                body.Contains("code_verifier=", StringComparison.Ordinal),
                "native authorization must send PKCE verifier");
            return Json(
                HttpStatusCode.OK,
                $@"{{""access_token"":""access-c-{TokenExchangeCount}"",""refresh_token"":""refresh-c-{TokenExchangeCount}"",""token_type"":""Bearer"",""expires_in"":3600}}");
        }

        throw new InvalidOperationException(
            $"unexpected authorization HTTP request: {request.Method} {uri}");
    }

    public static Dictionary<string, string> ParseQuery(string query)
    {
        var result = new Dictionary<string, string>(StringComparer.Ordinal);
        foreach (var pair in query.TrimStart('?')
                     .Split('&', StringSplitOptions.RemoveEmptyEntries))
        {
            var separator = pair.IndexOf('=');
            var key = separator >= 0 ? pair[..separator] : pair;
            var value = separator >= 0 ? pair[(separator + 1)..] : string.Empty;
            result[Uri.UnescapeDataString(key.Replace('+', ' '))] =
                Uri.UnescapeDataString(value.Replace('+', ' '));
        }
        return result;
    }

    private static HttpResponseMessage Json(HttpStatusCode status, string content) =>
        new(status)
        {
            Content = new StringContent(content, Encoding.UTF8, "application/json")
        };

    private static void Check(bool value, string message)
    {
        if (!value) throw new InvalidOperationException(message);
    }
}
