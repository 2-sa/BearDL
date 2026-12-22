using Microsoft.Extensions.Logging;
using Microsoft.Extensions.Hosting;
using Nickvision.Desktop.Application;
using Nickvision.Desktop.Globalization;
using Nickvision.Desktop.Keyring;
using Nickvision.Desktop.Notifications;
using Nickvision.Parabolic.Shared.Helpers;
using Nickvision.Parabolic.Shared.Models;
using Nickvision.Parabolic.Shared.Services;
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;

namespace Nickvision.Parabolic.Shared.Controllers;

public class AddDownloadDialogController
{
    private static AddDownloadTeachType _shownTeachTypeFlag;
    private static readonly SemaphoreSlim s_fastDownloadSlots = new(2, 2);

    private readonly ILogger<AddDownloadDialogController> _logger;
    private readonly IHostApplicationLifetime _applicationLifetime;
    private readonly IConfigurationService _configurationService;
    private readonly IDiscoveryService _discoveryService;
    private readonly IDownloadService _downloadService;
    private readonly IKeyringService _keyringService;
    private readonly INotificationService _notificationService;
    private readonly IThumbnailService _thumbnailService;
    private readonly ITranslationService _translationService;
    private readonly Dictionary<int, DiscoveryContext> _discoveryContextMap;

    public Dictionary<MediaFileType, string> PreviousAudioFormatIds => _configurationService.PreviousAudioFormatIds;
    public bool PreviousExportDescription => false;
    public bool PreviousExportM3U => _configurationService.PreviousExportM3U;
    public bool PreviousNumberTitles => _configurationService.PreviousNumberTitles;
    public bool PreviousReverseDownloadOrder => _configurationService.PreviousReverseDownloadOrder;
    public string PreviousSaveFolder => _configurationService.PreviousSaveFolder;
    public bool FastDownload => _configurationService.FastDownload;
    public bool AutoUseKeyringCredentials => _configurationService.AutoUseKeyringCredentials;
    public Func<string, Task<bool>>? ConfirmDuplicateDownloadAsync { get; set; }
    public bool PreviousSplitChapters => _configurationService.PreviousSplitChapters;
    public Dictionary<MediaFileType, string> PreviousVideoFormatIds => _configurationService.PreviousVideoFormatIds;

    public AddDownloadDialogController(ILogger<AddDownloadDialogController> logger, IHostApplicationLifetime applicationLifetime, IConfigurationService configurationService, IDiscoveryService discoveryService, IDownloadService downloadService, IKeyringService keyringService, INotificationService notificationService, IThumbnailService thumbnailService, ITranslationService translationService)
    {
        _logger = logger;
        _applicationLifetime = applicationLifetime;
        _configurationService = configurationService;
        _discoveryService = discoveryService;
        _downloadService = downloadService;
        _keyringService = keyringService;
        _notificationService = notificationService;
        _thumbnailService = thumbnailService;
        _translationService = translationService;
        _discoveryContextMap = new Dictionary<int, DiscoveryContext>();
    }


    public bool PreviousDownloadImmediatelyAsAudio
    {
        get => _configurationService.PreviousDownloadImmediatelyAsAudio;

        set => _configurationService.PreviousDownloadImmediatelyAsAudio = value;
    }

    public bool PreviousDownloadImmediatelyAsVideo
    {
        get => _configurationService.PreviousDownloadImmediatelyAsVideo;

        set => _configurationService.PreviousDownloadImmediatelyAsVideo = value;
    }

    public async Task<Credential?> FindMatchingCredentialAsync(Uri url)
    {
        if (url.IsFile || !_configurationService.AutoUseKeyringCredentials)
        {
            return null;
        }
        var credentials = await _keyringService.GetAllCredentialAsync();
        return CredentialMatcher.FindBestMatch(credentials, url);
    }

