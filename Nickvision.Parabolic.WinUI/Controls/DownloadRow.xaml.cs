using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.Extensions.Logging;
using Nickvision.Desktop.Globalization;
using Nickvision.Parabolic.Shared.Events;
using Nickvision.Parabolic.Shared.Helpers;
using Nickvision.Parabolic.Shared.Models;
using Nickvision.Parabolic.Shared.Services;
using Nickvision.Parabolic.WinUI.Helpers;
using System;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Threading.Tasks;
using Windows.Storage;
using Windows.System;
using DispatcherQueueTimer = Microsoft.UI.Dispatching.DispatcherQueueTimer;

namespace Nickvision.Parabolic.WinUI.Controls;

public sealed partial class DownloadRow : UserControl
{
    private enum ButtonsPage
    {
        Running = 0,
        Done,
        Error
    }

    private readonly IThumbnailService _thumbnailService;
    private readonly ILogger<DownloadRow> _logger;
    private readonly ITranslationService _translator;
    private readonly DispatcherQueueTimer _logRefreshTimer;
    private int _id;
    private string _path;
    private BoundedLog _log;
    private bool _logDirty;
    private long _lastLogUiUpdateTicks;
    private long _lastProgressUiUpdateTicks;
    private bool _isPaused;
    private string _currentVisualState = "StatusRunningState";
    private bool _visualStateApplied;

    public event EventHandler<int>? PauseRequested;
    public event EventHandler<int>? ResumeRequested;
    public event EventHandler<int>? StopRequested;
    public event EventHandler<int>? RetryRequested;

    public DownloadStatus Status { get; private set; }

    public DownloadRow(IThumbnailService thumbnailService, ITranslationService translator, ILogger<DownloadRow> logger)
    {
        InitializeComponent();
        LocalizationHelper.Apply(this, translator);
        _thumbnailService = thumbnailService;
        _logger = logger;
        _translator = translator;
        _id = -1;
        _path = string.Empty;
        _log = new BoundedLog();
        _logDirty = false;
        _lastLogUiUpdateTicks = 0;
        _lastProgressUiUpdateTicks = 0;
        _isPaused = false;
        _visualStateApplied = false;
        _logRefreshTimer = DispatcherQueue.CreateTimer();
        _logRefreshTimer.Interval = TimeSpan.FromMilliseconds(250);
        _logRefreshTimer.IsRepeating = false;
        _logRefreshTimer.Tick += (_, _) =>
        {
            if (_logDirty)
            {
                FlushLogToUi();
            }
        };
        Loaded += (_, _) => VisualStateManager.GoToState(this, _currentVisualState, false);
        BtnShowLog.Text = _translator._("Log");
        ActionsFlyout.MenuFlyoutPresenterStyle = new Style(typeof(MenuFlyoutPresenter))
        {
            Setters = { new Setter(FlowDirectionProperty, FlowDirection) }
        };
        LocalizationHelper.Apply(BtnShowLog, translator);
        SetActionLabel(BtnMore, _translator._("Options"));
        SetActionLabel(BtnPauseResume, _translator._("Pause"));
        SetActionLabel(BtnStop, _translator._("Stop"));
        SetActionLabel(BtnPlay, _translator._("Play"));
        SetActionLabel(BtnOpenFolder, _translator._("Open"));
        AutomationProperties.SetName(BtnCopyFile, _translator._("Copy"));
        CopyFileToolTip.Content = _translator._("Copy the file to paste it into another app");
        SetActionLabel(BtnRetry, _translator._("Retry"));
    }

    private static void SetActionLabel(Button button, string text)
    {
        AutomationProperties.SetName(button, text);
        ToolTipService.SetToolTip(button, text);
    }

    private void SetVisualState(string stateName)
    {
        if (_visualStateApplied && _currentVisualState == stateName)
        {
            return;
        }
        _currentVisualState = stateName;
        _visualStateApplied = true;
        VisualStateManager.GoToState(this, stateName, false);
    }

    private static string FormatCompletedFileInfo(string path)
    {
        var ext = Path.GetExtension(path).TrimStart('.').ToUpperInvariant();
        string? sizeText = null;
        try
        {
            if (!string.IsNullOrEmpty(path) && File.Exists(path))
            {
                sizeText = FormatFileSize(new FileInfo(path).Length);
            }
        }
        catch
        {
        }
        if (!string.IsNullOrEmpty(ext) && !string.IsNullOrEmpty(sizeText))
        {
            return $"{ext} • {sizeText}";
        }
        return !string.IsNullOrEmpty(ext) ? ext : (sizeText ?? string.Empty);
    }

