using System.Collections.Concurrent;
using System.Net.Http.Headers;
using System.Text;
using System.Text.Json;

namespace Developer.Desktop;

public sealed class ActivityStreamBridge : IDisposable
{
    private static readonly TimeSpan ReconnectDelay = TimeSpan.FromSeconds(1);

    private readonly DesktopConfiguration _configuration;
    private readonly HttpClient _client;
    private readonly ConcurrentDictionary<string, CancellationTokenSource> _subscriptions =
        new(StringComparer.Ordinal);
    private readonly ConcurrentDictionary<string, CancellationTokenSource> _ownerSubscriptions =
        new(StringComparer.Ordinal);

    public ActivityStreamBridge(DesktopConfiguration configuration)
    {
        _configuration = configuration;
        _client = new HttpClient(new HttpClientHandler { UseProxy = false })
        {
            BaseAddress = configuration.LocalRunnerOrigin,
            Timeout = Timeout.InfiniteTimeSpan
        };
    }

    public void Subscribe(JsonElement payload, Action<object> emit)
    {
        if (payload.ValueKind != JsonValueKind.Object)
            throw new InvalidOperationException("Activity subscription payload is required.");

        var subscriptionId = RequiredString(payload, "subscription_id");
        var runner = RequiredString(payload, "runner");
        var project = RequiredString(payload, "project");
        var after = RequiredString(payload, "after");
        var session = OptionalString(payload, "session");
        var turnId = OptionalString(payload, "turn_id");

        if (!string.Equals(runner, _configuration.Slug, StringComparison.Ordinal))
            throw new InvalidOperationException("Activity subscription runner does not match this Developer instance.");
        if (subscriptionId.Length > 128 || project.Length > 1024 || after.Length > 4096 || (session?.Length ?? 0) > 128 || (turnId?.Length ?? 0) > 128)
            throw new InvalidOperationException("Activity subscription identity is too long.");
        if (!string.IsNullOrWhiteSpace(turnId) && string.IsNullOrWhiteSpace(session))
            throw new InvalidOperationException("Turn-scoped history subscription requires a Conversation session.");

        var cancellation = new CancellationTokenSource();
        if (!_subscriptions.TryAdd(subscriptionId, cancellation))
        {
            cancellation.Dispose();
            throw new InvalidOperationException("Activity subscription already exists.");
        }

        _ = ObserveAsync(subscriptionId, project, session, turnId, after, emit, cancellation);
    }

    public void Unsubscribe(JsonElement payload)
    {
        if (payload.ValueKind != JsonValueKind.Object)
            throw new InvalidOperationException("Activity unsubscribe payload is required.");
        var subscriptionId = RequiredString(payload, "subscription_id");
        if (_subscriptions.TryGetValue(subscriptionId, out var cancellation))
            cancellation.Cancel();
    }


    public void SubscribeOwner(JsonElement payload, Action<object> emit)
    {
        if (payload.ValueKind != JsonValueKind.Object)
            throw new InvalidOperationException("Owner subscription payload is required.");
        var subscriptionId = RequiredString(payload, "subscription_id");
        var runner = RequiredString(payload, "runner");
        if (!string.Equals(runner, _configuration.Slug, StringComparison.Ordinal))
            throw new InvalidOperationException("Owner subscription runner does not match this Developer instance.");
        if (subscriptionId.Length > 128)
            throw new InvalidOperationException("Owner subscription identity is too long.");

        var cancellation = new CancellationTokenSource();
        if (!_ownerSubscriptions.TryAdd(subscriptionId, cancellation))
        {
            cancellation.Dispose();
            throw new InvalidOperationException("Owner subscription already exists.");
        }
        _ = ObserveOwnerAsync(subscriptionId, emit, cancellation);
    }

    public void UnsubscribeOwner(JsonElement payload)
    {
        if (payload.ValueKind != JsonValueKind.Object)
            throw new InvalidOperationException("Owner unsubscribe payload is required.");
        var subscriptionId = RequiredString(payload, "subscription_id");
        if (_ownerSubscriptions.TryGetValue(subscriptionId, out var cancellation))
            cancellation.Cancel();
    }

