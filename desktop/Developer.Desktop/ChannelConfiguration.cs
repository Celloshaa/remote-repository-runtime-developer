using System.Text.Json;
using System.Text.RegularExpressions;

namespace Developer.Desktop;

public sealed record ChannelConfiguration(
    string StateRoot,
    string Slug,
    int PreferredPort,
    string DisplayName)
{
    private static readonly Regex SlugPattern =
        new("^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$", RegexOptions.CultureInvariant);

    public static ChannelConfiguration Load()
    {
        var fallback = new ChannelConfiguration("Developer", "developer", 57720, "Developer");
        var path = Path.Combine(AppContext.BaseDirectory, "channel.json");
        if (!File.Exists(path))
            return fallback;

        // Channel files normally ship BOM-free, but tolerate a standards-valid text BOM so
        // bootstrap never depends on which Windows text writer produced the JSON file.
        using var document = JsonDocument.Parse(File.ReadAllText(path));
        var root = document.RootElement;
        var stateRoot = root.TryGetProperty("state_root", out var state)
            ? state.GetString() ?? ""
            : "";
        var slug = root.TryGetProperty("slug", out var slugValue)
            ? slugValue.GetString() ?? ""
            : "";
        var displayName = root.TryGetProperty("display_name", out var display)
            ? display.GetString() ?? ""
            : "";
        var preferredPort = root.TryGetProperty("preferred_port", out var port)
            ? port.GetInt32()
            : 0;

        if (string.IsNullOrWhiteSpace(stateRoot)
            || stateRoot is "." or ".."
            || stateRoot.IndexOfAny(Path.GetInvalidFileNameChars()) >= 0
            || stateRoot.Contains(Path.DirectorySeparatorChar)
            || stateRoot.Contains(Path.AltDirectorySeparatorChar))
        {
            throw new InvalidOperationException("Developer release channel state root is invalid.");
        }
        if (!SlugPattern.IsMatch(slug))
            throw new InvalidOperationException("Developer release channel slug is invalid.");
        if (preferredPort is <= 0 or > 65535)
            throw new InvalidOperationException("Developer release channel listener port is invalid.");
        if (string.IsNullOrWhiteSpace(displayName) || displayName.Length > 80)
            throw new InvalidOperationException("Developer release channel display name is invalid.");

        return new ChannelConfiguration(stateRoot, slug, preferredPort, displayName);
    }

    public string DefaultConfigDirectory => Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        StateRoot,
        "instance");
}
