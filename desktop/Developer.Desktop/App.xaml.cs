using Microsoft.UI.Xaml;
using Microsoft.Windows.AppLifecycle;
using Microsoft.Windows.AppNotifications;

namespace Developer.Desktop;

public partial class App : Application
{
    internal static DesktopConfiguration Configuration { get; set; } = null!;
    internal static MainWindow? MainWindow { get; private set; }

    public App()
    {
        InitializeComponent();
        UnhandledException += (_, args) =>
        {
            DesktopDiagnostics.Fatal("application-unhandled-exception", args.Exception);
            System.Diagnostics.Debug.WriteLine(args.Exception);
        };
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        DesktopDiagnostics.Mark("on-launched");
        RegisterNotifications();
        DesktopDiagnostics.Mark("notifications-registered");
        try
        {
            MainWindow = new MainWindow(Configuration);
            DesktopDiagnostics.Mark("main-window-constructed");
            MainWindow.Activate();
            DesktopDiagnostics.Mark("main-window-activated");
        }
        catch (Exception error)
        {
            DesktopDiagnostics.Fatal("main-window-startup", error);
            throw;
        }
    }

    internal static void ActivateExisting()
    {
        MainWindow?.ShowAndActivate();
    }

    internal static void RegisterNotifications()
    {
        var manager = AppNotificationManager.Default;
        manager.NotificationInvoked += (_, _) => MainWindow?.DispatcherQueue.TryEnqueue(ActivateExisting);
        manager.Register();
    }
}
