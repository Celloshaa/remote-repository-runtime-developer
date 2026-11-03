using System.Security.Cryptography;
using System.Text.Json;

namespace Developer.Desktop;

public sealed class StartupResourceResolver
{
    private readonly Dictionary<string, StartupResource> _resources;

    private StartupResourceResolver(string release, Dictionary<string, StartupResource> resources)
    {
        Release = release;
        _resources = resources;
    }

    public string Release { get; }

    public static StartupResourceResolver Load(string configDirectory)
    {
        var path = Path.Combine(configDirectory, "startup.json");
        if (!File.Exists(path))
            throw new InvalidOperationException($"Developer startup authority is missing: {path}");

        using var document = JsonDocument.Parse(File.ReadAllText(path));
        var root = document.RootElement;
        if (root.GetProperty("schema").GetInt32() != 1)
            throw new InvalidOperationException("Developer startup authority schema is unsupported.");

        var release = root.GetProperty("release").GetString();
        if (string.IsNullOrWhiteSpace(release))
            throw new InvalidOperationException("Developer startup authority release is missing.");

        var resources = new Dictionary<string, StartupResource>(StringComparer.Ordinal);
        foreach (var property in root.GetProperty("resources").EnumerateObject())
        {
            var value = property.Value;
            resources[property.Name] = new StartupResource(
                value.GetProperty("management").GetString() ?? "",
                value.GetProperty("kind").GetString() ?? "",
                value.GetProperty("path").GetString() ?? "",
                value.TryGetProperty("version", out var version) ? version.GetString() : null,
                value.TryGetProperty("sha256", out var sha256) ? sha256.GetString() : null);
        }

        return new StartupResourceResolver(release, resources);
    }

    public string RequireFile(string logicalId)
    {
        var resource = Require(logicalId, "file");
        if (!File.Exists(resource.Path))
            throw new FileNotFoundException($"Developer resource {logicalId} is unavailable.", resource.Path);
        if (!string.Equals(resource.Version, Release, StringComparison.Ordinal))
            throw new InvalidOperationException($"Developer resource {logicalId} is not compatible with release {Release}.");
        if (resource.Sha256 is null || resource.Sha256.Length != 64)
            throw new InvalidOperationException($"Developer resource {logicalId} is missing SHA-256 integrity metadata.");

        using var stream = File.OpenRead(resource.Path);
        var actual = Convert.ToHexString(SHA256.HashData(stream)).ToLowerInvariant();
        if (!string.Equals(actual, resource.Sha256, StringComparison.OrdinalIgnoreCase))
            throw new InvalidOperationException($"Developer resource {logicalId} failed SHA-256 integrity validation.");
        return resource.Path;
    }

    public string RequireDirectory(string logicalId)
    {
        var resource = Require(logicalId, "directory");
        if (!Directory.Exists(resource.Path))
            throw new DirectoryNotFoundException($"Developer resource {logicalId} is unavailable at {resource.Path}.");
        if (!string.Equals(resource.Version, Release, StringComparison.Ordinal))
            throw new InvalidOperationException($"Developer resource {logicalId} is not compatible with release {Release}.");
        return resource.Path;
    }

    public string RequireStateDirectory(string logicalId)
    {
        var resource = Require(logicalId, "state-directory");
        Directory.CreateDirectory(resource.Path);
        return resource.Path;
    }

    private StartupResource Require(string logicalId, string expectedKind)
    {
        if (!_resources.TryGetValue(logicalId, out var resource))
            throw new InvalidOperationException($"Developer startup authority does not define {logicalId}.");
        if (!string.Equals(resource.Management, "developer", StringComparison.Ordinal))
            throw new InvalidOperationException($"Developer startup resource {logicalId} has an invalid management authority.");
        if (!string.Equals(resource.Kind, expectedKind, StringComparison.Ordinal))
            throw new InvalidOperationException($"Developer startup resource {logicalId} has an invalid resource kind.");
        if (string.IsNullOrWhiteSpace(resource.Path) || !Path.IsPathFullyQualified(resource.Path))
            throw new InvalidOperationException($"Developer startup resource {logicalId} does not have an absolute path.");
        return resource with { Path = Path.GetFullPath(resource.Path) };
    }

    private sealed record StartupResource(
        string Management,
        string Kind,
        string Path,
        string? Version,
        string? Sha256);
}
