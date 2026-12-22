using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Hosting;
using DispatcherQueueTimer = Microsoft.UI.Dispatching.DispatcherQueueTimer;
using Microsoft.UI.Windowing;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Nickvision.Desktop.Application;
using Nickvision.Desktop.Globalization;
using Nickvision.Desktop.Network;
using Nickvision.Desktop.Notifications;
using Nickvision.Desktop.WinUI.Helpers;
using Nickvision.Parabolic.Shared.Controllers;
using Nickvision.Parabolic.Shared.Events;
using Nickvision.Parabolic.Shared.Helpers;
using Nickvision.Parabolic.Shared.Models;
using Nickvision.Parabolic.Shared.Services;
using Nickvision.Parabolic.WinUI.Controls;
using Nickvision.Parabolic.WinUI.Helpers;
using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using System.Threading;
using Windows.ApplicationModel.DataTransfer;
using Windows.System;
using Windows.Graphics;
using WinRT;

namespace Nickvision.Parabolic.WinUI.Views;

public sealed partial class MainWindow : Window
{
    private enum Pages
    {
        Home = 0,
        Downloads,
        Custom
    }

    private readonly IServiceProvider _serviceProvider;
    private readonly MainWindowController _controller;
    private readonly AppInfo _appInfo;
    private readonly ITranslationService _translationService;
    private readonly Dictionary<int, DownloadRow> _downloadRows;
    private readonly List<int> _downloadOrder = new();
    private readonly ObservableCollection<DownloadRow> _visibleDownloadRows = new();
    private readonly DispatcherQueueTimer _notificationTimer;
    private readonly List<RectInt32> _titleBarInputRegions = new(8);
    private bool _titleBarUpdateQueued;
    private bool _isClosed;
    private bool _isClosingConfirmOpen;
    private readonly TaskCompletionSource<bool> _startupReady = new(TaskCreationOptions.RunContinuationsAsynchronously);
    private readonly SemaphoreSlim _addDialogGate = new(1, 1);
    private readonly CancellationTokenSource _windowClosed = new();
    private NavigationViewItem? _lastDownloadsNavItem;
    private RoutedEventHandler? _notificationClickHandler;

