using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.Windows.AppLifecycle;

namespace Developer.Desktop;

public static class Program
{
    private const string RestartRunnerArgument = "--restart-runner";
    private const string ReleaseHandoffArgument = "--release-handoff";

    private static bool RestartRunnerRequested(AppActivationArguments activation)
    {
        if (activation.Kind != ExtendedActivationKind.Launch
            || activation.Data is not Windows.ApplicationModel.Activation.ILaunchActivatedEventArgs launch)
            return false;
        return launch.Arguments
            .Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries)
            .Any(argument => string.Equals(argument, RestartRunnerArgument, StringComparison.Ordinal));
    }

    private static bool ReleaseHandoffRequested(AppActivationArguments activation)
    {
        if (activation.Kind != ExtendedActivationKind.Launch
            || activation.Data is not Windows.ApplicationModel.Activation.ILaunchActivatedEventArgs launch)
            return false;
        return launch.Arguments
            .Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries)
            .Any(argument => string.Equals(argument, ReleaseHandoffArgument, StringComparison.Ordinal));
    }
    [STAThread]
    public static void Main(string[] args)
    {
        WinRT.ComWrappersSupport.InitializeComWrappers();

        var configuration = DesktopConfiguration.Load(args);
        DesktopDiagnostics.Initialize(configuration);
        App.Configuration = configuration;

        var activation = AppInstance.GetCurrent().GetActivatedEventArgs();
        DesktopDiagnostics.Mark("activation-read");
        var instance = AppInstance.FindOrRegisterForKey($"Developer.Desktop.{configuration.Slug}");

        if (!instance.IsCurrent)
        {
            DesktopDiagnostics.Mark("secondary-instance-redirect");
            Task.Run(async () => await instance.RedirectActivationToAsync(activation)).GetAwaiter().GetResult();
            return;
        }

        try
        {
            AgentProcessHost.EnsureStarted(configuration);
            DesktopDiagnostics.Mark("agent-process-start-requested");
        }
        catch (Exception error)
        {
            DesktopDiagnostics.Recoverable("agent-process-start", error);
            DesktopDiagnostics.Mark("agent-process-start-deferred");
        }

        instance.Activated += (_, activationArgs) =>
        {
            if (ReleaseHandoffRequested(activationArgs))
            {
                AgentProcessHost.DetachForReleaseHandoff();
                DesktopDiagnostics.Mark("agent-release-handoff-detached");
                return;
            }
            if (RestartRunnerRequested(activationArgs))
            {
                App.MainWindow?.DispatcherQueue.TryEnqueue(async () =>
                {
                    try
                    {
                        DesktopDiagnostics.Mark("agent-restart-activation");
                        await AgentProcessHost.RestartOwnedAsync(configuration);
                        DesktopDiagnostics.Mark("agent-restart-complete");
                    }
                    catch (Exception error)
                    {
                        DesktopDiagnostics.Recoverable("agent-restart-activation", error);
                    }
                });
                return;
            }
            App.MainWindow?.DispatcherQueue.TryEnqueue(App.ActivateExisting);
        };

        DesktopDiagnostics.Mark("application-start");
        Application.Start(_ =>
        {
            try
            {
                var dispatcherQueue = DispatcherQueue.GetForCurrentThread();
                SynchronizationContext.SetSynchronizationContext(new DispatcherQueueSynchronizationContext(dispatcherQueue));
                DesktopDiagnostics.Mark("application-construction");
                new App();
            }
            catch (Exception error)
            {
                DesktopDiagnostics.Fatal("application-start-callback", error);
                throw;
            }
        });
    }
}
