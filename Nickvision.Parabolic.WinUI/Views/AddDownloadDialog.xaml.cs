using CommunityToolkit.WinUI;
using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.Windows.Storage.Pickers;
using Nickvision.Desktop.Globalization;
using Nickvision.Desktop.Keyring;
using Nickvision.Desktop.WinUI.Helpers;
using Nickvision.Parabolic.Shared.Controllers;
using Nickvision.Parabolic.Shared.Helpers;
using Nickvision.Parabolic.Shared.Models;
using Nickvision.Parabolic.WinUI.Helpers;
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using Windows.ApplicationModel.DataTransfer;
using Windows.Foundation;

namespace Nickvision.Parabolic.WinUI.Views;

public sealed partial class AddDownloadDialog : ContentDialog
{
    private bool _isOpen;
    private enum Pages
    {
        Discover = 0,
        Loading,
        Single,
        Playlist
    }

    private enum SinglePages
    {
        General = 0,
        Subtitles,
        Advanced
    }

    private enum PlaylistPages
    {
        General = 0,
        Items,
        Subtitles,
        Advanced
    }

    private readonly AddDownloadDialogController _controller;
    private readonly ITranslationService _translationService;
    private DiscoveryContext? _discoveryContext;
    private bool _isUpdatingSubtitleSelection;
    private bool _authUserOverride;
    private bool _isAutoSelectingAuth;
    private int _autoCredentialLookupVersion;

    public WindowId? WindowId { get; set; }