    public async Task AddFastDownloadsAsync(Uri url, Credential? credential, string? selectedSaveFolder = null, bool allowAutoCredential = true)
    {
        // Snapshot the destination before background discovery. Do not overwrite
        // the quality and file type remembered by the normal configuration dialog.
        var hasSelectedSaveFolder = !string.IsNullOrEmpty(selectedSaveFolder);
        var saveFolder = hasSelectedSaveFolder ? selectedSaveFolder! : _configurationService.PreviousSaveFolder;
        var cancellationToken = _applicationLifetime.ApplicationStopping;
        var acquiredSlot = false;
        _notificationService.Send(new AppNotification(_translationService._("Preparing downloads in the background"), NotificationSeverity.Information));
        try
        {
            // Bound background extraction processes and retained playlist data.
            await s_fastDownloadSlots.WaitAsync(cancellationToken);
            acquiredSlot = true;
            if (credential is null && allowAutoCredential && !url.IsFile && _configurationService.AutoUseKeyringCredentials)
            {
                credential = await FindMatchingCredentialAsync(url);
            }
            var result = url.IsFile
                ? await _discoveryService.GetForBatchFileAsync(url.LocalPath, credential, cancellationToken, allowAutoCredential)
                : await _discoveryService.GetForUrlAsync(url, credential, cancellationToken);
            if (result.Media.Count == 0)
            {
                _notificationService.Send(new AppNotification(_translationService._("No media was found at the provided URL"), NotificationSeverity.Warning));
                return;
            }
            var options = new List<DownloadOptions>(result.Media.Count);
            for (var i = 0; i < result.Media.Count; i++)
            {
                cancellationToken.ThrowIfCancellationRequested();
                var media = result.Media[i];
                var folder = hasSelectedSaveFolder || string.IsNullOrEmpty(media.SuggestedSaveFolder) ? saveFolder : media.SuggestedSaveFolder;
                if (result.IsPlaylist)
                {
                    folder = Path.Combine(folder, result.Title.SanitizeForFilename(_configurationService.LimitCharacters));
                }
                var baseFileType = media.Type == MediaType.Audio ? MediaFileType.Audio : MediaFileType.MP4;
                var avoidOpus = OperatingSystem.IsWindows() && media.Url.Host.Contains("youtube") && _configurationService.PreferredAudioCodec == AudioCodec.Any && baseFileType != MediaFileType.WEBM;
                var audioPlan = MediaLanguageResolver.ResolveAudioPlan(
                    media.Formats,
                    Format.BestAudio,
                    baseFileType,
                    _configurationService.PreferredAudioLanguage,
                    _configurationService.KeepOriginalAudioWithPreferred,
                    avoidOpus);
                var subtitles = new List<SubtitleLanguage>(media.Subtitles.Where(x => _configurationService.PreviousSubtitleLanguages.Contains(x)));
                foreach (var preferredSubtitle in MediaLanguageResolver.ResolvePreferredSubtitles(media.Subtitles, _configurationService.PreferredSubtitleLanguage, _configurationService.IncludeAutoGeneratedSubtitles))
                {
                    if (!subtitles.Contains(preferredSubtitle))
                    {
                        subtitles.Add(preferredSubtitle);
                    }
                }
                options.Add(new DownloadOptions(media.Url)
                {
                    Credential = media.Credential ?? credential,
                    SaveFolder = folder,
                    SaveFilename = $"{(result.IsPlaylist ? $"{i + 1} - " : string.Empty)}{media.Title.SanitizeForFilename(_configurationService.LimitCharacters)}",
                    FileType = audioPlan.EffectiveFileType,
                    PlaylistPosition = media.PlaylistPosition,
                    RequiresPlaylistItems = media.RequiresPlaylistItems,
                    VideoFormat = media.Type == MediaType.Audio ? Format.NoneVideo : Format.BestVideo,
                    AudioFormat = audioPlan.PrimaryAudio ?? Format.BestAudio,
                    SecondaryAudioFormat = audioPlan.SecondaryAudio,
                    UseBestQuality = true,
                    SubtitleLanguages = subtitles,
                    SplitChapters = _configurationService.PreviousSplitChapters,
                    ExportDescription = false
                });
            }
            cancellationToken.ThrowIfCancellationRequested();
            if (!await _downloadService.AddWithDuplicateCheckAsync(options, false, ConfirmDuplicatesAsync))
            {
                return;
            }
            if (hasSelectedSaveFolder)
            {
                using var transaction = await _configurationService.CreateTransactionAsync();
                _configurationService.PreviousSaveFolder = saveFolder;
                await transaction.CommitAsync();
            }
        }
        catch (OperationCanceledException) when (cancellationToken.IsCancellationRequested)
        {
            // Application shutdown cancels pending extraction without an error.
        }
        catch (Exception e)
        {
            _logger.LogError(e, "An error occurred while preparing fast downloads");
            _notificationService.Send(new AppNotification(_translationService._("An error occurred while preparing fast downloads"), NotificationSeverity.Error)
            {
                Action = "error",
                ActionParam = e.ToString()
            });
        }
        finally
        {
            if (acquiredSlot)
            {
                s_fastDownloadSlots.Release();
            }
        }
    }