    private async Task ObserveOwnerAsync(
        string subscriptionId,
        Action<object> emit,
        CancellationTokenSource ownerCancellation)
    {
        var cancellation = ownerCancellation.Token;
        try
        {
            while (!cancellation.IsCancellationRequested)
            {
                try
                {
                    using var request = new HttpRequestMessage(
                        HttpMethod.Get,
                        $"r/{Uri.EscapeDataString(_configuration.Slug)}/observe");
                    request.Headers.Accept.Add(new MediaTypeWithQualityHeaderValue("text/event-stream"));
                    using var response = await _client.SendAsync(
                        request,
                        HttpCompletionOption.ResponseHeadersRead,
                        cancellation);
                    response.EnsureSuccessStatusCode();
                    if (!string.Equals(
                            response.Content.Headers.ContentType?.MediaType,
                            "text/event-stream",
                            StringComparison.OrdinalIgnoreCase))
                    {
                        throw new InvalidOperationException("Runner owner subscription did not return an event stream.");
                    }

                    emit(new
                    {
                        channel = "owner",
                        subscription_id = subscriptionId,
                        state = "open"
                    });
                    await ReadOwnerEventsAsync(response, subscriptionId, emit, cancellation);

                    if (cancellation.IsCancellationRequested)
                        break;
                    emit(new
                    {
                        channel = "owner",
                        subscription_id = subscriptionId,
                        state = "reconnecting"
                    });
                }
                catch (OperationCanceledException) when (cancellation.IsCancellationRequested)
                {
                    break;
                }
                catch (Exception error)
                {
                    DesktopDiagnostics.Recoverable("owner-stream", error);
                    emit(new
                    {
                        channel = "owner",
                        subscription_id = subscriptionId,
                        state = "reconnecting"
                    });
                }
                await Task.Delay(ReconnectDelay, cancellation);
            }
        }
        catch (OperationCanceledException) when (cancellation.IsCancellationRequested)
        {
        }
        finally
        {
            if (_ownerSubscriptions.TryGetValue(subscriptionId, out var current)
                && ReferenceEquals(current, ownerCancellation))
            {
                _ownerSubscriptions.TryRemove(subscriptionId, out _);
            }
            ownerCancellation.Dispose();
        }
    }

    private async Task ObserveAsync(
        string subscriptionId,
        string project,
        string? session,
        string? turnId,
        string after,
        Action<object> emit,
        CancellationTokenSource ownerCancellation)
    {
        var cancellation = ownerCancellation.Token;
        var lastRevision = after;
        try
        {
            while (!cancellation.IsCancellationRequested)
            {
                try
                {
                    using var request = new HttpRequestMessage(
                        HttpMethod.Get,
                        ActivityPath(project, session, turnId, lastRevision));
                    request.Headers.Accept.Add(new MediaTypeWithQualityHeaderValue("text/event-stream"));
                    request.Headers.TryAddWithoutValidation("Last-Event-ID", lastRevision);

                    using var response = await _client.SendAsync(
                        request,
                        HttpCompletionOption.ResponseHeadersRead,
                        cancellation);
                    response.EnsureSuccessStatusCode();
                    if (!string.Equals(
                            response.Content.Headers.ContentType?.MediaType,
                            "text/event-stream",
                            StringComparison.OrdinalIgnoreCase))
                    {
                        throw new InvalidOperationException("Runner Activity subscription did not return an event stream.");
                    }

                    emit(new
                    {
                        channel = "activity",
                        subscription_id = subscriptionId,
                        state = "open"
                    });

                    await ReadEventsAsync(
                        response,
                        subscriptionId,
                        emit,
                        revision => lastRevision = revision,
                        () => lastRevision,
                        cancellation);

                    if (cancellation.IsCancellationRequested)
                        break;
                    emit(new
                    {
                        channel = "activity",
                        subscription_id = subscriptionId,
                        state = "reconnecting"
                    });
                }
                catch (OperationCanceledException) when (cancellation.IsCancellationRequested)
                {
                    break;
                }
                catch (Exception error)
                {
                    DesktopDiagnostics.Recoverable("activity-stream", error);
                    emit(new
                    {
                        channel = "activity",
                        subscription_id = subscriptionId,
                        state = "reconnecting"
                    });
                }

                await Task.Delay(ReconnectDelay, cancellation);
            }
        }
        catch (OperationCanceledException) when (cancellation.IsCancellationRequested)
        {
        }
        finally
        {
            if (_subscriptions.TryGetValue(subscriptionId, out var current)
                && ReferenceEquals(current, ownerCancellation))
            {
                _subscriptions.TryRemove(subscriptionId, out _);
            }
            ownerCancellation.Dispose();
        }
    }