    public MainWindow(IServiceProvider serviceProvider, MainWindowController controller, AppInfo appInfo, IEventsService eventsService, ITranslationService translationService)
    {
        InitializeComponent();
        // Localize the inner layout; the window root stays LTR for native hit testing.
        LocalizationHelper.Apply(MainGrid, translationService);
        _serviceProvider = serviceProvider;
        _controller = controller;
        _appInfo = appInfo;
        _translationService = translationService;
        _downloadRows = new Dictionary<int, DownloadRow>();
        ListDownloads.ItemsSource = _visibleDownloadRows;
        _notificationTimer = DispatcherQueue.CreateTimer();
        _notificationTimer.Interval = TimeSpan.FromSeconds(5);
        _notificationTimer.IsRepeating = false;
        _notificationTimer.Tick += (_, _) => InfoBar.IsOpen = false;
        InfoBar.Closed += (_, _) =>
        {
            _notificationTimer.Stop();
            if (_notificationClickHandler is not null)
            {
                BtnInfoBar.Click -= _notificationClickHandler;
                _notificationClickHandler = null;
            }
            BtnInfoBar.Visibility = Visibility.Collapsed;
        };
        Closed += (_, _) =>
        {
            _isClosed = true;
            _windowClosed.Cancel();
            _notificationTimer.Stop();
        };
        _notificationClickHandler = null;
        // Config
        ApplyTheme();
        this.Geometry = _controller.WindowGeometry;
        // TitleBar
        AppWindow.SetIcon(_appInfo.Version!.IsPreview ? "./Assets/org.nickvision.tubeconverter-devel.ico" : "./Assets/org.nickvision.tubeconverter.ico");
        ExtendsContentIntoTitleBar = true;
        SetTitleBar(TitleBar);
        TitleBar.LayoutUpdated += (_, _) => QueueTitleBarInputRegionUpdate();
        AppWindow.TitleBar.PreferredHeightOption = TitleBarHeightOption.Tall;
        if (MainGrid.FlowDirection == FlowDirection.RightToLeft)
        {
            // XAML direction does not move the native Windows caption buttons.
            AppWindow.TitleBar.PreferredHeightOption = TitleBarHeightOption.Collapsed;
            RtlCaptionButtons.Visibility = Visibility.Visible;
            SetCaptionLabel(BtnWindowClose, _translationService._("Close"));
            SetCaptionLabel(BtnWindowMinimize, _translationService._("Minimize"));
            UpdateMaximizeButton();
            AppWindow.Changed += (_, _) => UpdateMaximizeButton();
        }
        BtnPreview.Visibility = _appInfo.Version.IsPreview ? Visibility.Visible : Visibility.Collapsed;
        // Events
        AppWindow.Closing += Window_Closing;
        eventsService.AppNotificationSent += (sender, e) => DispatcherQueue.TryEnqueue(() => App_AppNotificationSent(sender, e));
        eventsService.ConfigurationSaved += App_ConfigurationSaved;
        eventsService.DownloadAdded += (sender, e) => DispatcherQueue.TryEnqueue(() => Controller_DownloadAdded(sender, e));
        eventsService.DownloadProgressChanged += (sender, e) => DispatcherQueue.TryEnqueue(() => Controller_DownloadProgressChanged(sender, e));
        eventsService.DownloadCompleted += (sender, e) => DispatcherQueue.TryEnqueue(() => Controller_DownloadCompleted(sender, e));
        eventsService.DownloadStopped += (sender, e) => DispatcherQueue.TryEnqueue(() => Controller_DownloadStopped(sender, e));
        eventsService.DownloadStartedFromQueue += (sender, e) => DispatcherQueue.TryEnqueue(() => Controller_DownloadStartedFromQueue(sender, e));
        eventsService.DownloadRetired += (sender, e) => DispatcherQueue.TryEnqueue(() => Controller_DownloadRetired(sender, e));
        eventsService.DownloadRequested += (s, args) => DispatcherQueue.TryEnqueue(() => ReceiveExternalUrl(args.Url));
        // Translations
        AppWindow.Title = _appInfo.ShortName;
        LblTitle.Text = _appInfo.ShortName;
        MenuFile.Title = _translationService._("File");
        MenuAddDownload.Text = _translationService._("Add Download");
        MenuExit.Text = _translationService._("Exit");
        MenuEdit.Title = _translationService._("Edit");
        MenuKeyring.Text = _translationService._("Keyring");
        MenuSettings.Text = _translationService._("Settings");
        MenuView.Title = _translationService._("View");
        MenuHistory.Text = _translationService._("History");
        MenuDownloads.Title = _translationService._("Downloads");
        MenuStopAllRemaining.Text = _translationService._("Stop All Remaining");
        MenuRetryAllFailed.Text = _translationService._("Retry All Failed");
        MenuClearAllQueued.Text = _translationService._("Clear All Queued");
        MenuClearAllCompleted.Text = _translationService._("Clear All Completed");
        MenuHelp.Title = _translationService._("Help");
        MenuCheckForUpdates.Text = _translationService._("Check for Updates");
        MenuGitHubRepo.Text = _translationService._("GitHub Repo");
        MenuReportABug.Text = _translationService._("Report a Bug");
        MenuDiscussions.Text = _translationService._("Discussions");
        MenuAbout.Text = _translationService._("About {0}", _appInfo.ShortName!);
        ToolTipService.SetToolTip(BtnPreview, _translationService._("You are running a preview version of {0}", _appInfo.ShortName!));
        LblPreview.Text = _translationService._("Thank you for testing the upcoming features and changes! ❤️");
        LblHomeTitle.Text = _translationService._("Download Media");
        LblHomeDescription.Text = _translationService._("Add a video, audio, or playlist URL to start downloading");
        LblAddDownload.Text = _translationService._("Add Download");
        LblKeyring.Text = _translationService._("Keyring");
        LblSettings.Text = _translationService._("Settings");
        BtnStopAllRemaining.Label = _translationService._("Stop All Remaining");
        ToolTipService.SetToolTip(BtnStopAllRemaining, BtnStopAllRemaining.Label);
        BtnRetryAllFailed.Label = _translationService._("Retry All Failed");
        ToolTipService.SetToolTip(BtnRetryAllFailed, BtnRetryAllFailed.Label);
        BtnClearAllQueued.Label = _translationService._("Clear All Queued");
        BtnClearAllCompleted.Label = _translationService._("Clear All Completed");
        LblDownloadsAddDownload.Text = _translationService._("Add");
        NavDownloadsAll.Content = _translationService._("All");
        NavDownloadsRunning.Content = _translationService._("Running");
        NavDownloadsQueued.Content = _translationService._("Queued");
        NavDownloadsCompleted.Content = _translationService._("Completed");
        NavDownloadsFailed.Content = _translationService._("Failed");
        StatusNoneDownloads.Title = _translationService._("No Downloads");
        StatusNoneDownloads.Description = _translationService._("There are no downloads of this type");
        LblNoneAddDownload.Text = _translationService._("Add Download");
        TxtSimplifiedUrl.PlaceholderText = _translationService._("Enter media url here");
        ToolTipService.SetToolTip(BtnSimplifiedPaste, _translationService._("Paste"));
        AutomationProperties.SetName(BtnSimplifiedPaste, _translationService._("Paste"));
        LblSimplifiedPaste.Text = _translationService._("Paste");
        LblSimplifiedDownload.Text = _translationService._("Download");
        LblSimplifiedSaveFolderPrefix.Text = $"{_translationService._("Save Folder")}:";
        LblSimplifiedSaveFolderPath.Text = _controller.SaveFolder;
        DlgCredential.Title = _translationService._("Credential Required");
        TxtCredentialUsername.PlaceholderText = _translationService._("Enter username here");
        TxtCredentialPassword.PlaceholderText = _translationService._("Enter password here");
        DlgCredential.PrimaryButtonText = _translationService._("Submit");
        DlgCredential.CloseButtonText = _translationService._("Cancel");
        _lastDownloadsNavItem = NavDownloadsAll;
    }