    public async Task AddPlaylistDownloadsAsync(DiscoveryContext context, IReadOnlyList<MediaSelectionItem> items, string saveFolder, SelectionItem<MediaFileType> selectedFileType, SelectionItem<VideoResolution> selectedVideoResoltuion, SelectionItem<double> selectedAudioBitrate, bool reverseDownloadOrder, bool numberTitles, IEnumerable<SelectionItem<SubtitleLanguage>> selectedSubtitleLanguages, bool exportM3U, bool splitChapters, bool exportDescription, bool excludeFromHistory, SelectionItem<PostProcessorArgument?> selectedPostProcessorArgument)
    {
        var hasSuggestedSaveFolder = false;
        var hasVideo = false;
        foreach (var media in context.Media)
        {
            if (!string.IsNullOrEmpty(media.SuggestedSaveFolder))
            {
                hasSuggestedSaveFolder = true;
            }
            if (media.Type == MediaType.Video)
            {
                hasVideo = true;
            }
            if (hasSuggestedSaveFolder && hasVideo)
            {
                break;
            }
        }
        var m3uFile = new M3UFile(context.Title, hasSuggestedSaveFolder ? PathType.Absolute : PathType.Relative);
        var selectedSubtitles = new List<SubtitleLanguage>();
        foreach (var selectedSubtitleLanguage in selectedSubtitleLanguages)
        {
            selectedSubtitles.Add(selectedSubtitleLanguage.Value);
        }
        var options = new List<DownloadOptions>(items.Count);
        var titleNumber = 1;
        for (var i = reverseDownloadOrder ? items.Count - 1 : 0; reverseDownloadOrder ? i >= 0 : i < items.Count; i += reverseDownloadOrder ? -1 : 1)
        {
            var item = items[i];
            if (item.Value < 0 || item.Value >= context.Media.Count)
            {
                return;
            }
            var media = context.Media[item.Value];
            var filteredSubtitles = new List<SubtitleLanguage>(selectedSubtitles.Count);
            foreach (var selectedSubtitle in selectedSubtitles)
            {
                if (media.Subtitles.Contains(selectedSubtitle))
                {
                    filteredSubtitles.Add(selectedSubtitle);
                }
            }
            var baseFileType = selectedFileType.Value.IsVideo && media.Type == MediaType.Audio ? _configurationService.PreviousAudioOnlyFileType : selectedFileType.Value;
            var avoidOpus = OperatingSystem.IsWindows() && media.Url.Host.Contains("youtube") && _configurationService.PreferredAudioCodec == AudioCodec.Any && baseFileType != MediaFileType.WEBM;
            var audioPlan = selectedAudioBitrate.Value == double.MaxValue
                ? MediaLanguageResolver.ResolveAudioPlan(
                    media.Formats,
                    Format.BestAudio,
                    baseFileType,
                    _configurationService.PreferredAudioLanguage,
                    _configurationService.KeepOriginalAudioWithPreferred,
                    avoidOpus)
                : new AudioLanguageResolution(null, null, baseFileType, false);
            options.Add(new DownloadOptions(media.Url)
            {
                Credential = media.Credential ?? context.Credential,
                SaveFilename = $"{(numberTitles ? $"{titleNumber++} - " : string.Empty)}{(string.IsNullOrEmpty(item.Filename) ? media.Title : item.Filename.SanitizeForFilename(_configurationService.LimitCharacters))}",
                SaveFolder = Path.Combine(!string.IsNullOrEmpty(media.SuggestedSaveFolder) ? media.SuggestedSaveFolder : saveFolder, context.Title.SanitizeForFilename(_configurationService.LimitCharacters)),
                FileType = audioPlan.EffectiveFileType,
                PlaylistPosition = media.PlaylistPosition,
                RequiresPlaylistItems = media.RequiresPlaylistItems,
                VideoResolution = selectedVideoResoltuion.Value,
                AudioFormat = audioPlan.PrimaryAudio != Format.BestAudio ? audioPlan.PrimaryAudio : null,
                SecondaryAudioFormat = audioPlan.SecondaryAudio,
                AudioBitrate = audioPlan.PrimaryAudio is not null && audioPlan.PrimaryAudio != Format.BestAudio ? null : selectedAudioBitrate.Value,
                SubtitleLanguages = filteredSubtitles,
                SplitChapters = splitChapters,
                ExportDescription = exportDescription,
                PostProcessorArgument = selectedPostProcessorArgument.Value,
                TimeFrame = TimeFrame.TryParse(item.StartTime, item.EndTime, media.TimeFrame.Duration, out var timeFrame) && timeFrame != media.TimeFrame ? timeFrame : null
            });
        }
        using var transaction = await _configurationService.CreateTransactionAsync();
        m3uFile.Add(options);
        _configurationService.PreviousSaveFolder = saveFolder;
        if (hasVideo)
        {
            _configurationService.PreviousFullFileType = selectedFileType.Value;
            if (selectedFileType.Value.IsVideo)
            {
                _configurationService.PreviousVideoOnlyFileType = selectedFileType.Value;
            }
            else if (selectedFileType.Value.IsAudio)
            {
                _configurationService.PreviousAudioOnlyFileType = selectedFileType.Value;
            }
        }
        else
        {
            _configurationService.PreviousAudioOnlyFileType = selectedFileType.Value;
        }
        _configurationService.PreviousVideoResolution = selectedVideoResoltuion.Value;
        _configurationService.PreviousAudioBitrate = selectedAudioBitrate.Value;
        _configurationService.PreviousExportM3U = exportM3U;
        _configurationService.PreviousReverseDownloadOrder = reverseDownloadOrder;
        _configurationService.PreviousNumberTitles = numberTitles;
        _configurationService.PreviousSplitChapters = splitChapters;
        _configurationService.PreviousPostProcessorArgumentName = selectedPostProcessorArgument.Value?.Name ?? string.Empty;
        _configurationService.PreviousSubtitleLanguages = selectedSubtitles;
        await transaction.CommitAsync();
        try
        {
            if (!await _downloadService.AddWithDuplicateCheckAsync(options, excludeFromHistory, ConfirmDuplicatesAsync))
            {
                return;
            }
            if (exportM3U)
            {
                await m3uFile.WriteAsync(Path.Combine(saveFolder, context.Title.SanitizeForFilename(_configurationService.LimitCharacters), $"{context.Title.SanitizeForFilename(_configurationService.LimitCharacters)}.m3u"));
            }
        }
        catch (Exception e)
        {
            _logger.LogError($"An error occurred while adding playlist downloads: {e}");
            _notificationService.Send(new AppNotification(_translationService._("An error occurred while adding playlist downloads"), NotificationSeverity.Error)
            {
                Action = "error",
                ActionParam = e.ToString()
            });
        }
        _discoveryContextMap.Remove(context.Id);
    }

