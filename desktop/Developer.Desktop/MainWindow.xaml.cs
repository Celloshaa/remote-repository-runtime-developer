using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.Web.WebView2.Core;
using Microsoft.Windows.AppNotifications;
using Windows.Storage.Pickers;
using Windows.System;

namespace Developer.Desktop;

public sealed partial class MainWindow : Window
{
    private readonly DesktopConfiguration _configuration;
    private readonly AgentControlClient _agent;
    private readonly LocalOwnerTransport _transport;
    private readonly DesktopBridge _bridge;
    private readonly AppWindow _appWindow;
    private bool _exitRequested;
    private bool _closeDecisionOpen;
    private bool _quitAfterJobs;
    private bool _webViewInitialized;

    public MainWindow(DesktopConfiguration configuration)
    {
        DesktopDiagnostics.Mark("main-window-constructor-begin");
        _configuration = configuration;
        _agent = new AgentControlClient(configuration);
        _transport = new LocalOwnerTransport(configuration);
        _bridge = new DesktopBridge(this, configuration);
        DesktopDiagnostics.Mark("main-window-services-created");

        InitializeComponent();
        DesktopDiagnostics.Mark("main-window-xaml-initialized");

        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);
        DesktopDiagnostics.Mark("main-window-titlebar-set");
        // The native Mica controller transitions on activation/deactivation. On this release
        // stack that transition can raise a system-level Unknown Hard Error before WinUI can
        // surface a managed exception. Use the theme background explicitly; WebView content
        // keeps the same visual surface without a compositor backdrop dependency.
        SystemBackdrop = null;
        DesktopDiagnostics.Mark("main-window-backdrop-disabled-for-stability");

        var hwnd = WinRT.Interop.WindowNative.GetWindowHandle(this);
        var windowId = Microsoft.UI.Win32Interop.GetWindowIdFromWindow(hwnd);
        _appWindow = AppWindow.GetFromWindowId(windowId);
        DesktopDiagnostics.Mark("main-window-appwindow-resolved");
        _appWindow.Title = "Developer";
        _appWindow.TitleBar.PreferredHeightOption = TitleBarHeightOption.Tall;
        _appWindow.Changed += AppWindow_Changed;
        _appWindow.Closing += AppWindow_Closing;
        ApplyTitleBarInsets();
        DesktopDiagnostics.Mark("main-window-appwindow-configured");