    private async void Window_Loaded(object? sender, RoutedEventArgs e)
    {
        DialogQueueHelper.RegisterDispatcher(MainGrid.XamlRoot, DispatcherQueue);
        ViewStack.SelectedIndex = _controller.IsSimplifiedModeActive ? (int)Pages.Downloads : (int)Pages.Home;
        ViewStackDownloads.SelectedIndex = 0;
        ApplySimplifiedModeLayout();
        MenuCheckForUpdates.IsEnabled = false;
        var updatesTask = _controller.CheckForUpdatesAsync(false);
        if (_controller.ShowDisclaimerOnStartup)
        {
            var checkBox = new CheckBox()
            {
                Content = _translationService._("Don't show this message again")
            };
            var disclaimerDialog = new ContentDialog()
            {
                Title = _translationService._("Legal Copyright Disclaimer"),
                Content = new StackPanel()
                {
                    Orientation = Orientation.Vertical,
                    Spacing = 6,
                    Children =
                    {
                        new TextBlock()
                        {
                            Text = _translationService._("Videos on YouTube and other sites may be subject to DMCA protection. The authors of BearDL do not endorse, and are not responsible for, the use of this application in means that will violate these laws."),
                            TextWrapping = TextWrapping.WrapWholeWords
                        },
                        checkBox
                    }
                },
                CloseButtonText = _translationService._("I understand"),
                DefaultButton = ContentDialogButton.Close,
                RequestedTheme = MainGrid.ActualTheme,
                FlowDirection = MainGrid.FlowDirection,
                XamlRoot = MainGrid.XamlRoot
            };
            await DialogQueueHelper.ShowQueuedAsync(disclaimerDialog, MainGrid.XamlRoot, _windowClosed.Token);
            if (checkBox.IsChecked ?? false)
            {
                _controller.ShowDisclaimerOnStartup = false;
            }
        }
        if (_controller.RecoverableDownloadsCount > 0)
        {
            if (await DialogQueueHelper.ShowConfirmAsync(
                    MainGrid.XamlRoot,
                    _translationService._("Recover Downloads?"),
                    _translationService._("There are downloads available to recover from when BearDL crashed. Would you like to download them again?"),
                    _translationService._("Yes"),
                    _translationService._("No"),
                    MainGrid.FlowDirection,
                    MainGrid.ActualTheme,
                    ContentDialogButton.Primary,
                    _windowClosed.Token))
            {
                await _controller.RecoverAllDownloadsAsync();
            }
            else
            {
                await _controller.ClearRecoverableDownloadsAsync();
            }
        }
        _startupReady.TrySetResult(true);
        if (_controller.UrlFromArgs is not null)
        {
            await AddDownloadAsync(_controller.UrlFromArgs);
        }
        try
        {
            await updatesTask;
        }
        finally
        {
            MenuCheckForUpdates.IsEnabled = true;
        }
    }

    private async void Window_Closing(AppWindow sender, AppWindowClosingEventArgs e)
    {
        if (!_controller.CanShutdown)
        {
            if (e is not null)
            {
                e.Cancel = true;
            }
            if (_isClosingConfirmOpen)
            {
                return;
            }
            _isClosingConfirmOpen = true;
            try
            {
                if (await DialogQueueHelper.ShowConfirmAsync(
                        MainGrid.XamlRoot,
                        _appInfo.ShortName ?? "BearDL",
                        _translationService._("There are downloads still in progress. Would you like to stop them and exit?"),
                        _translationService._("Yes"),
                        _translationService._("No"),
                        MainGrid.FlowDirection,
                        MainGrid.ActualTheme,
                        ContentDialogButton.Close,
                        _windowClosed.Token))
                {
                    _controller.WindowGeometry = this.Geometry;
                    await _controller.StopAllDownloadsAsync();
                    Close();
                    _serviceProvider.GetRequiredService<IHostApplicationLifetime>().StopApplication();
                }
            }
            finally
            {
                _isClosingConfirmOpen = false;
            }
            return;
        }
        _controller.WindowGeometry = this.Geometry;
        _serviceProvider.GetRequiredService<IHostApplicationLifetime>().StopApplication();
    }

    private void App_AppNotificationSent(object? sender, AppNotificationSentEventArgs e)
    {
        _notificationTimer.Stop();
        if (_notificationClickHandler is not null)
        {
            BtnInfoBar.Click -= _notificationClickHandler;
            _notificationClickHandler = null;
        }
        InfoBar.Message = e.Notification.Message;
        InfoBar.Severity = e.Notification.Severity switch
        {
            NotificationSeverity.Success => InfoBarSeverity.Success,
            NotificationSeverity.Warning => InfoBarSeverity.Warning,
            NotificationSeverity.Error => InfoBarSeverity.Error,
            _ => InfoBarSeverity.Informational
        };
        if (e.Notification.Action == "update")
        {
            BtnInfoBar.Content = _translationService._("Update");
            _notificationClickHandler = WindowsUpdate;
            BtnInfoBar.Click += _notificationClickHandler;
        }
        else if (e.Notification.Action == "update-ytdlp")
        {
            BtnInfoBar.Content = _translationService._("Update");
            _notificationClickHandler = YtdlpUpdate;
            BtnInfoBar.Click += _notificationClickHandler;
        }
        else if (e.Notification.Action == "update-deno")
        {
            BtnInfoBar.Content = _translationService._("Update");
            _notificationClickHandler = DenoUpdate;
            BtnInfoBar.Click += _notificationClickHandler;
        }
        else if (e.Notification.Action == "error" && !string.IsNullOrEmpty(e.Notification.ActionParam))
        {
            BtnInfoBar.Content = _translationService._("Details");
            _notificationClickHandler = async (_, _) =>
            {
                InfoBar.IsOpen = false;
                var errorDialog = new ContentDialog()
                {
                    Title = _translationService._("Error"),
                    Content = new ScrollViewer()
                    {
                        FlowDirection = FlowDirection.LeftToRight,
                        Padding = new Thickness(0, 0, 16, 0),
                        HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
                        VerticalScrollBarVisibility = ScrollBarVisibility.Visible,
                        Content = new TextBlock()
                        {
                            Text = e.Notification.ActionParam,
                            TextWrapping = TextWrapping.Wrap
                        }
                    },
                    CloseButtonText = _translationService._("Close"),
                    DefaultButton = ContentDialogButton.Close,
                    RequestedTheme = MainGrid.ActualTheme,
                    FlowDirection = MainGrid.FlowDirection,
                    XamlRoot = MainGrid.XamlRoot
                };
                await DialogQueueHelper.ShowQueuedAsync(errorDialog, MainGrid.XamlRoot, _windowClosed.Token);
            };
            BtnInfoBar.Click += _notificationClickHandler;
        }
        BtnInfoBar.Visibility = _notificationClickHandler is not null ? Visibility.Visible : Visibility.Collapsed;
        InfoBar.IsOpen = true;
        _notificationTimer.Start();
    }