    public async Task AddSingleDownloadAsync(DiscoveryContext context, string saveFilename, string saveFolder, SelectionItem<MediaFileType> selectedFileType, SelectionItem<Format> selectedVideoFormat, SelectionItem<Format> selectedAudioFormat, IEnumerable<SelectionItem<SubtitleLanguage>> selectedSubtitleLanguages, bool splitChapters, bool exportDescription, bool excludeFromHistory, SelectionItem<PostProcessorArgument?> selectedPostProcessorArgument, string startTime, string endTime)
    {
        var media = context.Media[0];
        var subtitleLanguages = new List<SubtitleLanguage>();
        foreach (var selectedSubtitleLanguage in selectedSubtitleLanguages)
        {
            subtitleLanguages.Add(selectedSubtitleLanguage.Value);
        }
        var avoidOpus = OperatingSystem.IsWindows() && media.Url.Host.Contains("youtube") && _configurationService.PreferredAudioCodec == AudioCodec.Any && selectedFileType.Value != MediaFileType.WEBM;
        var audioPlan = selectedAudioFormat.Value == Format.BestAudio
            ? MediaLanguageResolver.ResolveAudioPlan(
                media.Formats,
                selectedAudioFormat.Value,
                selectedFileType.Value,
                _configurationService.PreferredAudioLanguage,
                _configurationService.KeepOriginalAudioWithPreferred,
                avoidOpus)
            : new AudioLanguageResolution(selectedAudioFormat.Value, null, selectedFileType.Value, false);
        var options = new DownloadOptions(media.Url)
        {
            Credential = media.Credential ?? context.Credential,
            SaveFilename = string.IsNullOrEmpty(saveFilename) ? media.Title : saveFilename.SanitizeForFilename(_configurationService.LimitCharacters),
            SaveFolder = saveFolder,
            FileType = audioPlan.EffectiveFileType,
            PlaylistPosition = media.PlaylistPosition,
            RequiresPlaylistItems = media.RequiresPlaylistItems,
            VideoFormat = selectedVideoFormat.Value,
            AudioFormat = audioPlan.PrimaryAudio ?? selectedAudioFormat.Value,
            SecondaryAudioFormat = audioPlan.SecondaryAudio,
            SubtitleLanguages = subtitleLanguages,
            SplitChapters = splitChapters,
            ExportDescription = exportDescription,
            PostProcessorArgument = selectedPostProcessorArgument.Value,
            TimeFrame = TimeFrame.TryParse(startTime, endTime, media.TimeFrame.Duration, out var timeFrame) && timeFrame != media.TimeFrame ? timeFrame : null
        };
        using var transaction = await _configurationService.CreateTransactionAsync();
        _configurationService.PreviousSaveFolder = options.SaveFolder;
        if (media.Type == MediaType.Video)
        {
            _configurationService.PreviousFullFileType = selectedFileType.Value;
            if (selectedFileType.Value.IsVideo)
            {
                _configurationService.PreviousVideoOnlyFileType = selectedFileType.Value;
            }
            else if (selectedFileType.Value.IsAudio)
            {
                _configurationService.PreviousAudioOnlyFileType = selectedFileType.Value;
            }
        }
        else
        {
            _configurationService.PreviousAudioOnlyFileType = selectedFileType.Value;
        }
        if (media.Formats.HasFormats(MediaType.Video))
        {
            var previous = _configurationService.PreviousVideoFormatIds;
            previous[selectedFileType.Value] = options.VideoFormat?.Id ?? _configurationService.PreviousVideoFormatIds[selectedFileType.Value];
            _configurationService.PreviousVideoFormatIds = previous;
        }
        if (media.Formats.HasFormats(MediaType.Audio))
        {
            var previous = _configurationService.PreviousAudioFormatIds;
            previous[selectedFileType.Value] = selectedAudioFormat.Value?.Id ?? _configurationService.PreviousAudioFormatIds[selectedFileType.Value];
            _configurationService.PreviousAudioFormatIds = previous;
        }
        _configurationService.PreviousSplitChapters = options.SplitChapters;
        _configurationService.PreviousPostProcessorArgumentName = options.PostProcessorArgument?.Name ?? string.Empty;
        _configurationService.PreviousSubtitleLanguages = options.SubtitleLanguages;
        await transaction.CommitAsync();
        try
        {
            await _downloadService.AddWithDuplicateCheckAsync(new[] { options }, excludeFromHistory, ConfirmDuplicatesAsync);
        }
        catch (Exception e)
        {
            _logger.LogError($"An error occurred while adding the single download: {e}");
            _notificationService.Send(new AppNotification(_translationService._("An error occurred while adding the single download"), NotificationSeverity.Error)
            {
                Action = "error",
                ActionParam = e.ToString()
            });
        }
        _discoveryContextMap.Remove(context.Id);
    }

