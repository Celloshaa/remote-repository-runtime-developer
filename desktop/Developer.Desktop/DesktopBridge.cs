using System.Text.Json;
using Microsoft.UI.Xaml;
using Microsoft.Web.WebView2.Core;
using Microsoft.Windows.AppNotifications;
using Microsoft.Windows.AppNotifications.Builder;

namespace Developer.Desktop;

public sealed class DesktopBridge : IDisposable
{
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        PropertyNamingPolicy = JsonNamingPolicy.CamelCase
    };

    private readonly MainWindow _window;
    private readonly DesktopConfiguration _configuration;
    private readonly AgentControlClient _agent;
    private readonly CloudflareOnboardingClient _onboarding;
    private readonly CredentialCenterClient _credentials;
    private readonly ActivityStreamBridge _activity;
    private readonly ConnectionProfileStore _connectionProfiles;
    private readonly ConnectionProfileAuthorizer _connectionAuthorizer;

    public DesktopBridge(MainWindow window, DesktopConfiguration configuration)
    {
        _window = window;
        _configuration = configuration;
        _agent = new AgentControlClient(configuration);
        _onboarding = new CloudflareOnboardingClient(configuration, _agent);
        _credentials = new CredentialCenterClient(configuration, _agent);
        _activity = new ActivityStreamBridge(configuration);
        _connectionProfiles = new ConnectionProfileStore(configuration);
        _connectionAuthorizer = new ConnectionProfileAuthorizer(_connectionProfiles);
    }

    public void Configure(CoreWebView2 webView)
    {
        webView.WebMessageReceived += WebView_WebMessageReceived;
    }

    private async void WebView_WebMessageReceived(CoreWebView2 sender, CoreWebView2WebMessageReceivedEventArgs args)
    {
        if (!IsTrustedSource(args.Source))
            return;

        string? id = null;
        try
        {
            using var document = JsonDocument.Parse(args.WebMessageAsJson);
            var root = document.RootElement;
            if (!root.TryGetProperty("version", out var version) || version.GetInt32() != 1)
                throw new InvalidOperationException("Unsupported Developer Desktop bridge version.");

            id = root.GetProperty("id").GetString();
            var action = root.GetProperty("action").GetString();
            if (string.IsNullOrWhiteSpace(id) || id.Length > 128 || string.IsNullOrWhiteSpace(action))
                throw new InvalidOperationException("Malformed Developer Desktop bridge request.");

            var payload = root.TryGetProperty("payload", out var value) ? value.Clone() : (JsonElement?)null;
            var result = await DispatchAsync(sender, action, payload);
            PostResponse(sender, id, true, result, null);
        }
        catch (Exception error)
        {
            if (!string.IsNullOrWhiteSpace(id))
                PostResponse(sender, id, false, null, error.Message);
        }
    }

    private async Task<object?> DispatchAsync(CoreWebView2 sender, string action, JsonElement? payload)
    {
        switch (action)
        {
            case "desktop.context":
                return new
                {
                    surface = "desktop",
                    runner = _configuration.Slug,
                    capabilities = new[]
                    {
                        "folder_picker",
                        "repository_root_picker",
                        "artifact_root_picker",
                        "agent_status",
                        "tunnel_reconnect",
                        "agent_restart",
                        "network_apply",
                        "cloudflare_onboarding",
                        "credential_center",
                        "connection_health",
                        "notifications",
                        "tray",
                        "theme",
                        "activity_stream",
                        "owner_stream",
                        "connection_profiles"
                    }
                };

            case "folder.pick":
                return await _window.PickRepositoryFolderAsync();

            case "folder.pickRepositoryRoot":
                return await _window.PickRepositoryRootAsync();

            case "folder.pickArtifactRoot":
                return await _window.PickArtifactRootAsync();

            case "agent.status":
                return await _agent.SendAsync("status");

            case "agent.reconnectTunnel":
                return await _agent.SendAsync("reconnect_tunnel");


            case "agent.reconcileRemoteRelease":
                return await _agent.SendAsync("reconcile_remote_release");
            case "agent.restart":
            {
                await AgentProcessHost.RestartOwnedAsync(_configuration);
                return await _agent.SendAsync("status");
            }

            case "network.apply":
                if (payload is null || payload.Value.ValueKind != JsonValueKind.Object)
                    throw new InvalidOperationException("Network mutation payload is required.");
                return await _agent.SendAsync("network_apply", payload);

            case "connection.health":
            {
                var response = await _agent.SendAsync("connection_health");
                if (!response.TryGetProperty("connection_health", out var connectionHealth))
                    throw new InvalidOperationException("Developer Agent did not return connection health.");
                return connectionHealth.Clone();
            }

            case "onboarding.status":
                return await _onboarding.ExecuteAsync(JsonSerializer.SerializeToElement(new { action = "status" }));

            case "onboarding.profiles":
            {
                var response = await _agent.SendAsync("cloudflare_profiles");
                if (!response.TryGetProperty("cloudflare_profiles", out var profiles))
                    throw new InvalidOperationException("Developer Agent did not return Cloudflare profiles.");
                return profiles.Clone();
            }

            case "onboarding.profile.activate":
                if (payload is null
                    || payload.Value.ValueKind != JsonValueKind.Object
                    || !payload.Value.TryGetProperty("profile_id", out var profileIdValue)
                    || profileIdValue.GetString() is not { } profileId)
                {
                    throw new InvalidOperationException("Cloudflare profile id is required.");
                }
                var activation = await _agent.SendAsync(
                    "cloudflare_profile_activate",
                    profileId: profileId);
                return activation.TryGetProperty("cloudflare_profiles", out var activatedProfiles)
                    ? activatedProfiles.Clone()
                    : JsonSerializer.SerializeToElement(new { kind = "cloudflare_profiles", profiles = Array.Empty<object>() });

            case "onboarding.accounts":
                if (payload is null
                    || payload.Value.ValueKind != JsonValueKind.Object
                    || !payload.Value.TryGetProperty("api_token", out var accountToken))
                {
                    throw new InvalidOperationException("Cloudflare API token is required.");
                }
                return await _onboarding.ExecuteAsync(JsonSerializer.SerializeToElement(new
                {
                    action = "accounts",
                    api_token = accountToken.Clone()
                }, JsonOptions));

            case "onboarding.discover":
                if (payload is null || payload.Value.ValueKind != JsonValueKind.Object)
                    throw new InvalidOperationException("Cloudflare onboarding payload is required.");
                return await _onboarding.ExecuteAsync(JsonSerializer.SerializeToElement(new
                {
                    action = "discover",
                    credentials = payload.Value.GetProperty("credentials").Clone()
                }, JsonOptions));

            case "onboarding.preview":
            case "onboarding.provision":
                if (payload is null || payload.Value.ValueKind != JsonValueKind.Object)
                    throw new InvalidOperationException("Cloudflare onboarding payload is required.");
                var onboardingAction = action["onboarding.".Length..];
                return await _onboarding.ExecuteAsync(JsonSerializer.SerializeToElement(new
                {
                    action = onboardingAction,
                    credentials = payload.Value.GetProperty("credentials").Clone(),
                    zone_id = payload.Value.GetProperty("zone_id").Clone(),
                    candidate = payload.Value.TryGetProperty("candidate", out var candidate)
                        ? candidate.Clone()
                        : JsonSerializer.SerializeToElement(new { }),
                    profile = onboardingAction == "provision"
                        && payload.Value.TryGetProperty("profile", out var profile)
                        ? profile.Clone()
                        : JsonSerializer.SerializeToElement<object?>(null)
                }, JsonOptions));

            case "credentials.status":
                return await _credentials.StatusAsync();

            case "credentials.reveal":
                if (payload is null
                    || payload.Value.ValueKind != JsonValueKind.Object
                    || !payload.Value.TryGetProperty("kind", out var revealKind)
                    || revealKind.GetString() is not { } revealCredential)
                {
                    throw new InvalidOperationException("Credential reveal payload is required.");
                }
                return await _credentials.RevealAsync(revealCredential);

            case "credentials.validate":
                if (payload is null
                    || payload.Value.ValueKind != JsonValueKind.Object
                    || !payload.Value.TryGetProperty("kind", out var validateKind)
                    || validateKind.GetString() is not { } validateCredential)
                {
                    throw new InvalidOperationException("Credential validation payload is required.");
                }
                var validationCandidate =
                    payload.Value.TryGetProperty("value", out var validationValue)
                    && validationValue.ValueKind == JsonValueKind.String
                        ? validationValue.GetString()
                        : null;
                return await _credentials.ValidateAsync(validateCredential, validationCandidate);

            case "credentials.replace":
                if (payload is null
                    || payload.Value.ValueKind != JsonValueKind.Object
                    || !payload.Value.TryGetProperty("kind", out var replaceKind)
                    || replaceKind.GetString() is not { } replaceCredential
                    || !payload.Value.TryGetProperty("value", out var replaceValue)
                    || replaceValue.GetString() is not { } replacement)
                {
                    throw new InvalidOperationException("Credential replacement payload is required.");
                }
                return await _credentials.ReplaceAsync(replaceCredential, replacement);

            case "connectionProfiles.list":
                return new
                {
                    kind = "connection_profiles",
                    profiles = _connectionProfiles.List().Select(ConnectionProfileView).ToArray()
                };

            case "connectionProfiles.authorize":
            {
                if (payload is null
                    || payload.Value.ValueKind != JsonValueKind.Object
                    || !payload.Value.TryGetProperty("public_origin", out var publicOriginValue)
                    || publicOriginValue.GetString() is not { } publicOrigin)
                {
                    throw new InvalidOperationException("ConnectionProfile public origin is required.");
                }
                var profileKey = payload.Value.TryGetProperty("profile_key", out var profileKeyValue)
                    && profileKeyValue.ValueKind == JsonValueKind.String
                    ? profileKeyValue.GetString()
                    : null;
                var authorized = await _connectionAuthorizer.AuthorizeAsync(
                    new Uri(publicOrigin, UriKind.Absolute),
                    profileKey,
                    async uri =>
                    {
                        var launched = await Windows.System.Launcher.LaunchUriAsync(uri);
                        if (!launched)
                            throw new InvalidOperationException("Developer could not open the OAuth authorization browser.");
                    });
                return ConnectionProfileView(authorized);
            }

            case "activity.subscribe":
                if (payload is null || payload.Value.ValueKind != JsonValueKind.Object)
                    throw new InvalidOperationException("Activity subscription payload is required.");
                _activity.Subscribe(payload.Value, activityEvent => PostEvent(sender, activityEvent));
                return new { subscribed = true };

            case "activity.unsubscribe":
                if (payload is null || payload.Value.ValueKind != JsonValueKind.Object)
                    throw new InvalidOperationException("Activity unsubscribe payload is required.");
                _activity.Unsubscribe(payload.Value);
                return new { unsubscribed = true };

            case "owner.subscribe":
                if (payload is null || payload.Value.ValueKind != JsonValueKind.Object)
                    throw new InvalidOperationException("Owner subscription payload is required.");
                _activity.SubscribeOwner(payload.Value, ownerEvent => PostEvent(sender, ownerEvent));
                return new { subscribed = true };

            case "owner.unsubscribe":
                if (payload is null || payload.Value.ValueKind != JsonValueKind.Object)
                    throw new InvalidOperationException("Owner unsubscribe payload is required.");
                _activity.UnsubscribeOwner(payload.Value);
                return new { unsubscribed = true };

            case "notification.show":
                ShowNotification(payload);
                return new { shown = true };

            case "window.show":
                _window.ShowAndActivate();
                return new { shown = true };

            case "window.connectionHealth":
                if (payload is null
                    || payload.Value.ValueKind != JsonValueKind.Object
                    || !payload.Value.TryGetProperty("state", out var connectionStateValue)
                    || connectionStateValue.GetString() is not { } connectionState)
                {
                    throw new InvalidOperationException("Connection health state payload is required.");
                }
                return _window.ApplyConnectionHealthState(connectionState);

            case "theme.set":
                if (payload is null
                    || payload.Value.ValueKind != JsonValueKind.Object
                    || !payload.Value.TryGetProperty("theme", out var themeValue)
                    || themeValue.GetString() is not { } theme)
                {
                    throw new InvalidOperationException("Theme payload is required.");
                }
                return _window.ApplyTheme(theme);

            default:
                throw new InvalidOperationException("Developer Desktop bridge action is not allowed.");
        }
    }

    private static object ConnectionProfileView(ConnectionProfileMetadata metadata) => new
    {
        profile = new
        {
            issuer = metadata.Profile.Issuer,
            resource = metadata.Profile.Resource,
            clientId = metadata.Profile.ClientId,
            key = metadata.Profile.Key
        },
        state = metadata.State == ConnectionProfileState.Ready
            ? "ready"
            : "reauthentication_required",
        updatedAtUnixSeconds = metadata.UpdatedAtUnixSeconds,
        lastFailure = metadata.LastFailure
    };

    private static void ShowNotification(JsonElement? payload)
    {
        if (payload is null || payload.Value.ValueKind != JsonValueKind.Object)
            throw new InvalidOperationException("Notification payload is required.");

        var title = payload.Value.TryGetProperty("title", out var titleValue) ? titleValue.GetString()?.Trim() : null;
        var body = payload.Value.TryGetProperty("body", out var bodyValue) ? bodyValue.GetString()?.Trim() : null;
        if (string.IsNullOrEmpty(title) || title.Length > 120 || (body?.Length ?? 0) > 500)
            throw new InvalidOperationException("Notification title/body is invalid.");

        var builder = new AppNotificationBuilder().AddText(title);
        if (!string.IsNullOrEmpty(body))
            builder.AddText(body);
        AppNotificationManager.Default.Show(builder.BuildNotification());
    }

    private static bool IsTrustedSource(string source)
    {
        return Uri.TryCreate(source, UriKind.Absolute, out var uri)
            && uri.Scheme == "https"
            && uri.Host == "developer.invalid"
            && uri.IsDefaultPort;
    }

    private static void PostResponse(CoreWebView2 webView, string id, bool ok, object? result, string? error)
    {
        var json = JsonSerializer.Serialize(new
        {
            type = "developer.desktop.response",
            id,
            ok,
            result,
            error
        }, JsonOptions);
        webView.PostWebMessageAsJson(json);
    }

    private void PostEvent(CoreWebView2 webView, object activityEvent)
    {
        var json = JsonSerializer.Serialize(new
        {
            type = "developer.desktop.event",
            @event = activityEvent
        }, JsonOptions);
        _ = _window.DispatcherQueue.TryEnqueue(() =>
        {
            try
            {
                webView.PostWebMessageAsJson(json);
            }
            catch (Exception error)
            {
                DesktopDiagnostics.Recoverable("activity-web-message", error);
            }
        });
    }

    public void Dispose()
    {
        _credentials.Dispose();
        _activity.Dispose();
        _connectionAuthorizer.Dispose();
        _connectionProfiles.Dispose();
    }
}
