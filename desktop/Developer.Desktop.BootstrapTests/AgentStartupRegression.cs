using System.Diagnostics;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;

namespace Developer.Desktop;

// The real startup coordinator and process owner are linked into this executable. Only the
// authenticated control client and legacy cleanup boundary are replaced; fixtures never touch
// the installed instance, its credentials, or its processes.
public sealed class AgentControlClient
{
    public AgentControlClient(DesktopConfiguration _) { }
    internal static int InternalTimeouts;
    internal static int StatusCalls;

    public Task<JsonElement> SendAsync(string action, CancellationToken cancellationToken = default)
    {
        cancellationToken.ThrowIfCancellationRequested();
        Interlocked.Increment(ref StatusCalls);
        if (Interlocked.Decrement(ref InternalTimeouts) >= 0)
            throw new OperationCanceledException("Fixture pipe connection deadline.");
        return Task.FromResult(JsonSerializer.SerializeToElement(new { status = new { service_mode = false } }));
    }
}

internal static class DesktopLifecycle
{
    internal static int CleanupCalls;
    public static void ShutdownOwnedAgent(DesktopConfiguration configuration) => CleanupCalls++;
}

internal static class AgentStartupRegression
{
    // Match the existing production bootstrap readiness window; do not invent a second budget.
    private static readonly TimeSpan StartupWindow = TimeSpan.FromSeconds(15);

    internal static async Task RunAsync()
    {
        await RunFixtureAsync(fail: false);
        await RunFixtureAsync(fail: true);
        Console.WriteLine("AGENT_STARTUP_SINGLE_CHILD_LISTENER_PIPE_TIMEOUT_CANCELLATION_REOPEN_FAILURE=PASS");
    }