    public async Task<DiscoveryContext?> DiscoverAsync(Uri url, Credential? credential, CancellationToken cancellationToken, bool allowAutoCredential = true)
    {
        try
        {
            if (credential is null && allowAutoCredential && !url.IsFile && _configurationService.AutoUseKeyringCredentials)
            {
                credential = await FindMatchingCredentialAsync(url);
            }
            var res = url.IsFile ? await _discoveryService.GetForBatchFileAsync(url.LocalPath, credential, cancellationToken, allowAutoCredential) : await _discoveryService.GetForUrlAsync(url, credential, cancellationToken);
            if (res.FailedUrls.Count > 0)
            {
                _notificationService.Send(new AppNotification(_translationService._("Some links could not be processed. Available media will still be shown."), NotificationSeverity.Warning)
                {
                    Action = "error",
                    ActionParam = string.Join(Environment.NewLine, res.FailedUrls)
                });
            }
            if (res.Media.Count == 0)
            {
                _logger.LogError($"No media was found: {url}");
                _notificationService.Send(new AppNotification(_translationService._("No media was found at the provided URL"), NotificationSeverity.Warning)
                {
                    Action = "error"
                });
                return null;
            }
            var context = new DiscoveryContext(res.Id, res.Url, res.Title, credential, res.Media);
            if (!res.IsPlaylist)
            {
                foreach (var format in res.Media[0].Formats)
                {
                    var formatSelectionItem = new SelectionItem<Format>(format, format.ToString(_translationService), false);
                    if (format.Type == MediaType.Audio)
                    {
                        context.AudioFormats.Add(formatSelectionItem);
                    }
                    else if (format.Type == MediaType.Video)
                    {
                        context.VideoFormats.Add(formatSelectionItem);
                    }
                }
            }
            else
            {
                var matched = false;
                var bitrates = new HashSet<double>();
                var resolutions = new HashSet<VideoResolution>();
                foreach (var media in res.Media)
                {
                    foreach (var format in media.Formats)
                    {
                        if (format.Bitrate.HasValue)
                        {
                            bitrates.Add(format.Bitrate.Value);
                        }
                        if (format.VideoResolution is not null)
                        {
                            resolutions.Add(format.VideoResolution);
                        }
                    }
                }
                foreach (var bitrate in bitrates)
                {
                    var shouldSelect = _configurationService.PreviousAudioBitrate == bitrate;
                    context.AudioBitrates.Add(new SelectionItem<double>(bitrate, $"{bitrate}k", shouldSelect));
                    matched |= shouldSelect;
                }
                context.AudioBitrates.Sort((a, b) => a.Value.CompareTo(b.Value));
                context.AudioBitrates.Insert(0, new SelectionItem<double>(-1.0, _translationService._("Worst"), _configurationService.PreviousAudioBitrate == -1.0));
                context.AudioBitrates.Insert(0, new SelectionItem<double>(double.MaxValue, _translationService._("Best"), !matched || _configurationService.PreviousAudioBitrate == double.MaxValue));
                matched = false;
                foreach (var resolution in resolutions)
                {
                    var shouldSelect = _configurationService.PreviousVideoResolution == resolution;
                    context.VideoResolutions.Add(new SelectionItem<VideoResolution>(resolution, resolution.ToString(_translationService), shouldSelect));
                    matched |= shouldSelect;
                }
                context.VideoResolutions.Sort((a, b) => a.Value.CompareTo(b.Value));
                context.VideoResolutions.Insert(0, new SelectionItem<VideoResolution>(VideoResolution.Worst, VideoResolution.Worst.ToString(_translationService), _configurationService.PreviousVideoResolution == VideoResolution.Worst));
                context.VideoResolutions.Insert(0, new SelectionItem<VideoResolution>(VideoResolution.Best, VideoResolution.Best.ToString(_translationService), !matched || _configurationService.PreviousVideoResolution == VideoResolution.Best));
            }
            var hasVideo = false;
            foreach (var media in res.Media)
            {
                if (media.Type == MediaType.Video)
                {
                    hasVideo = true;
                    break;
                }
            }
            var previousFileType = (!hasVideo || _configurationService.PreviousDownloadImmediatelyAsAudio) ? _configurationService.PreviousAudioOnlyFileType : (_configurationService.PreviousDownloadImmediatelyAsVideo ? _configurationService.PreviousVideoOnlyFileType : _configurationService.PreviousFullFileType);
            context.FileTypes.EnsureCapacity(hasVideo ? 13 : 7);
            if (hasVideo)
            {
                context.FileTypes.Add(new SelectionItem<MediaFileType>(MediaFileType.Video, _translationService._("Video (Generic)"), previousFileType == MediaFileType.Video));
                context.FileTypes.Add(new SelectionItem<MediaFileType>(MediaFileType.MP4, _translationService._("MP4 (Video)"), previousFileType == MediaFileType.MP4));
                context.FileTypes.Add(new SelectionItem<MediaFileType>(MediaFileType.WEBM, _translationService._("WEBM (Video)"), previousFileType == MediaFileType.WEBM));
                context.FileTypes.Add(new SelectionItem<MediaFileType>(MediaFileType.MKV, _translationService._("MKV (Video)"), previousFileType == MediaFileType.MKV));
                context.FileTypes.Add(new SelectionItem<MediaFileType>(MediaFileType.MOV, _translationService._("MOV (Video)"), previousFileType == MediaFileType.MOV));
                context.FileTypes.Add(new SelectionItem<MediaFileType>(MediaFileType.AVI, _translationService._("AVI (Video)"), previousFileType == MediaFileType.AVI));
            }
            context.FileTypes.Add(new SelectionItem<MediaFileType>(MediaFileType.Audio, _translationService._("Audio (Generic)"), previousFileType == MediaFileType.Audio));
            context.FileTypes.Add(new SelectionItem<MediaFileType>(MediaFileType.MP3, _translationService._("MP3 (Audio)"), previousFileType == MediaFileType.MP3));
            context.FileTypes.Add(new SelectionItem<MediaFileType>(MediaFileType.M4A, _translationService._("M4A (Audio)"), previousFileType == MediaFileType.M4A));
            context.FileTypes.Add(new SelectionItem<MediaFileType>(MediaFileType.OPUS, _translationService._("OPUS (Audio)"), previousFileType == MediaFileType.OPUS));
            context.FileTypes.Add(new SelectionItem<MediaFileType>(MediaFileType.FLAC, _translationService._("FLAC (Audio)"), previousFileType == MediaFileType.FLAC));
            context.FileTypes.Add(new SelectionItem<MediaFileType>(MediaFileType.WAV, _translationService._("WAV (Audio)"), previousFileType == MediaFileType.WAV));
            context.FileTypes.Add(new SelectionItem<MediaFileType>(MediaFileType.OGG, _translationService._("OGG (Audio)"), previousFileType == MediaFileType.OGG));
            var subtitles = new HashSet<SubtitleLanguage>();
            foreach (var media in res.Media)
            {
                foreach (var subtitle in media.Subtitles)
                {
                    subtitles.Add(subtitle);
                }
            }
            var preferredSubtitles = new HashSet<SubtitleLanguage>();
            foreach (var media in res.Media)
            {
                foreach (var subtitle in MediaLanguageResolver.ResolvePreferredSubtitles(media.Subtitles, _configurationService.PreferredSubtitleLanguage, _configurationService.IncludeAutoGeneratedSubtitles))
                {
                    preferredSubtitles.Add(subtitle);
                }
            }
            foreach (var subtitle in subtitles)
            {
                context.SubtitleLanguages.Add(new SelectionItem<SubtitleLanguage>(subtitle, subtitle.ToString(_translationService), _configurationService.PreviousSubtitleLanguages.Contains(subtitle) || preferredSubtitles.Contains(subtitle)));
            }
            context.SubtitleLanguages.Sort((a, b) => a.Value.CompareTo(b.Value));
            context.Items.EnsureCapacity(res.Media.Count);
            for (var i = 0; i < res.Media.Count; i++)
            {
                var media = res.Media[i];
                context.Items.Add(new MediaSelectionItem(i, media, _translationService));
            }
            _discoveryContextMap[res.Id] = context;
            return context;
        }
        catch (TaskCanceledException)
        {
            return null;
        }
        catch (Exception e)
        {
            if (e is not YtdlpException)
            {
                _logger.LogError($"An error occurred while discovering media ({url}): {e}");
            }
            _notificationService.Send(new AppNotification(_translationService._("An error occurred while discovering media"), NotificationSeverity.Error)
            {
                Action = "error",
                ActionParam = e.ToString()
            });
            return null;
        }
    }