    private static string FormatFileSize(long bytes)
    {
        string[] units = ["B", "KB", "MB", "GB", "TB"];
        double size = Math.Max(0, bytes);
        var unitIndex = 0;
        while (size >= 1024.0 && unitIndex < units.Length - 1)
        {
            size /= 1024.0;
            unitIndex++;
        }
        return unitIndex == 0
            ? $"{size:0} {units[unitIndex]}"
            : $"{size:0.0} {units[unitIndex]}";
    }

    public async Task TriggerAddedStateAsync(DownloadAddedEventArgs args)
    {
        BitmapImage? thumbnailSource = null;
        try
        {
            const int decodeThumbnailWidth = 192;
            using var thumbnailMemoryStream = await _thumbnailService.GetImageStreamAsync(args.Url);
            if (thumbnailMemoryStream.Length > 0)
            {
                using var thumbnailStream = thumbnailMemoryStream.AsRandomAccessStream();
                var bitmapImage = new BitmapImage
                {
                    DecodePixelWidth = decodeThumbnailWidth,
                    DecodePixelType = DecodePixelType.Physical
                };
                await bitmapImage.SetSourceAsync(thumbnailStream);
                thumbnailSource = bitmapImage;
            }
        }
        catch
        {
        }
        _id = args.Id;
        _path = args.Path;
        ImgThumbnail.Source = thumbnailSource;
        IcnThumbnailFallback.Visibility = thumbnailSource is null ? Visibility.Visible : Visibility.Collapsed;
        LblTitle.Text = Path.GetFileName(_path);
        ToolTipService.SetToolTip(LblTitle, LblTitle.Text);
        ProgBar.Visibility = Visibility.Visible;
        ProgBar.Value = 0.0;
        GridFileInfo.Visibility = Visibility.Collapsed;
        LblStatus.Text = string.Empty;
        LblStatus.Visibility = Visibility.Collapsed;
        if (args.Status == DownloadStatus.Queued)
        {
            Status = DownloadStatus.Queued;
            SetVisualState("StatusWarningState");
            IcnStatus.Glyph = "\uE917";
            LblStatusBadge.Text = _translator._("Queued");
            ProgBar.IsIndeterminate = false;
        }
        else if (args.Status == DownloadStatus.Running)
        {
            Status = DownloadStatus.Running;
            SetVisualState("StatusRunningState");
            IcnStatus.Glyph = "\uE896";
            LblStatusBadge.Text = _translator._("Running");
            ProgBar.IsIndeterminate = true;
        }
        else
        {
            Status = DownloadStatus.Running;
            SetVisualState("StatusRunningState");
            IcnStatus.Glyph = "\uE896";
            LblStatusBadge.Text = _translator._("Processing");
            ProgBar.IsIndeterminate = true;
        }
        ViewStackButtons.SelectedIndex = (int)ButtonsPage.Running;
    }

    public void TriggerCompletedState(DownloadCompletedEventArgs args)
    {
        _path = args.Path;
        _logRefreshTimer.Stop();
        if (args.Log.Length > 0)
        {
            _log = new BoundedLog();
            _log.Enqueue(args.Log.ToString());
            _logDirty = true;
        }
        LblTitle.Text = Path.GetFileName(_path);
        ToolTipService.SetToolTip(LblTitle, LblTitle.Text);
        if (GridLog.Visibility == Visibility.Visible)
        {
            FlushLogToUi();
        }
        ProgBar.Value = 1.0;
        ProgBar.IsIndeterminate = false;
        LblStatus.Text = string.Empty;
        LblStatus.Visibility = Visibility.Collapsed;
        if (args.Status == DownloadStatus.Error)
        {
            Status = DownloadStatus.Error;
            SetVisualState("StatusErrorState");
            IcnStatus.Glyph = "\uEA39";
            LblStatusBadge.Text = _translator._("Error");
            ProgBar.Visibility = Visibility.Visible;
            GridFileInfo.Visibility = Visibility.Collapsed;
            ViewStackButtons.SelectedIndex = (int)ButtonsPage.Error;
        }
        else if (args.Status == DownloadStatus.Success)
        {
            Status = DownloadStatus.Success;
            SetVisualState("StatusSuccessState");
            IcnStatus.Glyph = "\uE930";
            LblStatusBadge.Text = _translator._("Success");
            ProgBar.Visibility = Visibility.Collapsed;
            var fileInfoText = FormatCompletedFileInfo(_path);
            LblFileInfo.Text = fileInfoText;
            GridFileInfo.Visibility = string.IsNullOrEmpty(fileInfoText) ? Visibility.Collapsed : Visibility.Visible;
            ViewStackButtons.SelectedIndex = (int)ButtonsPage.Done;
        }
    }