    public AddDownloadDialog(AddDownloadDialogController controller, ITranslationService translationService)
    {
        InitializeComponent();
        LocalizationHelper.Apply(this, translationService);
        ToggleSwitchHelper.Apply(FlowDirection,
            TglUseAuthentication,
            TglDownloadImmediatelyAsVideo,
            TglDownloadImmediatelyAsAudio,
            TglSingleSplitChapters,
            TglSingleExportDescription,
            TglSingleExcludeFromHistory,
            TglPlaylistReverseDownloadOrder,
            TglPlaylistNumberTitles,
            TglPlaylistExportM3U,
            TglPlaylistSplitChapters,
            TglPlaylistExportDescription,
            TglPlaylistExcludeFromHistory);
        _controller = controller;
        _controller.ConfirmDuplicateDownloadAsync = ConfirmDuplicateDownloadAsync;
        Opened += (_, _) => _isOpen = true;
        Closed += (_, _) => _isOpen = false;
        _translationService = translationService;
        _discoveryContext = null;
        _isUpdatingSubtitleSelection = false;
        Title = _translationService._("Add Download");
        PrimaryButtonText = _translationService._("Discover");
        CloseButtonText = _translationService._("Cancel");
        DefaultButton = ContentDialogButton.Primary;
        IsPrimaryButtonEnabled = false;
        LblUrl.Text = _translationService._("Media URL");
        TxtUrl.PlaceholderText = _translationService._("Enter media url here");
        LblSelectBatchFile.Text = _translationService._("Select Batch File");
        LblUseAuthentication.Text = _translationService._("Use Authentication");
        LblFastSaveFolder.Text = _translationService._("Save Folder");
        ToolTipService.SetToolTip(BtnFastSelectSaveFolder, _translationService._("Select Save Folder"));
        AutomationProperties.SetName(BtnFastSelectSaveFolder, _translationService._("Select Save Folder"));
        AutomationProperties.SetName(TglUseAuthentication, _translationService._("Use Authentication"));
        CmbCredential.Header = _translationService._("Credential");
        LblUsername.Text = _translationService._("Username");
        TxtUsername.PlaceholderText = _translationService._("Enter username here");
        LblPassword.Text = _translationService._("Password");
        TxtPassword.PlaceholderText = _translationService._("Enter password here");
        LblDownloadImmediatelyAsVideo.Text = _translationService._("Download Immediately as Video");
        AutomationProperties.SetName(TglDownloadImmediatelyAsVideo, _translationService._("Download Immediately as Video"));
        LblDownloadImmediatelyAsAudio.Text = _translationService._("Download Immediately as Audio");
        AutomationProperties.SetName(TglDownloadImmediatelyAsAudio, _translationService._("Download Immediately as Audio"));
        TeachDownloadImmediately.Title = _translationService._("Warning");
        TeachDownloadImmediately.Subtitle = _translationService._("BearDL will download media based off of previously configured options and sensible defaults. Options including save folder, format, and subtitle selection will not be shown.");
        LblLoading.Text = _translationService._("This may take some time...");
        NavViewItemSingleGeneral.Text = _translationService._("General");
        NavViewItemSingleSubtitles.Text = _translationService._("Subtitles");
        NavViewItemSingleAdvanced.Text = _translationService._("Advanced");
        LblSingleSaveFilename.Text = _translationService._("File Name");
        ToolTipService.SetToolTip(BtnSingleRevertFilename, _translationService._("Revert to Title"));
        LblSingleSaveFolder.Text = _translationService._("Save Folder");
        ToolTipService.SetToolTip(BtnSingleSelectSaveFolder, _translationService._("Select Save Folder"));
        CmbSingleFileType.Header = _translationService._("File Type");
        TeachSingleFileType.Title = _translationService._("Warning");
        TeachSingleFileType.Subtitle = _translationService._("Generic types do not support embedding thumbnails and subtitles. If necessary, please select a specific type that is known to support embedding to prevent separate files from being written.");
        CmbSingleVideoFormat.Header = _translationService._("Video Format");
        CmbSingleAudioFormat.Header = _translationService._("Audio Format");
        StatusSingleSubtitles.Title = _translationService._("No Subtitles");
        StatusSingleSubtitles.Description = _translationService._("No subtitles were found for this media.");
        LblSingleSelectAllSubtitles.Text = _translationService._("Select All");
        LblSingleDeselectAllSubtitles.Text = _translationService._("Deselect All");
        TxtSingleSubtitlesSearch.PlaceholderText = _translationService._("Search subtitles");
        LblSingleSplitChapters.Text = _translationService._("Split into Files by Chapters");
        AutomationProperties.SetName(TglSingleSplitChapters, LblSingleSplitChapters.Text);
        LblSingleExportDescription.Text = _translationService._("Export Description to File");
        AutomationProperties.SetName(TglSingleExportDescription, LblSingleExportDescription.Text);
        LblSingleExcludeFromHistory.Text = _translationService._("Exclude from History");
        AutomationProperties.SetName(TglSingleExcludeFromHistory, LblSingleExcludeFromHistory.Text);
        CmbSinglePostProcessorArgument.Header = _translationService._("Post Processor Argument");
        TxtSingleStartTime.Header = _translationService._("Start Time");
        TxtSingleEndTime.Header = _translationService._("End Time");
        NavViewItemPlaylistGeneral.Text = _translationService._("General");
        NavViewItemPlaylistItems.Text = _translationService._("Items");
        NavViewItemPlaylistSubtitles.Text = _translationService._("Subtitles");
        NavViewItemPlaylistAdvanced.Text = _translationService._("Advanced");
        LblPlaylistSaveFolder.Text = _translationService._("Save Folder");
        ToolTipService.SetToolTip(BtnPlaylistSelectSaveFolder, _translationService._("Select Save Folder"));
        CmbPlaylistFileType.Header = _translationService._("File Type");
        TeachPlaylistFileType.Title = _translationService._("Warning");
        TeachPlaylistFileType.Subtitle = _translationService._("Generic types do not support embedding thumbnails and subtitles. If necessary, please select a specific type that is known to support embedding to prevent separate files from being written.");
        CmbPlaylistSuggestedVideoResolution.Header = _translationService._("Suggested Video Resolution");
        CmbPlaylistSuggestedAudioBitrate.Header = _translationService._("Suggested Audio Bitrate");
        LblPlaylistSelectAllItems.Text = _translationService._("Select All");
        LblPlaylistDeselectAllItems.Text = _translationService._("Deselect All");
        LblPlaylistReverseDownloadOrder.Text = _translationService._("Reverse Download Order");
        AutomationProperties.SetName(TglPlaylistReverseDownloadOrder, LblPlaylistReverseDownloadOrder.Text);
        LblPlaylistNumberTitles.Text = _translationService._("Number Titles");
        AutomationProperties.SetName(TglPlaylistNumberTitles, LblPlaylistNumberTitles.Text);
        TeachPlaylistNumberTitles.Title = _translationService._("Warning");
        TeachPlaylistNumberTitles.Subtitle = _translationService._("Numbering will be applied to titles of selected items in succession on download.");
        StatusPlaylistSubtitles.Title = _translationService._("No Subtitles");
        StatusPlaylistSubtitles.Description = _translationService._("No subtitles were found in this playlist.");
        LblPlaylistSelectAllSubtitles.Text = _translationService._("Select All");
        LblPlaylistDeselectAllSubtitles.Text = _translationService._("Deselect All");
        LblPlaylistSubtitleNote.Text = _translationService._("Note: Some playlist items may not contain subtitles for a selected language.");
        TxtPlaylistSubtitlesSearch.PlaceholderText = _translationService._("Search subtitles");
        LblPlaylistExportM3U.Text = _translationService._("Export M3U Playlist File");
        AutomationProperties.SetName(TglPlaylistExportM3U, LblPlaylistExportM3U.Text);
        LblPlaylistSplitChapters.Text = _translationService._("Split into Files by Chapters");
        AutomationProperties.SetName(TglPlaylistSplitChapters, LblPlaylistSplitChapters.Text);
        LblPlaylistExportDescription.Text = _translationService._("Export Description to File");
        AutomationProperties.SetName(TglPlaylistExportDescription, LblPlaylistExportDescription.Text);
        LblPlaylistExcludeFromHistory.Text = _translationService._("Exclude from History");
        AutomationProperties.SetName(TglPlaylistExcludeFromHistory, LblPlaylistExcludeFromHistory.Text);
        CmbPlaylistPostProcessorArgument.Header = _translationService._("Post Processor Argument");
    }