    private Task<bool> ConfirmDuplicatesAsync(IReadOnlyList<DuplicateDownload> duplicates)
    {
        var lines = new List<string>();
        foreach (var duplicate in duplicates.Take(8))
        {
            lines.Add(duplicate.Reason switch
            {
                DuplicateDownloadReason.Active => _translationService._("This link is already downloading or waiting to download."),
                DuplicateDownloadReason.Saved => _translationService._("This link was downloaded before and its file still exists."),
                _ => _translationService._("This link appears more than once in this request.")
            });
            lines.Add($"\u2066{duplicate.Url}\u2069");
            if (duplicate.Path is not null)
            {
                lines.Add($"\u2066{duplicate.Path}\u2069");
            }
            lines.Add(string.Empty);
        }
        if (duplicates.Count > 8)
        {
            lines.Add(_translationService._("There are more duplicate links in this request."));
        }
        lines.Add(_translationService._("Do you want to download again?"));
        // Never silently approve a duplicate if no view handles confirmation.
        return ConfirmDuplicateDownloadAsync?.Invoke(string.Join(Environment.NewLine, lines)) ?? Task.FromResult(false);
    }

    public async Task<IReadOnlyList<SelectionItem<Credential?>>> GetAvailableCredentialsAsync()
    {
        var credentials = await _keyringService.GetAllCredentialAsync();
        var res = new List<SelectionItem<Credential?>>(credentials.Count + 1)
        {
            new SelectionItem<Credential?>(null, _translationService._("Use manual credential"), true)
        };
        foreach (var credential in credentials)
        {
            res.Add(new SelectionItem<Credential?>(credential, credential.Name, false));
        }
        return res;
    }

