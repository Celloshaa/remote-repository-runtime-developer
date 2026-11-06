using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.Windows.AppLifecycle;

namespace Developer.Desktop;

public static class Program
{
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

        instance.Activated += (_, _) =>
        {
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