    public async new Task<ContentDialogResult> ShowAsync()
    {
        _authUserOverride = false;
        _isAutoSelectingAuth = true;
        try
        {
            CmbCredential.ItemsSource = (await _controller.GetAvailableCredentialsAsync()).ToBindableSelectonItems();
            CmbCredential.SelectSelectionItem();
            TglUseAuthentication.IsOn = false;
        }
        finally
        {
            _isAutoSelectingAuth = false;
        }
        ViewStack.SelectedIndex = (int)Pages.Discover;
        SetViewport(420);
        var fastDownload = _controller.FastDownload;
        RowFastSaveFolder.Visibility = fastDownload ? Visibility.Visible : Visibility.Collapsed;
        TxtFastSaveFolder.Text = _controller.PreviousSaveFolder;
        PrimaryButtonText = _translationService._(fastDownload ? "Download" : "Discover");
        RowDownloadImmediatelyAsVideo.Visibility = fastDownload ? Visibility.Collapsed : Visibility.Visible;
        RowDownloadImmediatelyAsAudio.Visibility = fastDownload ? Visibility.Collapsed : Visibility.Visible;
        if (!fastDownload)
        {
            TglDownloadImmediatelyAsVideo.IsOn = _controller.PreviousDownloadImmediatelyAsVideo;
            TglDownloadImmediatelyAsAudio.IsOn = _controller.PreviousDownloadImmediatelyAsAudio;
        }
        if (string.IsNullOrEmpty(TxtUrl.Text))
        {
            if (Clipboard.GetContent().Contains(StandardDataFormats.Text))
            {
                var clipboardText = await Clipboard.GetContent().GetTextAsync();
                if (clipboardText.TryExtractHttpUri(out var uri))
                {
                    TxtUrl.Text = uri.ToString();
                    IsPrimaryButtonEnabled = true;
                }
            }
        }
        await SyncAutoCredentialAsync();
        var result = await base.ShowAsync();
        if (result != ContentDialogResult.Primary)
        {
            return result;
        }
        if (fastDownload)
        {
            // The URL dialog has closed. Prepare and queue every item in the
            // background; this task handles failures through app notifications.
            _ = _controller.AddFastDownloadsAsync(ParseInputUrl(TxtUrl.Text), TglUseAuthentication.IsOn ? GetSelectedCredential() : null, TxtFastSaveFolder.Text, !_authUserOverride);
            return result;
        }
        var cancellationToken = new CancellationTokenSource();
        Title = _translationService._("Discovering Media");
        PrimaryButtonText = null;
        CloseButtonText = _translationService._("Cancel");
        DefaultButton = ContentDialogButton.None;
        ViewStack.SelectedIndex = (int)Pages.Loading;
        SetViewport(320);
        TypedEventHandler<ContentDialog, ContentDialogOpenedEventArgs>? onOpened = null;
        onOpened = async (_, _) =>
        {
            Opened -= onOpened;
            await DiscoverMediaAsync(cancellationToken.Token);
        };
        Opened += onOpened;
        result = await base.ShowAsync();
        Opened -= onOpened;
        if (result == ContentDialogResult.Primary)
        {
            if (_discoveryContext is not null && _discoveryContext.Items.Count > 1)
            {
                await DownloadPlaylistAsync();
            }
            else
            {
                await DownloadSingleAsync();
            }
        }
        else
        {
            cancellationToken.Cancel();
        }
        cancellationToken.Dispose();
        return result;
    }

    public async Task<ContentDialogResult> ShowAsync(Uri url)
    {
        TxtUrl.Text = url.ToString();
        IsPrimaryButtonEnabled = true;
        return await ShowAsync();
    }

    public Task QuickDownloadAsync(Uri url)
    {
        return _controller.AddFastDownloadsAsync(url, null, _controller.PreviousSaveFolder);
    }

    public bool IsFastDownload => _controller.FastDownload;

    public Task StartDownloadAsync(Uri url)
    {
        return _controller.FastDownload ? QuickDownloadAsync(url) : ShowCustomDiscoverAsync(url);
    }

