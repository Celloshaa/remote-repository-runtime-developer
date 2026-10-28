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
        Exception? last = null;
        while (DateTime.UtcNow < deadline)
        {
            cancellationToken.ThrowIfCancellationRequested();
            try
            {
                _ = await _agent.SendAsync("status", cancellationToken: cancellationToken);
                return;
            }
            catch (Exception error) when (error is IOException or TimeoutException or InvalidOperationException)
            {
                last = error;
                await Task.Delay(150, cancellationToken);
            }
        }

        throw new InvalidOperationException(
            "Developer Agent did not become ready after the native startup helper completed.",
            last);
    }

    private async Task<bool> IsReadyAsync(CancellationToken cancellationToken)
    {
        try
        {
            _ = await _agent.SendAsync("status", cancellationToken: cancellationToken);
            return true;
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