    private void App_ConfigurationSaved(object? sender, ConfigurationSavedEventArgs args)
    {
        if (args.ChangedPropertyName == "Theme")
        {
            DispatcherQueue.TryEnqueue(ApplyTheme);
        }
        else if (args.ChangedPropertyName is "FastDownload" or "SimplifiedMode" or "SaveFolder" or "PreviousSaveFolder")
        {
            DispatcherQueue.TryEnqueue(() =>
            {
                if (!_isClosed)
                {
                    LblSimplifiedSaveFolderPath.Text = _controller.SaveFolder;
                    ApplySimplifiedModeLayout();
                }
            });
        }
    }

    private void ApplySimplifiedModeLayout()
    {
        var simplified = _controller.IsSimplifiedModeActive;
        ClassicDownloadsToolbar.Visibility = simplified ? Visibility.Collapsed : Visibility.Visible;
        ClassicDownloadsSeparator.Visibility = simplified ? Visibility.Collapsed : Visibility.Visible;
        NavViewDownloads.IsPaneVisible = !simplified;
        if (simplified)
        {
            _lastDownloadsNavItem = NavDownloadsAll;
            if (!ReferenceEquals(NavViewDownloads.SelectedItem, NavDownloadsAll))
            {
                NavViewDownloads.SelectedItem = NavDownloadsAll;
            }
            if (ViewStack.SelectedIndex == (int)Pages.Home)
            {
                ViewStack.SelectedIndex = (int)Pages.Downloads;
            }
            SimplifiedUrlHost.Visibility = Visibility.Visible;
            LblSimplifiedSaveFolderPath.Text = _controller.SaveFolder;
            if (_downloadRows.Count == 0)
            {
                SimplifiedUrlStack.MaxWidth = 560;
                SimplifiedSaveFolderHint.Visibility = Visibility.Visible;
                SimplifiedBarRow.Height = new GridLength(1, GridUnitType.Star);
                DownloadsListRow.Height = new GridLength(0);
                ScrollDownloads.Visibility = Visibility.Collapsed;
            }
            else
            {
                SimplifiedUrlStack.MaxWidth = 640;
                SimplifiedSaveFolderHint.Visibility = Visibility.Collapsed;
                SimplifiedBarRow.Height = GridLength.Auto;
                DownloadsListRow.Height = new GridLength(1, GridUnitType.Star);
                ScrollDownloads.Visibility = Visibility.Visible;
            }
        }
        else
        {
            SimplifiedUrlHost.Visibility = Visibility.Collapsed;
            SimplifiedBarRow.Height = GridLength.Auto;
            DownloadsListRow.Height = new GridLength(1, GridUnitType.Star);
            ScrollDownloads.Visibility = Visibility.Visible;
            if (ViewStack.SelectedIndex == (int)Pages.Downloads && _downloadRows.Count == 0)
            {
                ViewStack.SelectedIndex = (int)Pages.Home;
            }
        }
    }

    private void TxtSimplifiedUrl_TextChanged(object sender, TextChangedEventArgs e)
    {
        BtnSimplifiedDownload.IsEnabled = !string.IsNullOrWhiteSpace(TxtSimplifiedUrl.Text);
    }