    public async Task<ContentDialogResult> ShowCustomDiscoverAsync(Uri url)
    {
        _authUserOverride = false;
        TxtUrl.Text = url.ToString();
        IsPrimaryButtonEnabled = true;
        _isAutoSelectingAuth = true;
        try
        {
            CmbCredential.ItemsSource = (await _controller.GetAvailableCredentialsAsync()).ToBindableSelectonItems();
            CmbCredential.SelectSelectionItem();
            TglUseAuthentication.IsOn = false;
        }
        finally
        {
            _isAutoSelectingAuth = false;
        }
        TglDownloadImmediatelyAsVideo.IsOn = false;
        TglDownloadImmediatelyAsAudio.IsOn = false;
        var cancellationToken = new CancellationTokenSource();
        Title = _translationService._("Discovering Media");
        PrimaryButtonText = null;
        CloseButtonText = _translationService._("Cancel");
        DefaultButton = ContentDialogButton.None;
        ViewStack.SelectedIndex = (int)Pages.Loading;
        SetViewport(320);
        TypedEventHandler<ContentDialog, ContentDialogOpenedEventArgs>? onOpened = null;
        onOpened = async (_, _) =>
        {
            Opened -= onOpened;
            await DiscoverMediaAsync(cancellationToken.Token);
        };
        Opened += onOpened;
        var result = await base.ShowAsync();
        Opened -= onOpened;
        if (result == ContentDialogResult.Primary)
        {
            if (_discoveryContext is not null && _discoveryContext.Items.Count > 1)
            {
                await DownloadPlaylistAsync();
            }
            else
            {
                await DownloadSingleAsync();
            }
        }
        else
        {
            cancellationToken.Cancel();
        }
        cancellationToken.Dispose();
        return result;
    }

    private void SetViewport(double width, double height = double.NaN)
    {
        DownloadScrollViewer.Width = width;
        DownloadScrollViewer.Height = height;
        var contentWidth = width - DownloadScrollViewer.Padding.Left - DownloadScrollViewer.Padding.Right;
        ViewStack.Width = contentWidth;
        ViewStack.MaxWidth = contentWidth;
        // Bound every UserControl content presenter, not just the outer scroll
        // viewer. Hidden pages must receive the same constraint before selection.
        foreach (var stack in new[] { ViewStackSingle, ViewStackSingleSubtitles, ViewStackPlaylist, ViewStackPlaylistSubtitles })
        {
            stack.Width = contentWidth;
            stack.MaxWidth = contentWidth;
        }
    }

    private Credential? GetSelectedCredential()
    {
        if (!string.IsNullOrEmpty(TxtUsername.Text) || !string.IsNullOrEmpty(TxtPassword.Password))
        {
            return new Credential("manual", TxtUsername.Text, TxtPassword.Password);
        }
        return (CmbCredential.SelectedItem as BindableSelectionItem)?.ToSelectionItem<Credential?>()?.Value;
    }

    private static Uri ParseInputUrl(string text)
    {
        if (text.TryExtractHttpUri(out var httpUri))
        {
            return httpUri;
        }
        return new Uri(text.Trim());
    }

    private static bool TryParseInputHttpUrl(string? text, out Uri uri)
    {
        if (!string.IsNullOrWhiteSpace(text) && text.TryExtractHttpUri(out uri))
        {
            return true;
        }
        if (!string.IsNullOrWhiteSpace(text) && !text.StartsWith("//", StringComparison.Ordinal) && Uri.TryCreate(text.Trim(), UriKind.Absolute, out var parsed) && !parsed.IsFile)
        {
            uri = parsed;
            return true;
        }
        uri = null!;
        return false;
    }

    private async Task SyncAutoCredentialAsync()
    {
        if (_authUserOverride || !_controller.AutoUseKeyringCredentials)
        {
            return;
        }
        var lookupVersion = Interlocked.Increment(ref _autoCredentialLookupVersion);
        Credential? matched = null;
        if (TryParseInputHttpUrl(TxtUrl.Text, out var uri))
        {
            matched = await _controller.FindMatchingCredentialAsync(uri);
        }
        if (lookupVersion != _autoCredentialLookupVersion || _authUserOverride)
        {
            return;
        }
        if (CmbCredential.ItemsSource is not IEnumerable<BindableSelectionItem> items)
        {
            return;
        }
        _isAutoSelectingAuth = true;
        try
        {
            if (matched is not null)
            {
                var matchedItem = items.FirstOrDefault(x => x.ToSelectionItem<Credential?>()?.Value?.Name == matched.Name);
                if (matchedItem is not null)
                {
                    CmbCredential.SelectedItem = matchedItem;
                    TglUseAuthentication.IsOn = true;
                    return;
                }
            }
            var manualItem = items.FirstOrDefault(x => x.ToSelectionItem<Credential?>()?.Value is null);
            if (manualItem is not null)
            {
                CmbCredential.SelectedItem = manualItem;
            }
            TglUseAuthentication.IsOn = false;
        }
        finally
        {
            _isAutoSelectingAuth = false;
        }
    }

