using System.Diagnostics;
using System.Text;
using System.Text.Json;

namespace Developer.Desktop;

/// <summary>
/// Runs the packaged repository-setup Cloudflare provider implementation as a structured helper.
/// Secrets travel only over redirected stdin and the Agent pipe; they never enter process arguments
/// or WebView responses.
/// </summary>
public sealed class CloudflareOnboardingClient
{
    private readonly DesktopConfiguration _configuration;
    private readonly AgentControlClient _agent;

    public CloudflareOnboardingClient(DesktopConfiguration configuration, AgentControlClient agent)
    {
        _configuration = configuration;
        _agent = agent;
    }

    public async Task<JsonElement> ExecuteAsync(JsonElement request, CancellationToken cancellationToken = default)
    {
        if (request.ValueKind != JsonValueKind.Object
            || !request.TryGetProperty("action", out var actionValue)
            || actionValue.GetString() is not { } action
            || action is not ("status" or "accounts" or "discover" or "preview" or "provision"))
        {
            throw new InvalidOperationException("Cloudflare onboarding request is invalid.");
        }

        var helperRequest = request;
        if (action == "provision" && request.TryGetProperty("profile", out _))
        {
            helperRequest = JsonSerializer.SerializeToElement(new
            {
                action,
                credentials = request.GetProperty("credentials").Clone(),
                zone_id = request.GetProperty("zone_id").Clone(),
                candidate = request.TryGetProperty("candidate", out var candidate)
                    ? candidate.Clone()
                    : JsonSerializer.SerializeToElement(new { })
            });
        }

        var helperResult = await RunHelperAsync(helperRequest, cancellationToken);
        if (action != "provision")
            return helperResult;

        var credentials = request.GetProperty("credentials");
        var apiToken = credentials.GetProperty("api_token").GetString();
        var tunnelToken = helperResult.GetProperty("tunnel_token").GetString();
        if (string.IsNullOrWhiteSpace(apiToken) || string.IsNullOrWhiteSpace(tunnelToken))
            throw new InvalidOperationException("Cloudflare provisioning did not return the required credentials.");

        var install = helperResult.GetProperty("install").Clone();
        JsonElement? profile = request.TryGetProperty("profile", out var profileValue)
            ? profileValue.Clone()
            : null;
        var remote = JsonSerializer.SerializeToElement(new
        {
            install,
            api_token = apiToken,
            tunnel_token = tunnelToken,
            profile
        });

        // The Agent is the only local-state authority. It DPAPI-protects credentials, atomically
        // switches install metadata, reconnects cloudflared, verifies the stable public path and
        // rolls back locally on failure. Legacy provider resources must not be touched before this succeeds.
        await _agent.SendAsync("remote_access_apply", remote: remote, cancellationToken: cancellationToken);

        // Retire only the known ownership-checked d8 predecessor after stable local activation has
        // succeeded. The helper derives the exact legacy identity from the selected zone, verifies
        // the now-active local identity is stable Developer, and treats an already-retired legacy as success.
        var retirementRequest = JsonSerializer.SerializeToElement(new
        {
            action = "retire_legacy",
            credentials = credentials.Clone(),
            zone_id = request.GetProperty("zone_id").Clone()
        });
        await RunHelperAsync(retirementRequest, cancellationToken);

        // Never return either credential to WebView. The UI only receives the non-secret provider
        // identity it selected and the verified plan that was applied.
        return JsonSerializer.SerializeToElement(new
        {
            kind = "provisioned",
            account = helperResult.GetProperty("account").Clone(),
            zone = helperResult.GetProperty("zone").Clone(),
            plan = helperResult.GetProperty("plan").Clone(),
            previous_resources_preserved = false,
            requires_agent_reload = false,
            applied = true
        });
    }

    private async Task<JsonElement> RunHelperAsync(JsonElement request, CancellationToken cancellationToken)
    {
        var helper = _configuration.SetupHelperExecutable;
        if (!File.Exists(helper))
            throw new InvalidOperationException("Developer Cloudflare onboarding helper is not installed.");

        var start = new ProcessStartInfo
        {
            FileName = helper,
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardInput = true,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            StandardInputEncoding = Encoding.UTF8,
            StandardOutputEncoding = Encoding.UTF8,
            StandardErrorEncoding = Encoding.UTF8
        };
        start.ArgumentList.Add("desktop-onboarding");
        start.ArgumentList.Add("--config-dir");
        start.ArgumentList.Add(_configuration.ConfigDirectory);
        new DeveloperNetworkProxy(_configuration).ApplyTo(start);

        using var process = new Process { StartInfo = start };
        if (!process.Start())
            throw new InvalidOperationException("Developer Cloudflare onboarding helper could not start.");

        using var cancellation = cancellationToken.Register(() =>
        {
            try
            {
                if (!process.HasExited)
                    process.Kill(entireProcessTree: true);
            }
            catch
            {
                // Cancellation remains authoritative; process teardown is best effort.
            }
        });

        await process.StandardInput.WriteAsync(request.GetRawText());
        await process.StandardInput.FlushAsync();
        process.StandardInput.Close();

        var stdoutTask = process.StandardOutput.ReadToEndAsync(cancellationToken);
        var stderrTask = process.StandardError.ReadToEndAsync(cancellationToken);
        await process.WaitForExitAsync(cancellationToken);
        var stdout = await stdoutTask;
        var stderr = await stderrTask;

        if (process.ExitCode != 0)
        {
            var message = stderr.Trim();
            if (message.Length > 1200)
                message = message[..1200];
            throw new InvalidOperationException(
                string.IsNullOrWhiteSpace(message)
                    ? "Cloudflare onboarding could not complete."
                    : message);
        }

        if (stdout.Length > 1024 * 1024)
            throw new InvalidOperationException("Cloudflare onboarding returned an unexpectedly large response.");

        using var document = JsonDocument.Parse(stdout);
        return document.RootElement.Clone();
    }
}