    private void TxtSimplifiedUrl_KeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key == VirtualKey.Enter)
        {
            e.Handled = true;
            SubmitSimplifiedDownload();
        }
    }

    private async void SimplifiedPaste_Click(object sender, RoutedEventArgs e)
    {
        if (Clipboard.GetContent().Contains(StandardDataFormats.Text))
        {
            var clipboardText = await Clipboard.GetContent().GetTextAsync();
            if (clipboardText.TryExtractHttpUri(out var uri))
            {
                TxtSimplifiedUrl.Text = uri.ToString();
            }
            else if (!string.IsNullOrWhiteSpace(clipboardText))
            {
                TxtSimplifiedUrl.Text = clipboardText.Trim();
            }
        }
    }

    private void SimplifiedDownload_Click(object sender, RoutedEventArgs e) => SubmitSimplifiedDownload();

    private void SubmitSimplifiedDownload()
    {
        var rawText = TxtSimplifiedUrl.Text.Trim();
        if (string.IsNullOrEmpty(rawText))
        {
            return;
        }
        Uri? uri;
        if (rawText.TryExtractHttpUri(out var extracted))
        {
            uri = extracted;
        }
        else if (!Uri.TryCreate(rawText, UriKind.Absolute, out uri))
        {
            _serviceProvider.GetRequiredService<INotificationService>().Send(new AppNotification(_translationService._("Invalid URL"), NotificationSeverity.Error));
            return;
        }
        TxtSimplifiedUrl.Text = string.Empty;
        var addController = _serviceProvider.GetRequiredService<AddDownloadDialogController>();
        addController.ConfirmDuplicateDownloadAsync = message => DialogQueueHelper.ConfirmDuplicateDownloadAsync(MainGrid.XamlRoot, message, _translationService, MainGrid.FlowDirection, MainGrid.ActualTheme);
        _ = addController.AddFastDownloadsAsync(uri, null, _controller.SaveFolder, true);
    }

    private void ApplyTheme()
    {
        AppWindow.TitleBar.PreferredTheme = _controller.Theme switch
        {
            Theme.Light => TitleBarTheme.Light,
            Theme.Dark => TitleBarTheme.Dark,
            _ => TitleBarTheme.UseDefaultAppMode
        };
        var requestedTheme = _controller.Theme switch
        {
            Theme.Light => ElementTheme.Light,
            Theme.Dark => ElementTheme.Dark,
            _ => ElementTheme.Default
        };
        // Window.SystemBackdrop (MicaBackdrop) and PopupRoot observe the root
        // Window.Content element rather than child grids.
        WindowRoot.RequestedTheme = requestedTheme;
        MainGrid.RequestedTheme = requestedTheme;
    }

    private void QueueTitleBarInputRegionUpdate()
    {
        if (_titleBarUpdateQueued || _isClosed)
        {
            return;
        }
        _titleBarUpdateQueued = true;
        if (!DispatcherQueue.TryEnqueue(() =>
        {
            _titleBarUpdateQueued = false;
            if (!_isClosed)
            {
                UpdateTitleBarInputRegions();
            }
        }))
        {
            _titleBarUpdateQueued = false;
        }
    }

    private void UpdateTitleBarInputRegions()
    {
        if (TitleBar.XamlRoot is null)
        {
            return;
        }
        // WinUI 2.0 marks the whole header as interactive, including empty
        // space beside the menus. Only actual menus and buttons need input.
        _titleBarInputRegions.Clear();
        var scale = TitleBar.XamlRoot.RasterizationScale;
        CollectTitleBarControls(TitleBar, scale);
        CollectTitleBarControls(RtlCaptionButtons, scale);
        var inputSource = InputNonClientPointerSource.GetForWindowId(AppWindow.Id);
        if (!inputSource.GetRegionRects(NonClientRegionKind.Passthrough).SequenceEqual(_titleBarInputRegions))
        {
            inputSource.SetRegionRects(NonClientRegionKind.Passthrough, _titleBarInputRegions.ToArray());
        }
    }

    private void CollectTitleBarControls(DependencyObject element, double scale)
    {
        if (element is UIElement uiElement &&
            (uiElement.Visibility != Visibility.Visible || !uiElement.IsHitTestVisible))
        {
            return;
        }
        if (element is FrameworkElement control && (control is Button || control is MenuBar))
        {
            if (control.ActualWidth > 0 && control.ActualHeight > 0)
            {
                var bounds = control.TransformToVisual((UIElement)Content).TransformBounds(
                    new Windows.Foundation.Rect(0, 0, control.ActualWidth, control.ActualHeight));
                var left = (int)Math.Floor(bounds.Left * scale);
                var top = (int)Math.Floor(bounds.Top * scale);
                _titleBarInputRegions.Add(new RectInt32
                {
                    X = left,
                    Y = top,
                    Width = (int)Math.Ceiling(bounds.Right * scale) - left,
                    Height = (int)Math.Ceiling(bounds.Bottom * scale) - top
                });
            }
            return;
        }
        for (var i = 0; i < VisualTreeHelper.GetChildrenCount(element); i++)
        {
            CollectTitleBarControls(VisualTreeHelper.GetChild(element, i), scale);
        }
    }

    private static void SetCaptionLabel(Button button, string label)
    {
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(button, label);
        ToolTipService.SetToolTip(button, label);
    }

    private OverlappedPresenter? GetOverlappedPresenter()
    {
        var presenter = AppWindow.Presenter;
        // The WinRT object can be projected as its base AppWindowPresenter type
        // in NativeAOT. Query its native interface instead of silently failing
        // a managed "is OverlappedPresenter" check.
        return presenter.Kind == AppWindowPresenterKind.Overlapped
            ? presenter.As<OverlappedPresenter>()
            : null;
    }

    private void UpdateMaximizeButton()
    {
        if (GetOverlappedPresenter() is { } presenter)
        {
            var maximized = presenter.State == OverlappedPresenterState.Maximized;
            IconWindowMaximize.Glyph = maximized ? "\uE923" : "\uE922";
            SetCaptionLabel(BtnWindowMaximize, maximized ? _translationService._("Restore") : _translationService._("Maximize"));
        }
    }

    private void WindowMinimize_Click(object sender, RoutedEventArgs e)
    {
        if (GetOverlappedPresenter() is { } presenter)
        {
            presenter.Minimize();
        }
    }

    private void WindowMaximize_Click(object sender, RoutedEventArgs e)
    {
        if (GetOverlappedPresenter() is { } presenter)
        {
            if (presenter.State == OverlappedPresenterState.Maximized)
            {
                presenter.Restore();
            }
            else
            {
                presenter.Maximize();
            }
        }
    }

    private void TitleBar_BackRequested(TitleBar sender, object args)
    {
        TitleBar.IsBackButtonVisible = false;
        FrameCustom.Content = null;
        ViewStack.SelectedIndex = _controller.IsSimplifiedModeActive || _downloadRows.Count > 0 ? (int)Pages.Downloads : (int)Pages.Home;
        ApplySimplifiedModeLayout();
    }

    private async void Controller_DownloadAdded(object? sender, DownloadAddedEventArgs e)
    {
        var row = _serviceProvider.GetRequiredService<DownloadRow>();
        row.PauseRequested += DownloadRow_PauseRequested;
        row.ResumeRequested += DownloadRow_ResumeRequested;
        row.StopRequested += DownloadRow_StopRequested;
        row.RetryRequested += DownloadRow_RetryRequested;
        await row.TriggerAddedStateAsync(e);
        if (_isClosed)
        {
            DetachDownloadRowEvents(row);
            return;
        }
        _downloadRows[e.Id] = row;
        _downloadOrder.Add(e.Id);
        UpdateDownloadsList();
        if (ViewStack.SelectedIndex != (int)Pages.Custom)
        {
            ViewStack.SelectedIndex = (int)Pages.Downloads;
            TitleBar.IsBackButtonVisible = false;
        }
    }

    private void Controller_DownloadCompleted(object? sender, DownloadCompletedEventArgs e)
    {
        if (_downloadRows.TryGetValue(e.Id, out var row))
        {
            row.TriggerCompletedState(e);
            UpdateDownloadsList();
        }
    }

    private void Controller_DownloadProgressChanged(object? sender, DownloadProgressChangedEventArgs e)
    {
        if (_downloadRows.TryGetValue(e.Id, out var row))
        {
            row.TriggerProgressState(e);
        }
    }

    private void Controller_DownloadStartedFromQueue(object? sender, DownloadEventArgs e)
    {
        if (_downloadRows.TryGetValue(e.Id, out var row))
        {
            row.TriggerStartedFromQueueState();
            UpdateDownloadsList();
        }
    }

    private void Controller_DownloadStopped(object? sender, DownloadEventArgs e)
    {
        if (_downloadRows.TryGetValue(e.Id, out var row))
        {
            row.TriggerStoppedState();
            UpdateDownloadsList();
        }
    }

    private void Controller_DownloadRetired(object? sender, DownloadEventArgs e)
    {
        if (RemoveDownloadRow(e.Id))
        {
            UpdateDownloadsList();
        }
    }

    private bool RemoveDownloadRow(int id)
    {
        if (!_downloadRows.Remove(id, out var row))
        {
            return false;
        }
        _downloadOrder.Remove(id);
        DetachDownloadRowEvents(row);
        return true;
    }

    private void DetachDownloadRowEvents(DownloadRow row)
    {
        row.PauseRequested -= DownloadRow_PauseRequested;
        row.ResumeRequested -= DownloadRow_ResumeRequested;
        row.StopRequested -= DownloadRow_StopRequested;
        row.RetryRequested -= DownloadRow_RetryRequested;
    }

    private void DownloadRow_PauseRequested(object? sender, int id)
    {
        if (_controller.PauseDownload(id) && _downloadRows.TryGetValue(id, out var row))
        {
            row.TriggerPausedState();
        }
    }

    private void DownloadRow_ResumeRequested(object? sender, int id)
    {
        if (_controller.ResumeDownload(id) && _downloadRows.TryGetValue(id, out var row))
        {
            row.TriggerResumedState();
        }
    }

    private async void DownloadRow_RetryRequested(object? sender, int id) => await _controller.RetryDownloadAsync(id);

    private async void DownloadRow_StopRequested(object? sender, int id) => await _controller.StopDownloadAsync(id);

    private void NavViewDownloads_SelectionChanged(NavigationView sender, NavigationViewSelectionChangedEventArgs args)
    {
        if (args.SelectedItemContainer is NavigationViewItem selectedItem)
        {
            var tag = selectedItem.Tag as string;
            if (tag is "0" or "1" or "2" or "3" or "4")
            {
                _lastDownloadsNavItem = selectedItem;
                if (ViewStack.SelectedIndex != (int)Pages.Custom)
                {
                    TitleBar.IsBackButtonVisible = false;
                }
            }
        }
        // NavigationView can raise SelectionChanged during its own measure pass (initial
        // IsSelected item). Changing ViewStack content synchronously there throws
        // "Child collection must not be modified during measure or arrange", so defer.
        DispatcherQueue.TryEnqueue(() =>
        {
            if (_isClosed)
            {
                return;
            }
            UpdateDownloadsList();
        });
    }

    private void UpdateProgress_Changed(object? sender, DownloadProgress e)
    {
        DispatcherQueue.TryEnqueue(() =>
        {
            if (e.Completed)
            {
                FlyoutUpdateProgress.Hide();
                BtnUpdateProgress.Visibility = Visibility.Collapsed;
                return;
            }
            var message = _translationService._("Downloading update: {0}%", Math.Round(e.Percentage * 100));
            BtnUpdateProgress.Visibility = Visibility.Visible;
            ToolTipService.SetToolTip(BtnUpdateProgress, message);
            RingUpdateProcess.Value = e.Percentage * 100;
            LblUpdateProgress.Text = message;
        });
    }

    private async void About(object? sender, RoutedEventArgs e)
    {
        await DialogQueueHelper.RunQueuedAsync(async () =>
        {
            var progressDialog = new ContentDialog()
            {
                Title = _translationService._("About {0}", _appInfo.ShortName!),
                Content = new ProgressRing()
                {
                    IsActive = true,
                },
                RequestedTheme = MainGrid.ActualTheme,
                FlowDirection = MainGrid.FlowDirection,
                XamlRoot = MainGrid.XamlRoot
            };
            var debugTask = _controller.GetDebugInformationAsync();
            var isProgressOpen = false;
            void OnProgressOpened(ContentDialog senderDialog, ContentDialogOpenedEventArgs args)
            {
                isProgressOpen = true;
                if (debugTask.IsCompleted)
                {
                    senderDialog.Hide();
                }
            }
            progressDialog.Opened += OnProgressOpened;
            _ = debugTask.ContinueWith(_ => DispatcherQueue.TryEnqueue(() =>
            {
                if (isProgressOpen)
                {
                    progressDialog.Hide();
                }
            }), TaskScheduler.Default);
            var progressShowTask = progressDialog.ShowAsync().AsTask();
            var debugInfo = await debugTask;
            if (isProgressOpen)
            {
                progressDialog.Hide();
            }
            await progressShowTask;
            progressDialog.Opened -= OnProgressOpened;
            var aboutDialog = _serviceProvider.GetRequiredService<AboutDialog>();
            aboutDialog.DebugInformation = debugInfo;
            aboutDialog.RequestedTheme = MainGrid.ActualTheme;
            aboutDialog.XamlRoot = MainGrid.XamlRoot;
            await DialogQueueHelper.WaitForOpenDialogsAsync(MainGrid.XamlRoot, _windowClosed.Token);
            await aboutDialog.ShowAsync();
        }, MainGrid.XamlRoot, _windowClosed.Token);
    }

    private async void AddDownload(object? sender, RoutedEventArgs e) => await AddDownloadAsync(null);

    private void Exit(object sender, RoutedEventArgs args) => Window_Closing(AppWindow, null!);

    private async void Keyring(object sender, RoutedEventArgs args)
    {
        var keyringDialog = _serviceProvider.GetRequiredService<KeyringDialog>();
        keyringDialog.RequestedTheme = MainGrid.ActualTheme;
        keyringDialog.XamlRoot = MainGrid.XamlRoot;
        await DialogQueueHelper.ShowQueuedAsync(() => keyringDialog.ShowAsync(), MainGrid.XamlRoot, _windowClosed.Token);
    }

    private void Settings(object sender, RoutedEventArgs args) => OpenSettingsView();

    private void OpenSettingsView()
    {
        TitleBar.IsBackButtonVisible = true;
        ViewStack.SelectedIndex = (int)Pages.Custom;
        var settings = _serviceProvider.GetRequiredService<SettingsPage>();
        settings.WindowId = AppWindow.Id;
        FrameCustom.Content = settings;
    }

    private async void History(object sender, RoutedEventArgs args)
    {
        var historyDialog = _serviceProvider.GetRequiredService<HistoryDialog>();
        historyDialog.RequestedTheme = MainGrid.ActualTheme;
        historyDialog.XamlRoot = MainGrid.XamlRoot;
        await DialogQueueHelper.ShowQueuedAsync(() => historyDialog.ShowAsync(), MainGrid.XamlRoot, _windowClosed.Token);
    }

    private async void CheckForUpdates(object? sender, RoutedEventArgs e)
    {
        MenuCheckForUpdates.IsEnabled = false;
        try
        {
            await _controller.CheckForUpdatesAsync(true);
        }
        finally
        {
            MenuCheckForUpdates.IsEnabled = true;
        }
    }

    private void ClearAllCompleted(object? sender, RoutedEventArgs e)
    {
        foreach (var id in _controller.ClearCompletedDownloads())
        {
            RemoveDownloadRow(id);
        }
        UpdateDownloadsList();
    }

    private async void ClearAllQueued(object? sender, RoutedEventArgs e)
    {
        foreach (var id in await _controller.ClearQueuedDownloadsAsync())
        {
            RemoveDownloadRow(id);
        }
        UpdateDownloadsList();
    }

    private async void DenoUpdate(object? sender, RoutedEventArgs e)
    {
        var progress = new Progress<DownloadProgress>();
        progress.ProgressChanged += UpdateProgress_Changed;
        InfoBar.IsOpen = false;
        await _controller.DenoUpdateAsync(progress);
        progress.ProgressChanged -= UpdateProgress_Changed;
    }

    private async void Discussions(object? sender, RoutedEventArgs e) => await LaunchUriAsync(_appInfo.DiscussionsForum);

    private async void GitHubRepo(object? sender, RoutedEventArgs e) => await LaunchUriAsync(_appInfo.SourceRepository);

    private async void ReportABug(object? sender, RoutedEventArgs e) => await LaunchUriAsync(_appInfo.IssueTracker);

    private async void RetryAllFailed(object? sender, RoutedEventArgs e) => await _controller.RetryFailedDownloadsAsync();

    private async void StopAllRemaining(object? sender, RoutedEventArgs e) => await _controller.StopAllDownloadsAsync();

    private async void WindowsUpdate(object? sender, RoutedEventArgs e)
    {
        var progress = new Progress<DownloadProgress>();
        progress.ProgressChanged += UpdateProgress_Changed;
        InfoBar.IsOpen = false;
        await _controller.WindowsUpdateAsync(progress);
        progress.ProgressChanged -= UpdateProgress_Changed;
    }

    private async void YtdlpUpdate(object? sender, RoutedEventArgs e)
    {
        var progress = new Progress<DownloadProgress>();
        progress.ProgressChanged += UpdateProgress_Changed;
        InfoBar.IsOpen = false;
        await _controller.YtdlpUpdateAsync(progress);
        progress.ProgressChanged -= UpdateProgress_Changed;
    }

    public async void ReceiveExternalUrl(Uri uri)
    {
        try
        {
            await AddDownloadAsync(uri);
        }
        catch (Exception error)
        {
            _serviceProvider.GetRequiredService<INotificationService>().Send(new AppNotification(_translationService._("An error occurred while discovering media"), NotificationSeverity.Error)
            {
                Action = "error",
                ActionParam = error.ToString()
            });
        }
    }

    private Task AddDownloadAsync(Uri? uri)
    {
        return RunAddDialogAsync(dialog => uri is not null ? dialog.ShowAsync(uri) : dialog.ShowAsync());
    }

    private async Task RunAddDialogAsync(Func<AddDownloadDialog, Task> showDialogAsync)
    {
        var acquired = false;
        try
        {
            await _startupReady.Task.WaitAsync(_windowClosed.Token);
            await _addDialogGate.WaitAsync(_windowClosed.Token);
            acquired = true;
            await DialogQueueHelper.WaitForOpenDialogsAsync(MainGrid.XamlRoot, _windowClosed.Token);
            _windowClosed.Token.ThrowIfCancellationRequested();
            var addDownloadDialog = _serviceProvider.GetRequiredService<AddDownloadDialog>();
            addDownloadDialog.WindowId = AppWindow.Id;
            addDownloadDialog.RequestedTheme = MainGrid.ActualTheme;
            addDownloadDialog.XamlRoot = MainGrid.XamlRoot;
            await showDialogAsync(addDownloadDialog);
        }
        catch (OperationCanceledException) when (_windowClosed.IsCancellationRequested)
        {
        }
        finally
        {
            if (acquired)
            {
                _addDialogGate.Release();
            }
        }
    }

    private async Task LaunchUriAsync(Uri? uri)
    {
        if (uri is null)
        {
            return;
        }
        await Launcher.LaunchUriAsync(uri);
    }

    private void UpdateDownloadsList()
    {
        var activeFilterItem = (NavViewDownloads.SelectedItem as NavigationViewItem);
        if (activeFilterItem is null || activeFilterItem.Tag as string is not ("0" or "1" or "2" or "3" or "4"))
        {
            activeFilterItem = _lastDownloadsNavItem ?? NavDownloadsAll;
        }
        var selectedTag = (activeFilterItem.Tag as string) ?? "0";
        var targetRows = new List<DownloadRow>(_downloadRows.Count);
        var targetSet = new HashSet<DownloadRow>();
        for (var i = _downloadOrder.Count - 1; i >= 0; i--)
        {
            if (_downloadRows.TryGetValue(_downloadOrder[i], out var row) && selectedTag switch
            {
                "1" => row.Status == DownloadStatus.Running || row.Status == DownloadStatus.Paused,
                "2" => row.Status == DownloadStatus.Queued,
                "3" => row.Status == DownloadStatus.Success || row.Status == DownloadStatus.Error || row.Status == DownloadStatus.Stopped,
                "4" => row.Status == DownloadStatus.Error,
                _ => true
            })
            {
                targetRows.Add(row);
                targetSet.Add(row);
            }
        }
        for (var i = _visibleDownloadRows.Count - 1; i >= 0; i--)
        {
            if (!targetSet.Contains(_visibleDownloadRows[i]))
            {
                _visibleDownloadRows.RemoveAt(i);
            }
        }
        for (var i = 0; i < targetRows.Count; i++)
        {
            var desired = targetRows[i];
            if (i < _visibleDownloadRows.Count && ReferenceEquals(_visibleDownloadRows[i], desired))
            {
                continue;
            }
            var existingIndex = -1;
            for (var j = i + 1; j < _visibleDownloadRows.Count; j++)
            {
                if (ReferenceEquals(_visibleDownloadRows[j], desired))
                {
                    existingIndex = j;
                    break;
                }
            }
            if (existingIndex >= 0)
            {
                _visibleDownloadRows.RemoveAt(existingIndex);
            }
            _visibleDownloadRows.Insert(i, desired);
        }
        var downloadsPage = targetRows.Count > 0 ? 1 : 0;
        if (ViewStackDownloads.SelectedIndex != downloadsPage)
        {
            ViewStackDownloads.SelectedIndex = downloadsPage;
        }
        if (_controller.IsSimplifiedModeActive)
        {
            ApplySimplifiedModeLayout();
        }
        else
        {
            ScrollDownloads.Visibility = Visibility.Visible;
        }
        BtnClassicNoneAdd.Visibility = Visibility.Visible;
        StatusNoneDownloads.Description = _translationService._("There are no downloads of this type");
        InfoBadgeDownloadsAll.Value = _controller.RemainingDownloadsCount;
        InfoBadgeDownloadsAll.Visibility = _controller.RemainingDownloadsCount > 0 ? Visibility.Visible : Visibility.Collapsed;
        InfoBadgeDownloadsRunning.Value = _controller.RunningDownloadsCount;
        InfoBadgeDownloadsRunning.Visibility = _controller.RunningDownloadsCount > 0 ? Visibility.Visible : Visibility.Collapsed;
        InfoBadgeDownloadsQueued.Value = _controller.QueuedDownloadsCount;
        InfoBadgeDownloadsQueued.Visibility = _controller.QueuedDownloadsCount > 0 ? Visibility.Visible : Visibility.Collapsed;
        InfoBadgeDownloadsCompleted.Value = _controller.CompletedDownloadsCount;
        InfoBadgeDownloadsCompleted.Visibility = _controller.CompletedDownloadsCount > 0 ? Visibility.Visible : Visibility.Collapsed;
        InfoBadgeDownloadsFailed.Value = _controller.FailedDownloadsCount;
        InfoBadgeDownloadsFailed.Visibility = _controller.FailedDownloadsCount > 0 ? Visibility.Visible : Visibility.Collapsed;
    }
}
