namespace Developer.Desktop;

internal static class DesktopDiagnostics
{
    private static string? _directory;

    public static void Initialize(DesktopConfiguration configuration)
    {
        _directory = Path.Combine(configuration.ConfigDirectory, "desktop");
        Directory.CreateDirectory(_directory);
        Mark("configuration-loaded");
    }

    public static void Mark(string phase)
    {
        Append("startup.log", phase);
    }

    public static void Transport(string message)
    {
        Append("transport.log", message);
    }

    public static void Recoverable(string phase, Exception error)
    {
        Append(
            "recoverable.log",
            $"{phase}\t{error.GetType().FullName}\t{Sanitize(error.Message)}");
    }

    private static void Append(string fileName, string message)
    {
        var directory = _directory;
        if (string.IsNullOrWhiteSpace(directory))
            return;

        try
        {
            Directory.CreateDirectory(directory);
            File.AppendAllText(
                Path.Combine(directory, fileName),
                $"{DateTimeOffset.UtcNow:O}\t{Sanitize(message)}{Environment.NewLine}");
        }
        catch
        {
            // Diagnostics must never become a startup dependency.
        }
    }

    private static string Sanitize(string value) =>
        value.Replace("\r", " ", StringComparison.Ordinal)
            .Replace("\n", " ", StringComparison.Ordinal);

    public static void Fatal(string phase, Exception error)
    {
        var directory = _directory;
        if (string.IsNullOrWhiteSpace(directory))
            return;

        try
        {
            Directory.CreateDirectory(directory);
            var text =
                $"timestamp={DateTimeOffset.UtcNow:O}{Environment.NewLine}" +
                $"phase={phase}{Environment.NewLine}" +
                $"type={error.GetType().FullName}{Environment.NewLine}" +
                $"message={error.Message}{Environment.NewLine}" +
                $"exception={error}{Environment.NewLine}";
            File.WriteAllText(Path.Combine(directory, "last-fatal.log"), text);
        }
        catch
        {
            // Preserve the original failure even if local diagnostics cannot be written.
        }
    }
}