    private async Task DiscoverMediaAsync(CancellationToken cancellationToken)
    {
        var credential = TglUseAuthentication.IsOn ? GetSelectedCredential() : null;
        _controller.PreviousDownloadImmediatelyAsVideo = TglDownloadImmediatelyAsVideo.IsOn;
        _controller.PreviousDownloadImmediatelyAsAudio = TglDownloadImmediatelyAsAudio.IsOn;
        _discoveryContext = await _controller.DiscoverAsync(ParseInputUrl(TxtUrl.Text), credential, cancellationToken, !_authUserOverride);
        if (cancellationToken.IsCancellationRequested)
        {
            return;
        }
        if (_discoveryContext is null)
        {
            if (_isOpen)
            {
                Hide();
            }
            return;
        }
        BitmapImage? thumbnailSource = null;
        try
        {
            const int decodeThumbnailWidth = 192;
            using var thumbnailMemoryStream = await _controller.GetThumbnailImageStreamAsync(_discoveryContext);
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
        Title = _translationService._("Configure Download");
        // Share one viewport across quality, subtitles, and advanced options.
        // Short pages keep the same size; long pages scroll within the viewport.
        SetViewport(498, 440);
        PrimaryButtonText = _translationService._("Download");
        CloseButtonText = _translationService._("Cancel");
        SecondaryButtonText = null;
        DefaultButton = ContentDialogButton.Primary;
        if (_discoveryContext.Items.Count == 1)
        {
            ViewStack.SelectedIndex = (int)Pages.Single;
            ViewStackSingle.SelectedIndex = (int)SinglePages.General;
            ViewStackSingleSubtitles.SelectedIndex = _discoveryContext.SubtitleLanguages.Any() ? 1 : 0;
            ImgSingleThumbnail.Source = thumbnailSource;
            LblSingleTitle.Text = _discoveryContext.Title;
            LblSingleUrl.Text = _discoveryContext.Url.ToString();
            TxtSingleSaveFilename.Text = _discoveryContext.Items[0].Label;
            TxtSingleSaveFolder.Text = _controller.PreviousSaveFolder;
            CmbSingleVideoFormat.ItemsSource = _discoveryContext.VideoFormats.ToBindableSelectonItems();
            CmbSingleAudioFormat.ItemsSource = _discoveryContext.AudioFormats.ToBindableSelectonItems();
            CmbSingleFileType.ItemsSource = _discoveryContext.FileTypes.ToBindableSelectonItems();
            CmbSingleFileType.SelectSelectionItem();
            ListSingleSubtitles.ItemsSource = _discoveryContext.SubtitleLanguages.ToBindableSelectonItems();
            ListSingleSubtitles.SelectSelectionItems();
            TxtSingleSubtitlesSearch.Text = string.Empty;
            TglSingleSplitChapters.IsOn = _controller.PreviousSplitChapters;
            TglSingleExportDescription.IsOn = _controller.PreviousExportDescription;
            CmbSinglePostProcessorArgument.ItemsSource = _controller.GetAvailablePostProcessorArguments().ToBindableSelectonItems();
            CmbSinglePostProcessorArgument.SelectSelectionItem();
            TxtSingleStartTime.PlaceholderText = _discoveryContext.Items[0].StartTime;
            TxtSingleStartTime.Text = _discoveryContext.Items[0].StartTime;
            TxtSingleEndTime.PlaceholderText = _discoveryContext.Items[0].EndTime;
            TxtSingleEndTime.Text = _discoveryContext.Items[0].EndTime;
            if (TglDownloadImmediatelyAsVideo.IsOn || TglDownloadImmediatelyAsAudio.IsOn)
            {
                Hide();
                await DownloadSingleAsync();
            }
        }
        else
        {
            ViewStack.SelectedIndex = (int)Pages.Playlist;
            ViewStackPlaylist.SelectedIndex = (int)PlaylistPages.General;
            ViewStackPlaylistSubtitles.SelectedIndex = _discoveryContext.SubtitleLanguages.Any() ? 1 : 0;
            ImgPlaylistThumbnail.Source = thumbnailSource;
            LblPlaylistTitle.Text = _discoveryContext.Title;
            LblPlaylistUrl.Text = _discoveryContext.Url.ToString();
            TxtPlaylistSaveFolder.Text = _controller.PreviousSaveFolder;
            CmbPlaylistFileType.ItemsSource = _discoveryContext.FileTypes.ToBindableSelectonItems();
            CmbPlaylistFileType.SelectSelectionItem();
            CmbPlaylistSuggestedVideoResolution.ItemsSource = _discoveryContext.VideoResolutions.ToBindableSelectonItems();
            CmbPlaylistSuggestedVideoResolution.SelectSelectionItem();
            CmbPlaylistSuggestedAudioBitrate.ItemsSource = _discoveryContext.AudioBitrates.ToBindableSelectonItems();
            CmbPlaylistSuggestedAudioBitrate.SelectSelectionItem();
            LblPlaylistItemsTime.Text = _translationService._("Total Duration: {0}", _discoveryContext.TotalDuration);
            TglPlaylistReverseDownloadOrder.IsOn = _controller.PreviousReverseDownloadOrder;
            TglPlaylistNumberTitles.IsOn = _controller.PreviousNumberTitles;
            ListPlaylistItems.ItemsSource = _discoveryContext.Items.ToBindableMediaSelectionItems();
            ListPlaylistItems.SelectMediaSelectionItems();
            ListPlaylistSubtitles.ItemsSource = _discoveryContext.SubtitleLanguages.ToBindableSelectonItems();
            ListPlaylistSubtitles.SelectSelectionItems();
            TxtPlaylistSubtitlesSearch.Text = string.Empty;
            TglPlaylistExportM3U.IsOn = _controller.PreviousExportM3U;
            TglPlaylistSplitChapters.IsOn = _controller.PreviousSplitChapters;
            TglPlaylistExportDescription.IsOn = _controller.PreviousExportDescription;
            CmbPlaylistPostProcessorArgument.ItemsSource = _controller.GetAvailablePostProcessorArguments().ToBindableSelectonItems();
            CmbPlaylistPostProcessorArgument.SelectSelectionItem();
            if (TglDownloadImmediatelyAsVideo.IsOn || TglDownloadImmediatelyAsAudio.IsOn)
            {
                Hide();
                await DownloadPlaylistAsync();
            }
        }
    }

    private async Task<bool> ConfirmDuplicateDownloadAsync(string message)
    {
        // Immediate-download discovery may still have its dialog open.
        if (_isOpen)
        {
            var closed = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
            void OnClosed(ContentDialog sender, ContentDialogClosedEventArgs args) => closed.TrySetResult(true);
            Closed += OnClosed;
            Hide();
            try
            {
                await closed.Task;
            }
            finally
            {
                Closed -= OnClosed;
            }
        }
        return await DialogQueueHelper.ConfirmDuplicateDownloadAsync(XamlRoot, message, _translationService, FlowDirection, RequestedTheme);
    }

    private Task DownloadSingleAsync() => _controller.AddSingleDownloadAsync(_discoveryContext!,
        TxtSingleSaveFilename.Text,
        TxtSingleSaveFolder.Text,
        (CmbSingleFileType.SelectedItem as BindableSelectionItem)!.ToSelectionItem<MediaFileType>()!,
        (CmbSingleVideoFormat.SelectedItem as BindableSelectionItem)!.ToSelectionItem<Format>()!,
        (CmbSingleAudioFormat.SelectedItem as BindableSelectionItem)!.ToSelectionItem<Format>()!,
        _discoveryContext!.SubtitleLanguages.Where(x => x.ShouldSelect),
        TglSingleSplitChapters.IsOn,
        TglSingleExportDescription.IsOn,
        TglSingleExcludeFromHistory.IsOn,
        (CmbSinglePostProcessorArgument.SelectedItem as BindableSelectionItem)!.ToSelectionItem<PostProcessorArgument?>()!,
        TxtSingleStartTime.Text,
        TxtSingleEndTime.Text
    );

    private async Task DownloadPlaylistAsync()
    {
        var selectedPlaylistItems = new List<MediaSelectionItem>();
        foreach (var item in ListPlaylistItems.SelectedItems)
        {
            selectedPlaylistItems.Add((item as BindableMediaSelectionItem)!.SelectionItem);
        }
        await _controller.AddPlaylistDownloadsAsync(_discoveryContext!,
            selectedPlaylistItems,
            TxtPlaylistSaveFolder.Text,
            (CmbPlaylistFileType.SelectedItem as BindableSelectionItem)!.ToSelectionItem<MediaFileType>()!,
            (CmbPlaylistSuggestedVideoResolution.SelectedItem as BindableSelectionItem)!.ToSelectionItem<VideoResolution>()!,
            (CmbPlaylistSuggestedAudioBitrate.SelectedItem as BindableSelectionItem)!.ToSelectionItem<double>()!,
            TglPlaylistReverseDownloadOrder.IsOn,
            TglPlaylistNumberTitles.IsOn,
            _discoveryContext!.SubtitleLanguages.Where(x => x.ShouldSelect),
            TglPlaylistExportM3U.IsOn,
            TglPlaylistSplitChapters.IsOn,
            TglPlaylistExportDescription.IsOn,
            TglPlaylistExcludeFromHistory.IsOn,
            (CmbPlaylistPostProcessorArgument.SelectedItem as BindableSelectionItem)!.ToSelectionItem<PostProcessorArgument?>()!);
    }

    private void TxtUrl_TextChanged(object? sender, TextChangedEventArgs e)
    {
        IsPrimaryButtonEnabled = TxtUrl.Text.TryExtractHttpUri(out _) || (!TxtUrl.Text.StartsWith("//") && Uri.TryCreate(TxtUrl.Text, UriKind.Absolute, out _));
        _ = SyncAutoCredentialAsync();
    }

    private async void BtnSelectBatchFile_Click(object? sender, RoutedEventArgs e)
    {
        var picker = new FileOpenPicker(WindowId!.Value)
        {
            SuggestedStartLocation = PickerLocationId.DocumentsLibrary,
            FileTypeFilter = { ".txt" }
        };
        var file = await picker.PickSingleFileAsync();
        if (file is not null)
        {
            TxtUrl.Text = new Uri(file.Path).ToString();
        }
    }

    private void TglUseAuthentication_Toggled(object? sender, RoutedEventArgs e)
    {
        if (!_isAutoSelectingAuth)
        {
            _authUserOverride = true;
        }
    }

    private void CmbCredential_SelectionChanged(object? sender, SelectionChangedEventArgs e)
    {
        if (!_isAutoSelectingAuth)
        {
            _authUserOverride = true;
        }
        var visibility = (CmbCredential.SelectedItem as BindableSelectionItem)?.ToSelectionItem<Credential?>()?.Value is null ? Visibility.Visible : Visibility.Collapsed;
        TxtUsername.Visibility = visibility;
        TxtPassword.Visibility = visibility;
    }

    private void TxtAuthManual_TextChanged(object? sender, TextChangedEventArgs e)
    {
        if (!_isAutoSelectingAuth)
        {
            _authUserOverride = true;
        }
    }

    private void TxtAuthManual_PasswordChanged(object? sender, RoutedEventArgs e)
    {
        if (!_isAutoSelectingAuth)
        {
            _authUserOverride = true;
        }
    }

    private void TglDownloadImmediatelyAsVideo_Toggled(object? sender, RoutedEventArgs e)
    {
        if (TglDownloadImmediatelyAsVideo.IsOn)
        {
            TglDownloadImmediatelyAsAudio.IsOn = false;
            TeachDownloadImmediately.Target = TglDownloadImmediatelyAsVideo;
            TeachDownloadImmediately.IsOpen = _controller.GetShouldShowDownloadImmediatelyTeach();
        }
    }

    private void TglDownloadImmediatelyAsAudio_Toggled(object? sender, RoutedEventArgs e)
    {
        if (TglDownloadImmediatelyAsAudio.IsOn)
        {
            TglDownloadImmediatelyAsVideo.IsOn = false;
            TeachDownloadImmediately.Target = TglDownloadImmediatelyAsAudio;
            TeachDownloadImmediately.IsOpen = _controller.GetShouldShowDownloadImmediatelyTeach();
        }
    }

    private void NavViewSingle_SelectionChanged(SelectorBar sender, SelectorBarSelectionChangedEventArgs args)
    {
        ViewStackSingle.SelectedIndex = (NavViewSingle.SelectedItem.Tag as string)! switch
        {
            "Subtitles" => (int)SinglePages.Subtitles,
            "Advanced" => (int)SinglePages.Advanced,
            _ => (int)SinglePages.General
        };
    }

    private void BtnSingleRevertFilename_Click(object? sender, RoutedEventArgs e) => TxtSingleSaveFilename.Text = _discoveryContext!.Items[0].Label;

    private async Task PickSaveFolderAsync(Button triggerButton, TextBox targetTextBox)
    {
        triggerButton.IsEnabled = false;
        try
        {
            var picker = new FolderPicker(WindowId!.Value)
            {
                SuggestedStartLocation = PickerLocationId.Downloads
            };
            await Task.Yield();
            var folder = await picker.PickSingleFolderAsync();
            if (folder is not null)
            {
                targetTextBox.Text = folder.Path;
            }
        }
        finally
        {
            triggerButton.IsEnabled = true;
        }
    }

    private async void BtnFastSelectSaveFolder_Click(object? sender, RoutedEventArgs e) => await PickSaveFolderAsync(BtnFastSelectSaveFolder, TxtFastSaveFolder);

    private async void BtnSingleSelectSaveFolder_Click(object? sender, RoutedEventArgs e) => await PickSaveFolderAsync(BtnSingleSelectSaveFolder, TxtSingleSaveFolder);

    private void CmbSingleFileType_SelectionChanged(object? sender, SelectionChangedEventArgs e)
    {
        var selectedFileType = (CmbSingleFileType.SelectedItem as BindableSelectionItem)!.ToSelectionItem<MediaFileType>()!;
        TeachSingleFileType.IsOpen = _controller.GetShouldShowFileTypeTeach(_discoveryContext!, selectedFileType);
        CmbSingleVideoFormat.SelectSelectionItemByFormatId(_controller.PreviousVideoFormatIds[selectedFileType.Value]);
        CmbSingleAudioFormat.SelectSelectionItemByFormatId(_controller.PreviousAudioFormatIds[selectedFileType.Value]);
    }

    private void BtnSingleSelectAllSubtitles_Click(object? sender, RoutedEventArgs e) => ListSingleSubtitles.SelectAll();

    private void BtnSingleDeselectAllSubtitles_Click(object? sender, RoutedEventArgs e) => ListSingleSubtitles.DeselectAll();

    private void NavViewPlaylist_SelectionChanged(SelectorBar sender, SelectorBarSelectionChangedEventArgs args)
    {
        ViewStackPlaylist.SelectedIndex = (NavViewPlaylist.SelectedItem.Tag as string)! switch
        {
            "Items" => (int)PlaylistPages.Items,
            "Subtitles" => (int)PlaylistPages.Subtitles,
            "Advanced" => (int)PlaylistPages.Advanced,
            _ => (int)PlaylistPages.General
        };
    }

    private async void BtnPlaylistSelectSaveFolder_Click(object? sender, RoutedEventArgs e) => await PickSaveFolderAsync(BtnPlaylistSelectSaveFolder, TxtPlaylistSaveFolder);

    private void CmbPlaylistFileType_SelectionChanged(object? sender, SelectionChangedEventArgs e) => TeachPlaylistFileType.IsOpen = _controller.GetShouldShowFileTypeTeach(_discoveryContext!, (CmbPlaylistFileType.SelectedItem as BindableSelectionItem)!.ToSelectionItem<MediaFileType>()!);

    private void BtnPlaylistSelectAllItems_Click(object? sender, RoutedEventArgs e) => ListPlaylistItems.SelectAll();

    private void BtnPlaylistDeselectAllItems_Click(object? sender, RoutedEventArgs e) => ListPlaylistItems.DeselectAll();

    private void TglPlaylistNumberTitles_Toggled(object? sender, RoutedEventArgs e) => TeachPlaylistNumberTitles.IsOpen = _controller.GetShouldShowNumberTitlesTeach();

    private void BtnPlaylistRevertFilename_Click(object? sender, RoutedEventArgs e)
    {
        var index = (int)(sender as Button)!.Tag;
        if (ListPlaylistItems.ItemsSource is IReadOnlyList<BindableMediaSelectionItem> items)
        {
            items[index].Filename = items[index].Label;
        }
    }

    private void ListPlaylistItems_SelectionChanged(object? sender, SelectionChangedEventArgs e)
    {
        var totalDuration = TimeSpan.Zero;
        foreach (var selectedItem in ListPlaylistItems.SelectedItems)
        {
            totalDuration += ((BindableMediaSelectionItem)selectedItem).Duration;
        }
        LblPlaylistItemsTime.Text = _translationService._("Total Duration: {0}", totalDuration);
    }

    private void BtnPlaylistSelectAllSubtitles_Click(object? sender, RoutedEventArgs e) => ListPlaylistSubtitles.SelectAll();

    private void BtnPlaylistDeselectAllSubtitles_Click(object? sender, RoutedEventArgs e) => ListPlaylistSubtitles.DeselectAll();

    private void FilterSubtitles(AutoSuggestBox searchBox, ListView listView)
    {
        if (_discoveryContext is null)
        {
            return;
        }
        var searchText = searchBox.Text.Trim();
        _isUpdatingSubtitleSelection = true;
        listView.ItemsSource = string.IsNullOrEmpty(searchText)
            ? _discoveryContext.SubtitleLanguages.ToBindableSelectonItems()
            : _discoveryContext.SubtitleLanguages.Where(x => x.Value.Language.Contains(searchText, StringComparison.OrdinalIgnoreCase)).ToBindableSelectonItems();
        listView.SelectSelectionItems();
        _isUpdatingSubtitleSelection = false;
    }

    private void TxtSingleSubtitlesSearch_TextChanged(AutoSuggestBox sender, AutoSuggestBoxTextChangedEventArgs e) => FilterSubtitles(TxtSingleSubtitlesSearch, ListSingleSubtitles);

    private void TxtPlaylistSubtitlesSearch_TextChanged(AutoSuggestBox sender, AutoSuggestBoxTextChangedEventArgs e) => FilterSubtitles(TxtPlaylistSubtitlesSearch, ListPlaylistSubtitles);

    private void ListSubtitles_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_isUpdatingSubtitleSelection)
        {
            return;
        }
        foreach (var item in e.AddedItems)
        {
            (item as BindableSelectionItem)!.ShouldSelect = true;
        }
        foreach (var item in e.RemovedItems)
        {
            (item as BindableSelectionItem)!.ShouldSelect = false;
        }
    }
}
