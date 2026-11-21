using System.Diagnostics;
using System.Net.Http;

namespace Developer.Desktop;

/// <summary>
/// Starts or attaches to the stable local generation host. The host owns the canonical listener,
/// Agent lifecycle and side-by-side Runner cores, so Desktop release replacement does not kill
/// in-flight repository/task continuations. Windows Service mode uses the same host but remains
/// SCM-owned.
/// </summary>
public static class AgentProcessHost
{
    private const string GenerationHostHeader = "x-developer-generation-host";
    private static readonly object Gate = new();
    private static readonly HttpClient ProbeClient = new(new HttpClientHandler { UseProxy = false })
    {
        Timeout = TimeSpan.FromMilliseconds(750)
    };
    private static Process? _hostProcess;
    private static string? _startupError;
    private static bool _releaseHandoff;

    public static void EnsureStarted(DesktopConfiguration configuration)
    {
        if (!File.Exists(configuration.RunnerExecutable))
            throw new InvalidOperationException("Developer Agent is not installed.");

        lock (Gate)
        {
            if (GenerationHostIsReady(configuration))
            {
                return;
            }

            // Program and the WebView bootstrap both request startup. An owned child may still
            // be reconciling components before it binds the listener; do not replace that child.
            ThrowIfStartupFailed();
            if (_hostProcess is not null)
                return;

            // One-time migration from a legacy direct Runner is allowed only when no generation
            // host owns the canonical listener. Exact executable ownership remains resolver-bound.
            DesktopLifecycle.ShutdownOwnedAgent(configuration);
            _hostProcess?.Dispose();
            _startupError = null;
            _hostProcess = Start(
                configuration.RunnerExecutable,
                "generation-host",
                "--config-dir",
                configuration.ConfigDirectory);
        }
    }

    public static async Task RestartOwnedAsync(DesktopConfiguration configuration)
    {
        try
        {
            await RunGenerationCommandAsync(configuration, "restart");
            return;
        }
        catch (InvalidOperationException) when (!GenerationHostIsReady(configuration))
        {
            // Compatibility for the first release that migrates a legacy direct Runner.
            await new AgentControlClient(configuration).SendAsync("restart_agent");
            EnsureStarted(configuration);
        }
    }

    public static void DetachForReleaseHandoff()
    {
        lock (Gate)
        {
            _releaseHandoff = true;
            _hostProcess?.Dispose();
            _hostProcess = null;
        }
    }

    public static async Task ShutdownOwned(DesktopConfiguration configuration)
    {
        lock (Gate)
        {
            if (_releaseHandoff)
                return;
        }
        try
        {
            if (await AgentIsServiceOwned(configuration))
                return;

            await RunGenerationCommandAsync(configuration, "shutdown");
        }
        catch
        {
            // If the host management surface is already unavailable, retain the previous exact
            // resolver-authorized process cleanup as a bounded local fallback.
            DesktopLifecycle.ShutdownOwnedAgent(configuration);
        }
        finally
        {
            lock (Gate)
            {
                _hostProcess?.Dispose();
                _hostProcess = null;
            }
        }
    }

    internal static bool GenerationHostIsReady(DesktopConfiguration configuration)
    {
        try
        {
            using var request = new HttpRequestMessage(HttpMethod.Get, new Uri(configuration.LocalRunnerOrigin, "version"));
            using var response = ProbeClient.Send(request);
            return response.IsSuccessStatusCode
                && response.Headers.TryGetValues(GenerationHostHeader, out var values)
                && values.Any(value => string.Equals(value, "1", StringComparison.Ordinal));
        }
        catch
        {
            return false;
        }
    }

    internal static void ThrowIfStartupFailed()
    {
        lock (Gate)
        {
            if (_hostProcess is not { HasExited: true } process)
                return;

            // The child has exited; finish draining its redirected diagnostics before reporting.
            process.WaitForExit();
            throw new InvalidOperationException(
                $"Developer Agent exited with code {process.ExitCode} before becoming ready. " +
                (Volatile.Read(ref _startupError) ?? "See desktop/transport.log for startup diagnostics."));
        }
    }

    private static async Task<bool> AgentIsServiceOwned(DesktopConfiguration configuration)
    {
        try
        {
            // Use the control client's existing two-second connection budget for the whole
            // shutdown probe, including a connected Agent that no longer answers.
            using var statusTimeout = new CancellationTokenSource(TimeSpan.FromSeconds(2));
            var response = await new AgentControlClient(configuration).SendAsync(
                "status", cancellationToken: statusTimeout.Token);
            return response.TryGetProperty("status", out var status)
                && status.TryGetProperty("service_mode", out var serviceMode)
                && serviceMode.ValueKind == System.Text.Json.JsonValueKind.True;
        }
        catch
        {
            return false;
        }
    }

    private static async Task RunGenerationCommandAsync(
        DesktopConfiguration configuration,
        string action)
    {
        using var process = Start(
            configuration.RunnerExecutable,
            "windows-generation",
            "--config-dir",
            configuration.ConfigDirectory,
            action);
        await process.WaitForExitAsync();
        if (process.ExitCode != 0)
            throw new InvalidOperationException(
                $"Developer generation operation '{action}' failed with exit code {process.ExitCode}.");
    }

    private static Process Start(string executable, params string[] arguments)
    {
        var start = new ProcessStartInfo
        {
            FileName = executable,
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            WindowStyle = ProcessWindowStyle.Hidden
        };
        foreach (var argument in arguments)
            start.ArgumentList.Add(argument);

        // Runner identity uses the same canonical username as onboarding and activation.
        start.Environment["USERNAME"] = Environment.UserName.ToLowerInvariant();

        var process = new Process { StartInfo = start };
        var isHost = arguments.FirstOrDefault() == "generation-host";
        process.OutputDataReceived += (_, args) =>
        {
            if (args.Data is not null)
                DesktopDiagnostics.Transport($"agent-output: {args.Data}");
        };
        process.ErrorDataReceived += (_, args) =>
        {
            if (args.Data is null)
                return;
            if (isHost)
                Volatile.Write(ref _startupError, args.Data);
            DesktopDiagnostics.Transport($"agent-error: {args.Data}");
        };
        try
        {
            if (!process.Start())
                throw new InvalidOperationException($"Could not start {Path.GetFileName(executable)}.");
            process.BeginOutputReadLine();
            process.BeginErrorReadLine();
            return process;
        }
        catch
        {
            process.Dispose();
            throw;
        }
    }
}
