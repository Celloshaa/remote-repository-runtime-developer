using Microsoft.Web.WebView2.Core;
using System.Diagnostics;
using System.Runtime.InteropServices;

namespace Developer.Desktop;

public static class WebView2RuntimeBootstrapper
{
    public static async Task EnsureAvailableAsync()
    {
        if (Available())
            return;

        var bootstrapper = Path.Combine(AppContext.BaseDirectory, "MicrosoftEdgeWebview2Setup.exe");
        if (!File.Exists(bootstrapper))
            throw new InvalidOperationException(
                "Microsoft Edge WebView2 Runtime is required. Reinstall Developer or install the WebView2 Evergreen Runtime.");

        var start = new ProcessStartInfo
        {
            FileName = bootstrapper,
            UseShellExecute = false,
            CreateNoWindow = true
        };
        start.ArgumentList.Add("/silent");
        start.ArgumentList.Add("/install");

        using var process = Process.Start(start)
            ?? throw new InvalidOperationException("WebView2 Runtime installer could not start.");
        await process.WaitForExitAsync();
        if (process.ExitCode != 0 || !Available())
        {
            throw new InvalidOperationException(
                $"WebView2 Runtime installation did not complete successfully (exit {process.ExitCode}).");
        }
    }

    private static bool Available()
    {
        try
        {
            return !string.IsNullOrWhiteSpace(
                CoreWebView2Environment.GetAvailableBrowserVersionString());
        }
        catch (COMException)
        {
            // The WinRT projection reports a missing Evergreen runtime as a COM failure rather
            // than exposing the WebView2 .NET-specific WebView2RuntimeNotFoundException type.
            return false;
        }
    }
}