        Closed += MainWindow_Closed;
        RootGrid.Loaded += RootGrid_Loaded;
        DesktopDiagnostics.Mark("main-window-constructor-end");
    }

    private async void RootGrid_Loaded(object sender, RoutedEventArgs e)
    {
        await InitializeWebViewAsync();
    }

    private async Task InitializeWebViewAsync()
    {
        try
        {
            Directory.CreateDirectory(_configuration.WebViewProfileDirectory);
            if (!Directory.Exists(_configuration.StaticContentDirectory))
                throw new DirectoryNotFoundException(
                    $"Packaged Developer UI was not found at {_configuration.StaticContentDirectory}.");

            if (!_webViewInitialized)
            {
                await WebView2RuntimeBootstrapper.EnsureAvailableAsync();
                var environment = await CoreWebView2Environment.CreateWithOptionsAsync(
                    null,
                    _configuration.WebViewProfileDirectory,
                    null);

                await OwnerWebView.EnsureCoreWebView2Async(environment);
                var webView = OwnerWebView.CoreWebView2;
                DesktopDiagnostics.Mark("webview-core-ready");

                webView.Settings.AreDefaultContextMenusEnabled = false;
                webView.Settings.AreDevToolsEnabled = false;
                webView.Settings.IsStatusBarEnabled = false;
                webView.Settings.AreBrowserAcceleratorKeysEnabled = true;
                webView.Settings.IsZoomControlEnabled = true;

                _transport.Configure(webView);
                DesktopDiagnostics.Mark("owner-transport-configured");
                _bridge.Configure(webView);
                DesktopDiagnostics.Mark("desktop-bridge-configured");

                webView.NavigationStarting += WebView_NavigationStarting;
                webView.NewWindowRequested += WebView_NewWindowRequested;
                webView.ProcessFailed += WebView_ProcessFailed;

                _webViewInitialized = true;
                DesktopDiagnostics.Mark("webview-hooks-ready");
            }

            try
            {
                await new AgentBootstrapper(_configuration, _agent).EnsureReadyAsync();
                DesktopDiagnostics.Mark("agent-ready-after-webview");
            }
            catch (Exception error)
            {
                // The local shell and /r/_runners are Desktop-owned. An unavailable Agent must
                // surface as resumable setup recovery inside the WebView, not block the shell.
                DesktopDiagnostics.Recoverable("agent-readiness", error);
                DesktopDiagnostics.Mark("agent-readiness-deferred");
            }

            ShellError.Visibility = Visibility.Collapsed;
            var runner = Uri.EscapeDataString(_configuration.Slug);
            OwnerWebView.Source = new Uri(
                $"{LocalOwnerTransport.ShellOrigin}/index.html#workspace?runner={runner}&view=home");
            DesktopDiagnostics.Mark("shell-navigation-started");
        }
        catch (Exception error)
        {
            ShowShellError(error);
        }
    }

    private void WebView_NavigationStarting(CoreWebView2 sender, CoreWebView2NavigationStartingEventArgs args)
    {
        if (!Uri.TryCreate(args.Uri, UriKind.Absolute, out var uri))
        {
            args.Cancel = true;
            return;
        }

        if (IsShellUri(uri))
            return;

        args.Cancel = true;
        if (uri.Scheme is ("https" or "http"))
            _ = Launcher.LaunchUriAsync(uri);
    }

    private void WebView_NewWindowRequested(CoreWebView2 sender, CoreWebView2NewWindowRequestedEventArgs args)
    {
        args.Handled = true;
        if (Uri.TryCreate(args.Uri, UriKind.Absolute, out var uri) && uri.Scheme is ("https" or "http"))
            _ = Launcher.LaunchUriAsync(uri);
    }

    private void WebView_ProcessFailed(CoreWebView2 sender, CoreWebView2ProcessFailedEventArgs args)
    {
        ShowShellError(new InvalidOperationException(
            "The local Developer interface stopped unexpectedly. No Agent or job was stopped."));
    }

    private static bool IsShellUri(Uri uri) =>
        uri.Scheme == "https"
        && uri.Host == "developer.invalid"
        && uri.IsDefaultPort;

    private void ShowShellError(Exception error)
    {
        ShellErrorText.Text = error.Message;
        ShellError.Visibility = Visibility.Visible;
    }

    private async void RetryShell_Click(object sender, RoutedEventArgs e)
    {
        ShellError.Visibility = Visibility.Collapsed;
        await InitializeWebViewAsync();
    }

    private void AppWindow_Changed(AppWindow sender, AppWindowChangedEventArgs args)
    {
        // Minimize changes the presenter/size while the non-client title bar is not in a
        // layoutable state. Reading TitleBar insets in that transition can terminate the
        // WinUI window. Insets are unchanged while minimized and are refreshed on restore.
        if (sender.Presenter is OverlappedPresenter { State: OverlappedPresenterState.Minimized })
            return;

        if (args.DidSizeChange || args.DidPresenterChange)
            ApplyTitleBarInsets();
    }

    private void ApplyTitleBarInsets()
    {
        LeftPaddingColumn.Width = new GridLength(_appWindow.TitleBar.LeftInset);
        RightPaddingColumn.Width = new GridLength(_appWindow.TitleBar.RightInset);
    }

    private async void AppWindow_Closing(AppWindow sender, AppWindowClosingEventArgs args)
    {
        if (_exitRequested)
            return;

        // Closing is a real product quit. Keep the window alive only while the user is making an
        // explicit decision about durable work; there is no implicit hide-to-tray path.
        args.Cancel = true;
        if (_closeDecisionOpen)
            return;

        var runningJobs = await GetRunningJobsAsync();
        if (runningJobs == 0)
        {
            QuitNow();
            return;
        }

        _closeDecisionOpen = true;
        try
        {
            var dialog = new ContentDialog
            {
                XamlRoot = RootGrid.XamlRoot,
                Title = "Managed jobs are still running",
                Content = $"{runningJobs} managed {(runningJobs == 1 ? "job is" : "jobs are")} still running. Developer must stay open while model access remains available.",
                PrimaryButtonText = "Keep running",
                SecondaryButtonText = "Quit after jobs",
                CloseButtonText = "Cancel",
                DefaultButton = ContentDialogButton.Close,
            };
            var result = await dialog.ShowAsync();
            if (result == ContentDialogResult.Secondary)
            {
                _quitAfterJobs = true;
                _ = WaitForJobsThenQuitAsync();
            }
        }
        finally
        {
            _closeDecisionOpen = false;
        }
    }

    private async Task<int> GetRunningJobsAsync()
    {
        try
        {
            var response = await _agent.SendAsync("status");
            if (response.TryGetProperty("status", out var status)
                && status.TryGetProperty("running_jobs", out var jobs)
                && jobs.TryGetInt32(out var count))
                return Math.Max(0, count);
        }
        catch (Exception error)
        {
            DesktopDiagnostics.Fatal("close-status", error);
        }
        return 0;
    }

    private async Task WaitForJobsThenQuitAsync()
    {
        while (_quitAfterJobs && !_exitRequested)
        {
            await Task.Delay(TimeSpan.FromSeconds(1));
            if (await GetRunningJobsAsync() == 0)
            {
                _quitAfterJobs = false;
                QuitNow();
                return;
            }
        }
    }

    private void QuitNow()
    {
        if (_exitRequested)
            return;
        _exitRequested = true;
        DesktopLifecycle.ShutdownOwnedAgent();
        try
        {
            AppNotificationManager.Default.Unregister();
        }
        catch
        {
            // Notification registration may already be gone during shutdown.
        }
        Close();
    }

    private void MainWindow_Closed(object sender, WindowEventArgs args)
    {
        _transport.Dispose();
    }

    public void ShowAndActivate()
    {
        _appWindow.Show();
        Activate();
    }

    public object ApplyTheme(string theme)
    {
        RootGrid.RequestedTheme = theme switch
        {
            "system" => ElementTheme.Default,
            "light" => ElementTheme.Light,
            "dark" => ElementTheme.Dark,
            _ => throw new InvalidOperationException("Unsupported Developer theme.")
        };
        return new { theme };
    }

    public async Task<object?> PickRepositoryFolderAsync()
    {
        var picker = new FolderPicker();
        picker.FileTypeFilter.Add("*");

        var hwnd = WinRT.Interop.WindowNative.GetWindowHandle(this);
        WinRT.Interop.InitializeWithWindow.Initialize(picker, hwnd);

        var folder = await picker.PickSingleFolderAsync();
        if (folder is null)
            return null;

        var path = folder.Path;
        var context = ClassifyRepositoryPath(path);
        return new
        {
            path,
            @namespace = context.Namespace,
            distribution = context.Distribution,
            display = context.Distribution is null
                ? "Windows"
                : $"WSL 2 · {context.Distribution}"
        };
    }

    public async Task<object?> PickRepositoryRootAsync()
    {
        var picker = new FolderPicker();
        picker.FileTypeFilter.Add("*");

        var hwnd = WinRT.Interop.WindowNative.GetWindowHandle(this);
        WinRT.Interop.InitializeWithWindow.Initialize(picker, hwnd);

        var folder = await picker.PickSingleFolderAsync();
        if (folder is null)
            return null;

        var path = folder.Path;
        var context = ClassifyRepositoryPath(path);
        if (!string.Equals(context.Namespace, "windows", StringComparison.Ordinal))
            throw new InvalidOperationException("Repository storage root must be a local Windows folder, not a WSL path.");
        if (path.StartsWith(@"\\", StringComparison.Ordinal)
            || path.Length < 3
            || !char.IsAsciiLetter(path[0])
            || path[1] != ':'
            || (path[2] != '\\' && path[2] != '/'))
            throw new InvalidOperationException("Repository storage root must be an absolute local Windows drive path.");

        return new
        {
            path,
            @namespace = "windows",
            distribution = (string?)null,
            display = "Windows"
        };
    }

    internal static RepositoryPathContext ClassifyRepositoryPath(string path)
    {
        foreach (var prefix in new[] { @"\\wsl.localhost\", @"\\wsl$\" })
        {
            if (!path.StartsWith(prefix, StringComparison.OrdinalIgnoreCase))
                continue;

            var remainder = path[prefix.Length..];
            var separator = remainder.IndexOf('\\');
            var distribution = separator > 0 ? remainder[..separator] : remainder;
            if (!string.IsNullOrWhiteSpace(distribution))
                return new RepositoryPathContext("wsl", distribution);
        }

        return new RepositoryPathContext("windows", null);
    }

    public sealed record RepositoryPathContext(string Namespace, string? Distribution);
}