    public IReadOnlyList<SelectionItem<PostProcessorArgument?>> GetAvailablePostProcessorArguments()
    {
        var res = new List<SelectionItem<PostProcessorArgument?>>(_configurationService.PostprocessingArguments.Count + 1);
        var hasSelected = false;
        foreach (var argument in _configurationService.PostprocessingArguments)
        {
            var shouldSelect = _configurationService.PreviousPostProcessorArgumentName == argument.Name;
            hasSelected |= shouldSelect;
            res.Add(new SelectionItem<PostProcessorArgument?>(argument, argument.Name, shouldSelect));
        }
        res.Insert(0, new SelectionItem<PostProcessorArgument?>(null, _translationService._("None"), !hasSelected));
        return res;
    }

    public bool GetShouldShowDownloadImmediatelyTeach()
    {
        if (!_configurationService.PreviousDownloadImmediatelyAsVideo && !_configurationService.PreviousDownloadImmediatelyAsAudio && !_shownTeachTypeFlag.HasFlag(AddDownloadTeachType.DownloadImmediately))
        {
            _shownTeachTypeFlag |= AddDownloadTeachType.DownloadImmediately;
            return true;
        }
        return false;
    }

    public bool GetShouldShowFileTypeTeach(DiscoveryContext context, SelectionItem<MediaFileType> selectedFileType)
    {
        var previousFileType = context.Media.Any(m => m.Type == MediaType.Video) ? _configurationService.PreviousFullFileType : _configurationService.PreviousAudioOnlyFileType;
        if (!previousFileType.IsGeneric && selectedFileType.Value.IsGeneric && !_shownTeachTypeFlag.HasFlag(AddDownloadTeachType.FileType))
        {
            _shownTeachTypeFlag |= AddDownloadTeachType.FileType;
            return true;
        }
        return false;
    }

    public bool GetShouldShowNumberTitlesTeach()
    {
        if (!_configurationService.PreviousNumberTitles && !_shownTeachTypeFlag.HasFlag(AddDownloadTeachType.NumberTitles))
        {
            _shownTeachTypeFlag |= AddDownloadTeachType.NumberTitles;
            return true;
        }
        return false;
    }

    public Task<byte[]> GetThumbnailImageBytesAsync(DiscoveryContext context) => _thumbnailService.GetImageBytesAsync(context.Media[0].Url);

    public Task<MemoryStream> GetThumbnailImageStreamAsync(DiscoveryContext context) => _thumbnailService.GetImageStreamAsync(context.Media[0].Url);
}
