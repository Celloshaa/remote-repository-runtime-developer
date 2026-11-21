using System.Net;
using System.Net.Http.Headers;
using System.Text.Json;
using Microsoft.Web.WebView2.Core;
using Windows.Storage.Streams;

namespace Developer.Desktop;

public sealed class LocalOwnerTransport : IDisposable
{
    public const string ShellOrigin = "https://developer.invalid";
    private const ulong RequestBodyLimit = 16 * 1024 * 1024;

    private static readonly HashSet<string> AllowedMethods = new(StringComparer.Ordinal)
    {
        "GET", "POST", "PUT", "DELETE"
    };

    private static readonly string[] ForwardRequestHeaders =
    {
        "Accept",
        "MCP-Protocol-Version",
        "Mcp-Method",
        "Mcp-Name",
        "Mcp-Param-Lease"
    };

    private static readonly IReadOnlyDictionary<string, string> StaticContentTypes =
        new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase)
        {
            [".html"] = "text/html; charset=utf-8",
            [".js"] = "text/javascript; charset=utf-8",
            [".css"] = "text/css; charset=utf-8",
            [".json"] = "application/json; charset=utf-8",
            [".svg"] = "image/svg+xml",
            [".png"] = "image/png",
            [".jpg"] = "image/jpeg",
            [".jpeg"] = "image/jpeg",
            [".ico"] = "image/x-icon",
            [".woff"] = "font/woff",
            [".woff2"] = "font/woff2",
            [".map"] = "application/json; charset=utf-8"
        };

    private readonly DesktopConfiguration _configuration;
    private readonly HttpClient _client;

    public LocalOwnerTransport(DesktopConfiguration configuration)
    {
        _configuration = configuration;
        _client = new HttpClient(new HttpClientHandler { UseProxy = false })
        {
            BaseAddress = configuration.LocalRunnerOrigin,
            // Component extraction and workspace tools can legitimately outlive a UI request
            // deadline. The Agent owns operation lifetime; transport must not report a false
            // failure while that operation continues locally.
            Timeout = Timeout.InfiniteTimeSpan
        };
    }

    public void Configure(CoreWebView2 webView)
    {
        // WebResourceRequested is intentionally the only authority for this synthetic HTTPS origin.
        // WebView2 does not fire WebResourceRequested for URLs owned by
        // SetVirtualHostNameToFolderMapping, so mixing the two makes /r/_runners unreachable.
        webView.AddWebResourceRequestedFilter(
            $"{ShellOrigin}/*",
            CoreWebView2WebResourceContext.All);
        webView.WebResourceRequested += WebView_WebResourceRequested;
        DesktopDiagnostics.Transport("configured synthetic origin");
    }

    private async void WebView_WebResourceRequested(
        CoreWebView2 sender,
        CoreWebView2WebResourceRequestedEventArgs args)
    {
        var deferral = args.GetDeferral();
        try
        {
            args.Response = await CreateResponseAsync(sender.Environment, args.Request);
        }
        catch (Exception error)
        {
            DesktopDiagnostics.Transport($"request failure {error.GetType().Name}");
            try
            {
                args.Response = await JsonResponseAsync(
                    sender.Environment,
                    HttpStatusCode.ServiceUnavailable,
                    new { error = $"Local Developer Agent unavailable: {error.Message}" });
            }
            catch (Exception responseError)
            {
                DesktopDiagnostics.Recoverable("owner-transport-error-response", responseError);
            }
        }
        finally
        {
            deferral.Complete();
        }
    }

    private async Task<CoreWebView2WebResourceResponse> CreateResponseAsync(
        CoreWebView2Environment environment,
        CoreWebView2WebResourceRequest request)
    {
        if (!Uri.TryCreate(request.Uri, UriKind.Absolute, out var requested)
            || requested.Scheme != "https"
            || requested.Host != "developer.invalid"
            || !requested.IsDefaultPort)
        {
            return await JsonResponseAsync(
                environment,
                HttpStatusCode.Forbidden,
                new { error = "Desktop transport rejected an untrusted origin." });
        }

        if (request.Method == "GET")
        {
            var staticResponse = await TryStaticResponseAsync(environment, requested);
            if (staticResponse is not null)
                return staticResponse;
        }

        if (!AllowedMethods.Contains(request.Method))
        {
            return await JsonResponseAsync(
                environment,
                HttpStatusCode.MethodNotAllowed,
                new { error = "Desktop transport method is not allowed." });
        }

        if (requested.AbsolutePath == "/r/_runners")
        {
            if (request.Method != "GET")
            {
                return await JsonResponseAsync(
                    environment,
                    HttpStatusCode.MethodNotAllowed,
                    new { error = "GET required." });
            }

            DesktopDiagnostics.Transport("GET /r/_runners -> local 200");
            return await JsonResponseAsync(environment, HttpStatusCode.OK, new
            {
                runners = new[]
                {
                    new { slug = _configuration.Slug, origin = ShellOrigin }
                }
            });
        }

        var prefix = $"/r/{_configuration.Slug}";
        if (requested.AbsolutePath != prefix
            && !requested.AbsolutePath.StartsWith(prefix + "/", StringComparison.Ordinal))
        {
            var status = requested.AbsolutePath.StartsWith("/r/", StringComparison.Ordinal)
                ? HttpStatusCode.Forbidden
                : HttpStatusCode.NotFound;
            return await JsonResponseAsync(
                environment,
                status,
                new { error = status == HttpStatusCode.NotFound
                    ? "Desktop resource was not found."
                    : "Desktop transport can access only this Developer instance." });
        }

        if (request.Method == "GET"
            && requested.AbsolutePath == $"{prefix}/activity"
            && request.Headers.Contains("Accept")
            && request.Headers.GetHeader("Accept")
                .Split(',')
                .Any(media => media.Trim().StartsWith("text/event-stream", StringComparison.OrdinalIgnoreCase)))
        {
            DesktopDiagnostics.Transport("Activity SSE is owned by the trusted Desktop bridge");
            return await EmptyResponseAsync(environment, HttpStatusCode.NoContent);
        }

        var relative = requested.PathAndQuery.TrimStart('/');
        using var message = new HttpRequestMessage(new HttpMethod(request.Method), relative);
        foreach (var header in ForwardRequestHeaders)
        {
            if (request.Headers.Contains(header))
                _ = message.Headers.TryAddWithoutValidation(header, request.Headers.GetHeader(header));
        }

        if (request.Content is not null && request.Method is ("POST" or "PUT" or "DELETE"))
        {
            var bytes = await ReadAllAsync(request.Content);
            var content = new ByteArrayContent(bytes);
            if (request.Headers.Contains("Content-Type"))
            {
                var contentType = request.Headers.GetHeader("Content-Type");
                if (MediaTypeHeaderValue.TryParse(contentType, out var parsed))
                    content.Headers.ContentType = parsed;
            }
            message.Content = content;
        }

        using var response = await _client.SendAsync(message, HttpCompletionOption.ResponseHeadersRead);
        if (string.Equals(
                response.Content.Headers.ContentType?.MediaType,
                "text/event-stream",
                StringComparison.OrdinalIgnoreCase))
        {
            throw new InvalidOperationException(
                "Desktop live streams must use the trusted streaming bridge, not the buffered owner transport.");
        }
        var contentTypeHeader = response.Content.Headers.ContentType?.ToString() ?? "application/json";
        contentTypeHeader = SanitizeHeader(contentTypeHeader);
        var cache = SanitizeHeader(response.Headers.CacheControl?.ToString() ?? "no-store");
        var headers = $"Content-Type: {contentTypeHeader}\r\nCache-Control: {cache}\r\n";
        var contentStream = await ResponseStreamAsync(response.Content);

        if (requested.AbsolutePath == $"{prefix}/onboarding")
            DesktopDiagnostics.Transport($"{request.Method} onboarding -> agent {(int)response.StatusCode}");

        return environment.CreateWebResourceResponse(
            contentStream,
            (int)response.StatusCode,
            response.ReasonPhrase ?? response.StatusCode.ToString(),
            headers);
    }

    private async Task<CoreWebView2WebResourceResponse?> TryStaticResponseAsync(
        CoreWebView2Environment environment,
        Uri requested)
    {
        var relative = requested.GetComponents(UriComponents.Path, UriFormat.Unescaped).TrimStart('/');
        if (string.IsNullOrWhiteSpace(relative))
            relative = "index.html";

        var root = Path.GetFullPath(_configuration.StaticContentDirectory);
        var candidate = Path.GetFullPath(Path.Combine(
            root,
            relative.Replace('/', Path.DirectorySeparatorChar)));
        var rootPrefix = root.EndsWith(Path.DirectorySeparatorChar)
            ? root
            : root + Path.DirectorySeparatorChar;

        if (!candidate.StartsWith(rootPrefix, StringComparison.OrdinalIgnoreCase)
            && !string.Equals(candidate, root, StringComparison.OrdinalIgnoreCase))
        {
            return await JsonResponseAsync(
                environment,
                HttpStatusCode.Forbidden,
                new { error = "Desktop static resource escaped the packaged UI root." });
        }

        if (!File.Exists(candidate))
            return null;

        var bytes = await File.ReadAllBytesAsync(candidate);
        var stream = await RandomAccessStreamAsync(bytes);
        var extension = Path.GetExtension(candidate);
        var contentType = StaticContentTypes.TryGetValue(extension, out var known)
            ? known
            : "application/octet-stream";

        if (string.Equals(relative, "index.html", StringComparison.OrdinalIgnoreCase))
            DesktopDiagnostics.Transport("GET /index.html -> static 200");

        return environment.CreateWebResourceResponse(
            stream,
            (int)HttpStatusCode.OK,
            "OK",
            $"Content-Type: {contentType}\r\nCache-Control: no-store\r\n");
    }

    private static async Task<byte[]> ReadAllAsync(IRandomAccessStream stream)
    {
        if (stream.Size > RequestBodyLimit)
            throw new InvalidOperationException("Desktop transport request body exceeds the allowed size.");
        if (stream.Size == 0)
            return Array.Empty<byte>();

        var length = checked((uint)stream.Size);
        using var reader = new DataReader(stream.GetInputStreamAt(0));
        var loaded = await reader.LoadAsync(length);
        if (loaded != length)
            throw new EndOfStreamException("Desktop transport request body ended unexpectedly.");
        var bytes = new byte[length];
        reader.ReadBytes(bytes);
        return bytes;
    }

    private static async Task<IRandomAccessStream> RandomAccessStreamAsync(byte[] bytes)
    {
        var stream = new InMemoryRandomAccessStream();
        if (bytes.Length > 0)
        {
            using var writer = new DataWriter(stream);
            writer.WriteBytes(bytes);
            _ = await writer.StoreAsync();
            writer.DetachStream();
        }
        stream.Seek(0);
        return stream;
    }

    private static async Task<IRandomAccessStream> ResponseStreamAsync(HttpContent content)
    {
        var length = content.Headers.ContentLength;
        var buffer = length is >= 0 and <= int.MaxValue
            ? new MemoryStream((int)length.Value)
            : new MemoryStream();
        try
        {
            await content.CopyToAsync(buffer);
            buffer.Position = 0;
            return buffer.AsRandomAccessStream();
        }
        catch
        {
            buffer.Dispose();
            throw;
        }
    }

    private static async Task<CoreWebView2WebResourceResponse> EmptyResponseAsync(
        CoreWebView2Environment environment,
        HttpStatusCode status)
    {
        var content = await RandomAccessStreamAsync(Array.Empty<byte>());
        return environment.CreateWebResourceResponse(
            content,
            (int)status,
            status.ToString(),
            "Cache-Control: no-store\r\n");
    }

    private static async Task<CoreWebView2WebResourceResponse> JsonResponseAsync(
        CoreWebView2Environment environment,
        HttpStatusCode status,
        object body)
    {
        var bytes = JsonSerializer.SerializeToUtf8Bytes(body);
        var content = await RandomAccessStreamAsync(bytes);
        return environment.CreateWebResourceResponse(
            content,
            (int)status,
            status.ToString(),
            "Content-Type: application/json; charset=utf-8\r\nCache-Control: no-store\r\n");
    }

    private static string SanitizeHeader(string value) =>
        value.Replace("\r", "", StringComparison.Ordinal).Replace("\n", "", StringComparison.Ordinal);

    public void Dispose() => _client.Dispose();
}