    public void TriggerPausedState()
    {
        Status = DownloadStatus.Paused;
        SetVisualState("StatusWarningState");
        IcnStatus.Glyph = "\uE769";
        LblStatusBadge.Text = _translator._("Paused");
        ProgBar.IsIndeterminate = false;
        FntPauseResume.Glyph = "\uE768";
        SetActionLabel(BtnPauseResume, _translator._("Resume"));
        _isPaused = true;
    }

    public void TriggerProgressState(DownloadProgressChangedEventArgs args)
    {
        var now = Environment.TickCount64;
        if (args.LogChunk.Length > 0)
        {
            _log.Enqueue(args.LogChunk.ToString());
            _logDirty = true;
            if (GridLog.Visibility == Visibility.Visible)
            {
                if (now - _lastLogUiUpdateTicks >= 250)
                {
                    _logRefreshTimer.Stop();
                    FlushLogToUi();
                }
                else if (!_logRefreshTimer.IsRunning)
                {
                    _logRefreshTimer.Start();
                }
            }
        }
        var isIndeterminate = double.IsNaN(args.Progress) || double.IsNegativeInfinity(args.Progress);
        var isTerminalProgress = !isIndeterminate && args.Progress >= 1.0;
        if (!isTerminalProgress && _lastProgressUiUpdateTicks != 0 && now - _lastProgressUiUpdateTicks < 150)
        {
            return;
        }
        _lastProgressUiUpdateTicks = now;

        SetVisualState("StatusRunningState");
        if (IcnStatus.Glyph != "\uE896")
        {
            IcnStatus.Glyph = "\uE896";
        }
        var runningLabel = _translator._("Running");
        if (LblStatusBadge.Text != runningLabel)
        {
            LblStatusBadge.Text = runningLabel;
        }
        if (ProgBar.Visibility != Visibility.Visible)
        {
            ProgBar.Visibility = Visibility.Visible;
        }
        if (GridFileInfo.Visibility != Visibility.Collapsed)
        {
            GridFileInfo.Visibility = Visibility.Collapsed;
        }
        if (double.IsNaN(args.Progress))
        {
            var processingLabel = _translator._("Processing");
            if (LblStatus.Text != processingLabel)
            {
                LblStatus.Text = processingLabel;
            }
            if (LblStatus.Visibility != Visibility.Visible)
            {
                LblStatus.Visibility = Visibility.Visible;
            }
            if (ProgBar.Value != 0.0)
            {
                ProgBar.Value = 0.0;
            }
            if (!ProgBar.IsIndeterminate)
            {
                ProgBar.IsIndeterminate = true;
            }
        }
        else if (double.IsNegativeInfinity(args.Progress))
        {
            var sleepLabel = _translator._("Sleeping for {0}", TimeSpan.FromSeconds(args.Speed).ToString("g"));
            if (LblStatus.Text != sleepLabel)
            {
                LblStatus.Text = sleepLabel;
            }
            if (LblStatus.Visibility != Visibility.Visible)
            {
                LblStatus.Visibility = Visibility.Visible;
            }
            if (ProgBar.Value != 0.0)
            {
                ProgBar.Value = 0.0;
            }
            if (!ProgBar.IsIndeterminate)
            {
                ProgBar.IsIndeterminate = true;
            }
        }
        else
        {
            var statusText = _translator._("{0}% Complete • {1} • {2} Remaining",
                Math.Round(args.Progress * 100, 2),
                args.Speed > 0 ? args.SpeedString : _translator._("Unknown"),
                args.Eta > 0 ? args.EtaString : _translator._("Unknown"));
            if (LblStatus.Text != statusText)
            {
                LblStatus.Text = statusText;
            }
            if (LblStatus.Visibility != Visibility.Visible)
            {
                LblStatus.Visibility = Visibility.Visible;
            }
            ProgBar.Value = args.Progress;
            if (ProgBar.IsIndeterminate)
            {
                ProgBar.IsIndeterminate = false;
            }
        }
    }

    public void TriggerResumedState()
    {
        Status = DownloadStatus.Running;
        SetVisualState("StatusRunningState");
        IcnStatus.Glyph = "\uE896";
        LblStatusBadge.Text = _translator._("Running");
        FntPauseResume.Glyph = "\uE769";
        SetActionLabel(BtnPauseResume, _translator._("Pause"));
        _isPaused = false;
    }

    public void TriggerStartedFromQueueState()
    {
        Status = DownloadStatus.Running;
        SetVisualState("StatusRunningState");
        IcnStatus.Glyph = "\uE896";
        LblStatusBadge.Text = _translator._("Running");
        LblStatus.Text = string.Empty;
        LblStatus.Visibility = Visibility.Collapsed;
        ProgBar.Visibility = Visibility.Visible;
        GridFileInfo.Visibility = Visibility.Collapsed;
        ProgBar.Value = 0.0;
        ProgBar.IsIndeterminate = true;
    }