    private static async Task ReadEventsAsync(
        HttpResponseMessage response,
        string subscriptionId,
        Action<object> emit,
        Action<string> setRevision,
        Func<string> getRevision,
        CancellationToken cancellation)
    {
        await using var stream = await response.Content.ReadAsStreamAsync(cancellation);
        using var reader = new StreamReader(stream, Encoding.UTF8, detectEncodingFromByteOrderMarks: true, leaveOpen: false);
        string? eventName = null;
        string? eventId = null;
        var data = new StringBuilder();

        while (await reader.ReadLineAsync(cancellation) is { } line)
        {
            if (line.Length == 0)
            {
                if (string.Equals(eventName, "activity.changed", StringComparison.Ordinal)
                    && !string.IsNullOrWhiteSpace(eventId)
                    && data.Length > 0
                    && !string.Equals(eventId, getRevision(), StringComparison.Ordinal))
                {
                    var revision = eventId;
                    setRevision(revision);
                    emit(new
                    {
                        channel = "activity",
                        subscription_id = subscriptionId,
                        state = "changed",
                        revision,
                        data = data.ToString()
                    });
                }
                eventName = null;
                eventId = null;
                data.Clear();
                continue;
            }

            if (line[0] == ':')
                continue;

            var separator = line.IndexOf(':');
            var field = separator >= 0 ? line[..separator] : line;
            var value = separator >= 0 ? line[(separator + 1)..] : string.Empty;
            if (value.StartsWith(' '))
                value = value[1..];

            switch (field)
            {
                case "event":
                    eventName = value;
                    break;
                case "id":
                    if (!value.Contains('\0', StringComparison.Ordinal))
                        eventId = value;
                    break;
                case "data":
                    if (data.Length > 0)
                        data.Append('\n');
                    data.Append(value);
                    break;
            }
        }
    }


    private static async Task ReadOwnerEventsAsync(
        HttpResponseMessage response,
        string subscriptionId,
        Action<object> emit,
        CancellationToken cancellation)
    {
        await using var stream = await response.Content.ReadAsStreamAsync(cancellation);
        using var reader = new StreamReader(stream, Encoding.UTF8, detectEncodingFromByteOrderMarks: true, leaveOpen: false);
        string? eventName = null;
        string? eventId = null;
        var data = new StringBuilder();

        while (await reader.ReadLineAsync(cancellation) is { } line)
        {
            if (line.Length == 0)
            {
                if (string.Equals(eventName, "owner.changed", StringComparison.Ordinal)
                    && !string.IsNullOrWhiteSpace(eventId))
                {
                    emit(new
                    {
                        channel = "owner",
                        subscription_id = subscriptionId,
                        state = "changed",
                        revision = eventId,
                        data = data.ToString()
                    });
                }
                eventName = null;
                eventId = null;
                data.Clear();
                continue;
            }

            if (line[0] == ':')
                continue;

            var separator = line.IndexOf(':');
            var field = separator >= 0 ? line[..separator] : line;
            var value = separator >= 0 ? line[(separator + 1)..] : string.Empty;
            if (value.StartsWith(' '))
                value = value[1..];

            switch (field)
            {
                case "event":
                    eventName = value;
                    break;
                case "id":
                    if (!value.Contains('\0', StringComparison.Ordinal))
                        eventId = value;
                    break;
                case "data":
                    if (data.Length > 0)
                        data.Append('\n');
                    data.Append(value);
                    break;
            }
        }
    }

    private string ActivityPath(string project, string? session, string? turnId, string after)
    {
        if (!string.IsNullOrWhiteSpace(turnId))
        {
            return $"r/{Uri.EscapeDataString(_configuration.Slug)}/history/observe"
                + $"?project={Uri.EscapeDataString(project)}"
                + $"&conversation_id={Uri.EscapeDataString(session!)}"
                + $"&turn_id={Uri.EscapeDataString(turnId)}";
        }

        var query = new List<string>
        {
            $"project={Uri.EscapeDataString(project)}",
            $"after={Uri.EscapeDataString(after)}"
        };
        if (!string.IsNullOrWhiteSpace(session))
            query.Add($"session={Uri.EscapeDataString(session)}");
        return $"r/{Uri.EscapeDataString(_configuration.Slug)}/activity?{string.Join("&", query)}";
    }

    private static string RequiredString(JsonElement payload, string name)
    {
        if (!payload.TryGetProperty(name, out var value)
            || value.ValueKind != JsonValueKind.String
            || string.IsNullOrWhiteSpace(value.GetString()))
        {
            throw new InvalidOperationException($"Activity subscription {name} is required.");
        }
        return value.GetString()!;
    }

    private static string? OptionalString(JsonElement payload, string name)
    {
        if (!payload.TryGetProperty(name, out var value) || value.ValueKind == JsonValueKind.Null)
            return null;
        if (value.ValueKind != JsonValueKind.String)
            throw new InvalidOperationException($"Activity subscription {name} is invalid.");
        return string.IsNullOrWhiteSpace(value.GetString()) ? null : value.GetString();
    }

    public void Dispose()
    {
        foreach (var cancellation in _subscriptions.Values)
            cancellation.Cancel();
        foreach (var cancellation in _ownerSubscriptions.Values)
            cancellation.Cancel();
        _client.Dispose();
    }
}