    private static async Task RunFixtureAsync(bool fail)
    {
        var root = Path.Combine(Path.GetTempPath(), "developer-agent-test-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(root);
        var slug = Path.GetFileName(root);
        using var started = new EventWaitHandle(false, EventResetMode.ManualReset, StartedName(slug));
        using var release = new EventWaitHandle(false, EventResetMode.ManualReset, ReleaseName(slug));
        var reservation = new TcpListener(IPAddress.Loopback, 0);
        reservation.Start();
        var port = ((IPEndPoint)reservation.LocalEndpoint).Port;
        reservation.Stop();
        var configuration = new DesktopConfiguration(root, slug, $"127.0.0.1:{port}", "test",
            Environment.ProcessPath!, "", root, root, "");
        File.WriteAllText(Path.Combine(root, "fixture.json"), JsonSerializer.Serialize(configuration));
        if (fail)
            File.WriteAllText(Path.Combine(root, "fail"), "fixture-startup-failed");
        DesktopDiagnostics.Initialize(configuration);
        Process? child = null;
        try
        {
            var cleanups = DesktopLifecycle.CleanupCalls;
            AgentProcessHost.EnsureStarted(configuration);
            Require(started.WaitOne(StartupWindow), "Fixture child never started.");
            child = Process.GetProcessById(int.Parse(File.ReadAllText(Path.Combine(root, "pid"))));
            AgentProcessHost.EnsureStarted(configuration);
            Require(DesktopLifecycle.CleanupCalls == cleanups + 1, "Repeated startup replaced the initializing Agent.");
            Require(!AgentProcessHost.GenerationHostIsReady(configuration), "Unbound listener was reported ready.");
            release.Set();

            if (fail)
            {
                await child.WaitForExitAsync();
                try
                {
                    await new AgentBootstrapper(configuration, new AgentControlClient(configuration)).EnsureReadyAsync();
                    throw new Exception("Failed child was accepted as ready.");
                }
                catch (InvalidOperationException error) when (
                    error.Message.Contains("23", StringComparison.Ordinal)
                    && error.Message.Contains(configuration.RunnerExecutable, StringComparison.Ordinal)
                    && error.Message.Contains("PID", StringComparison.Ordinal)) { }
                await AgentProcessHost.ShutdownOwned(configuration);
                return;
            }

            AgentControlClient.InternalTimeouts = 1;
            AgentControlClient.StatusCalls = 0;
            var bootstrap = new AgentBootstrapper(configuration, new AgentControlClient(configuration));
            await bootstrap.EnsureReadyAsync();
            Require(AgentControlClient.StatusCalls >= 2, "Internal pipe timeout did not recover.");
            Require(AgentProcessHost.GenerationHostIsReady(configuration), "Agent accepted without a live host listener.");
            using (var cancelled = new CancellationTokenSource())
            {
                cancelled.Cancel();
                try
                {
                    await bootstrap.EnsureReadyAsync(cancelled.Token);
                    throw new Exception("Caller cancellation was swallowed.");
                }
                catch (OperationCanceledException) { }
            }

            await AgentProcessHost.ShutdownOwned(configuration);
            await child.WaitForExitAsync();
            child.Dispose();
            child = null;
            started.Reset();
            AgentProcessHost.EnsureStarted(configuration);
            Require(started.WaitOne(StartupWindow), "Agent did not reopen after normal shutdown.");
            child = Process.GetProcessById(int.Parse(File.ReadAllText(Path.Combine(root, "pid"))));
            await bootstrap.EnsureReadyAsync();
            await AgentProcessHost.ShutdownOwned(configuration);
            await child.WaitForExitAsync();
        }
        finally
        {
            release.Set();
            if (child is { HasExited: false })
                child.Kill(); // This handle belongs solely to this isolated fixture executable.
            child?.Dispose();
            Directory.Delete(root, recursive: true);
        }
    }

    internal static async Task<int> RunChildAsync(string[] args)
    {
        var configRoot = args[Array.IndexOf(args, "--config-dir") + 1];
        var configuration = JsonSerializer.Deserialize<DesktopConfiguration>(
            File.ReadAllText(Path.Combine(configRoot, "fixture.json")))!;
        if (args[0] == "windows-generation")
        {
            // Failure fixtures have already exited and need no listener shutdown.
            if (!File.Exists(Path.Combine(configRoot, "fail")))
            {
                using var client = new HttpClient(new HttpClientHandler { UseProxy = false });
                using var response = await client.GetAsync(new Uri(configuration.LocalRunnerOrigin, "shutdown"));
                response.EnsureSuccessStatusCode();
            }
            return 0;
        }

        File.WriteAllText(Path.Combine(configRoot, "pid"), Environment.ProcessId.ToString());
        using var started = EventWaitHandle.OpenExisting(StartedName(configuration.Slug));
        using var release = EventWaitHandle.OpenExisting(ReleaseName(configuration.Slug));
        started.Set();
        Require(release.WaitOne(StartupWindow), "Fixture startup was never released.");
        if (File.Exists(Path.Combine(configRoot, "fail")))
        {
            Console.Error.WriteLine("fixture-startup-failed");
            return 23;
        }

        var listener = new TcpListener(IPAddress.Loopback, int.Parse(configuration.Listen.Split(':')[1]));
        listener.Start();
        try
        {
            while (true)
            {
                using var connection = await listener.AcceptTcpClientAsync();
                await using var stream = connection.GetStream();
                using var reader = new StreamReader(stream, Encoding.ASCII, leaveOpen: true);
                var line = await reader.ReadLineAsync();
                var shutdown = line?.StartsWith("GET /shutdown ", StringComparison.Ordinal) == true;
                while (!string.IsNullOrEmpty(await reader.ReadLineAsync())) { }
                var bytes = Encoding.ASCII.GetBytes(
                    "HTTP/1.1 200 OK\r\nx-developer-generation-host: 1\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}");
                await stream.WriteAsync(bytes);
                if (shutdown)
                    break;
            }
        }
        finally { listener.Stop(); }
        return 0;
    }

    private static string StartedName(string slug) => $"Local\\Developer.AgentTest.Started.{slug}";
    private static string ReleaseName(string slug) => $"Local\\Developer.AgentTest.Release.{slug}";
    private static void Require(bool condition, string message)
    {
        if (!condition)
            throw new InvalidOperationException(message);
    }
}
