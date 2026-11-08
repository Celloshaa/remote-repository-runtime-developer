using System.Text.Json;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.Web.WebView2.Core;
using Windows.Storage.Pickers;
using Windows.System;

namespace Developer.Desktop;

public sealed partial class MainWindow : Window
{
    private readonly DesktopConfiguration _configuration;
    private readonly AgentControlClient _agent;
    private readonly LocalOwnerTransport _transport;
    private readonly DesktopBridge _bridge;
    private readonly CancellationTokenSource _titleStatusCancellation = new();
    private bool _webViewInitialized;
    private bool _titleStatusStarted;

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

        // Use the standard Windows title bar and compositor path for maximum stability.
        // The previous custom AppWindow/titlebar path could trigger a native Unknown Hard Error
        // during activation/deactivation before WinUI could surface a managed exception.
        SystemBackdrop = null;
        Title = WindowTitle(online: false);
        DesktopDiagnostics.Mark("main-window-standard-chrome");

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
                await WebView2RuntimeBootstrapper.EnsureAvailableAsync(
                    _configuration.WebViewBootstrapperExecutable);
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
                StartTitleStatusLoop();
                _ = ReconcileRemoteReleaseAsync();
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

    private async Task ReconcileRemoteReleaseAsync()
    {
        try
        {
            var response = await _agent.SendAsync("reconcile_remote_release");
            var message = response.TryGetProperty("message", out var text)
                ? text.GetString() ?? "Online release reconciliation completed."
                : "Online release reconciliation completed.";
            DesktopDiagnostics.Mark($"remote-release-reconcile:{message}");
        }
        catch (Exception error)
        {
            // Local Desktop remains functional even if Cloudflare is temporarily unavailable.
            // The next launch retries against the Worker-owned online release digest.
            DesktopDiagnostics.Recoverable("remote-release-reconcile", error);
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


    private string WindowTitle(bool online) =>
        $"Developer {_configuration.Release} · {(online ? "● Online" : "○ Offline")}";

    private static bool StableOnline(JsonElement health)
    {
        if (!health.TryGetProperty("remote_configured", out var configured)
            || configured.ValueKind != JsonValueKind.True
            || !health.TryGetProperty("state", out var state)
            || !string.Equals(state.GetString(), "online", StringComparison.Ordinal)
            || !health.TryGetProperty("layers", out var layers)
            || layers.ValueKind != JsonValueKind.Object)
        {
            return false;
        }

        foreach (var layer in new[] { "agent", "runner", "edge", "tunnel", "auth", "mcp", "network", "runtime" })
        {
            if (!layers.TryGetProperty(layer, out var value)
                || !value.TryGetProperty("state", out var layerState)
                || !string.Equals(layerState.GetString(), "ready", StringComparison.Ordinal))
            {
                return false;
            }
        }
        return true;
    }

    private void StartTitleStatusLoop()
    {
        if (_titleStatusStarted)
            return;
        _titleStatusStarted = true;
        _ = MonitorTitleStatusAsync(_titleStatusCancellation.Token);
    }

    private async Task MonitorTitleStatusAsync(CancellationToken cancellationToken)
    {
        while (!cancellationToken.IsCancellationRequested)
        {
            var online = false;
            try
            {
                var response = await _agent.SendAsync("connection_health");
                online = response.TryGetProperty("connection_health", out var health)
                    && StableOnline(health);
            }
            catch (Exception error)
            {
                DesktopDiagnostics.Recoverable("title-connection-health", error);
            }

            DispatcherQueue.TryEnqueue(() => Title = WindowTitle(online));
            try
            {
                await Task.Delay(TimeSpan.FromSeconds(8), cancellationToken);
            }
            catch (OperationCanceledException)
            {
                break;
            }
        }
    }
    private void MainWindow_Closed(object sender, WindowEventArgs args)
    {
        _titleStatusCancellation.Cancel();
        _titleStatusCancellation.Dispose();
        AgentProcessHost.ShutdownOwned(_configuration);
        _bridge.Dispose();
        _transport.Dispose();
    }

    public void ShowAndActivate()
    {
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

    public async Task<object?> PickArtifactRootAsync()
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
            throw new InvalidOperationException("Artifact storage root must be a local Windows folder, not a WSL path.");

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