    public void TriggerStoppedState()
    {
        Status = DownloadStatus.Stopped;
        _logRefreshTimer.Stop();
        if (GridLog.Visibility == Visibility.Visible)
        {
            FlushLogToUi();
        }
        SetVisualState("StatusErrorState");
        IcnStatus.Glyph = "\uE783";
        LblStatusBadge.Text = _translator._("Stopped");
        LblStatus.Text = string.Empty;
        LblStatus.Visibility = Visibility.Collapsed;
        ProgBar.Visibility = Visibility.Visible;
        GridFileInfo.Visibility = Visibility.Collapsed;
        ProgBar.Value = 1.0;
        ProgBar.IsIndeterminate = false;
        ViewStackButtons.SelectedIndex = (int)ButtonsPage.Error;
    }

    private async void CopyFile(object sender, RoutedEventArgs e)
    {
        if (!BtnCopyFile.IsEnabled)
        {
            return;
        }
        BtnCopyFile.IsEnabled = false;
        string resultText;
        string resultGlyph;
        try
        {
            var owner = Microsoft.UI.Win32Interop.GetWindowFromWindowId(XamlRoot.ContentIslandEnvironment.AppWindowId);
            await FileClipboard.CopyFileAsync(owner, _path);
            resultText = _translator._("Copied");
            resultGlyph = "\uE73E";
        }
        catch (FileNotFoundException)
        {
            resultText = _translator._("File not found");
            resultGlyph = "\uE783";
        }
        catch (Exception ex)
        {
            _logger.LogError(ex, "Could not copy downloaded file {Path} to the clipboard", _path);
            var errorCode = ex is Win32Exception nativeError ? nativeError.NativeErrorCode : ex.HResult;
            resultText = _translator._("Could not copy the file ({0})", $"0x{errorCode:X8}");
            resultGlyph = "\uE783";
        }
        try
        {
            if (IsLoaded)
            {
                AutomationProperties.SetName(BtnCopyFile, resultText);
                CopyFileToolTip.Content = resultText;
                CopyFileToolTip.IsOpen = true;
                FntCopyFile.Glyph = resultGlyph;
                await Task.Delay(TimeSpan.FromSeconds(2));
            }
        }
        finally
        {
            CopyFileToolTip.IsOpen = false;
            CopyFileToolTip.Content = _translator._("Copy the file to paste it into another app");
            AutomationProperties.SetName(BtnCopyFile, _translator._("Copy"));
            FntCopyFile.Glyph = "\uE8C8";
            BtnCopyFile.IsEnabled = true;
        }
    }

    private void OnUnloaded(object sender, RoutedEventArgs e)
    {
        CopyFileToolTip.IsOpen = false;
        _logRefreshTimer.Stop();
    }

    private async void OpenFolder(object sender, RoutedEventArgs e)
    {
        try
        {
            using var _ = Process.Start(new ProcessStartInfo()
            {
                FileName = Path.GetDirectoryName(_path)!,
                UseShellExecute = true
            });
        }
        catch
        {
            await Launcher.LaunchFolderAsync(await StorageFolder.GetFolderFromPathAsync(Path.GetDirectoryName(_path)!));
        }
    }

    private void PauseResume(object sender, RoutedEventArgs e)
    {
        if (_isPaused)
        {
            ResumeRequested?.Invoke(this, _id);
        }
        else
        {
            PauseRequested?.Invoke(this, _id);
        }
    }

    private async void Play(object sender, RoutedEventArgs e)
    {
        try
        {
            using var _ = Process.Start(new ProcessStartInfo()
            {
                FileName = _path,
                UseShellExecute = true
            });
        }
        catch
        {
            await Launcher.LaunchFileAsync(await StorageFile.GetFileFromPathAsync(_path));
        }
    }

    private void Retry(object sender, RoutedEventArgs e) => RetryRequested?.Invoke(this, _id);

    private void ShowLog(object sender, RoutedEventArgs e)
    {
        var isVisible = BtnShowLog.IsChecked;
        GridLog.Visibility = isVisible ? Visibility.Visible : Visibility.Collapsed;
        _logRefreshTimer.Stop();
        if (isVisible)
        {
            FlushLogToUi();
        }
    }

    private void FlushLogToUi()
    {
        _logDirty = false;
        _lastLogUiUpdateTicks = Environment.TickCount64;
        if (GridLog.Visibility != Visibility.Visible)
        {
            return;
        }
        LblLog.Text = _log.ToString();
        ScrollLog.ChangeView(null, ScrollLog.ScrollableHeight, null);
    }

    private void Stop(object sender, RoutedEventArgs e) => StopRequested?.Invoke(this, _id);
}
