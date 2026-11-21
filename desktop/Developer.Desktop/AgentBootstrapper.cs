using System.Diagnostics;

namespace Developer.Desktop;

public sealed class AgentBootstrapper
{
    private readonly DesktopConfiguration _configuration;
    private readonly AgentControlClient _agent;

    public AgentBootstrapper(DesktopConfiguration configuration, AgentControlClient agent)
    {
        _configuration = configuration;
        _agent = agent;
    }

    public async Task EnsureReadyAsync(CancellationToken cancellationToken = default)
    {
        if (await IsReadyAsync(cancellationToken))
            return;

        AgentProcessHost.EnsureStarted(_configuration);

        // Desktop owns the visible product lifecycle and starts the Agent directly. Give the
        // newly spawned process a bounded readiness window; ordinary launches complete quickly.
        var deadline = DateTime.UtcNow + TimeSpan.FromSeconds(15);
        while (DateTime.UtcNow < deadline)
        {
            cancellationToken.ThrowIfCancellationRequested();
            AgentProcessHost.ThrowIfStartupFailed();
            if (await IsReadyAsync(cancellationToken))
                return;
            await Task.Delay(150, cancellationToken);
        }

        AgentProcessHost.ThrowIfStartupFailed();
        throw new InvalidOperationException(
            $"Developer Agent did not become ready at {_configuration.LocalRunnerOrigin}. " +
            "See desktop/recoverable.log for startup failure details.");
    }

    private async Task<bool> IsReadyAsync(CancellationToken cancellationToken)
    {
        cancellationToken.ThrowIfCancellationRequested();
        if (!AgentProcessHost.GenerationHostIsReady(_configuration))
            return false;

        try
        {
            _ = await _agent.SendAsync("status", cancellationToken: cancellationToken);
            return true;
        }
        catch (OperationCanceledException) when (!cancellationToken.IsCancellationRequested)
        {
            // NamedPipeClientStream reports its own connection deadline as cancellation.
            // Only cancellation requested by our caller should end the startup workflow.
            return false;
        }
        catch (Exception error) when (
            error is IOException
            or TimeoutException
            or InvalidOperationException)
        {
            return false;
        }
    }
}
