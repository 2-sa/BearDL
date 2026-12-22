using Nickvision.Desktop.Application;
using Nickvision.Desktop.Globalization;
using Nickvision.Parabolic.Shared.Models;
using System;
using System.Collections.Generic;
using System.Linq;

namespace Nickvision.Parabolic.Shared.Helpers;

public readonly record struct AudioLanguageResolution(
    Format? PrimaryAudio,
    Format? SecondaryAudio,
    MediaFileType EffectiveFileType,
    bool UseAudioMultistreams
);

public static class MediaLanguageResolver
{
    public static readonly IReadOnlyList<(string Code, string Label)> SupportedLanguageCodes =
    [
        ("ar", "Arabic"),
        ("en", "English"),
        ("fr", "French"),
        ("es", "Spanish"),
        ("de", "German"),
        ("tr", "Turkish"),
        ("ja", "Japanese"),
        ("ko", "Korean"),
        ("ru", "Russian"),
        ("zh", "Chinese")
    ];

    public static List<SelectionItem<string>> BuildAudioLanguageSelectionItems(ITranslationService translationService, string selectedCode)
    {
        var items = new List<SelectionItem<string>>(SupportedLanguageCodes.Count + 1)
        {
            new(string.Empty, translationService._("Original Only"), string.IsNullOrEmpty(selectedCode))
        };
        foreach (var (code, label) in SupportedLanguageCodes)
        {
            items.Add(new SelectionItem<string>(code, translationService._(label), string.Equals(selectedCode, code, StringComparison.OrdinalIgnoreCase)));
        }
        return items;
    }

    public static List<SelectionItem<string>> BuildSubtitleLanguageSelectionItems(ITranslationService translationService, string selectedCode)
    {
        var items = new List<SelectionItem<string>>(SupportedLanguageCodes.Count + 1)
        {
            new(string.Empty, translationService._("None"), string.IsNullOrEmpty(selectedCode))
        };
        foreach (var (code, label) in SupportedLanguageCodes)
        {
            items.Add(new SelectionItem<string>(code, translationService._(label), string.Equals(selectedCode, code, StringComparison.OrdinalIgnoreCase)));
        }
        return items;
    }

    public static AudioLanguageResolution ResolveAudioPlan(
        IReadOnlyList<Format> formats,
        Format? requestedAudioFormat,
        MediaFileType requestedFileType,
        string? preferredAudioLanguage,
        bool keepOriginalWithPreferred,
        bool avoidOpus)
    {
        if (requestedAudioFormat == Format.NoneAudio || requestedAudioFormat == Format.WorstAudio)
        {
            return new AudioLanguageResolution(requestedAudioFormat, null, requestedFileType, false);
        }
        if (requestedAudioFormat is not null && requestedAudioFormat != Format.BestAudio)
        {
            return new AudioLanguageResolution(requestedAudioFormat, null, requestedFileType, false);
        }

        var normalizedPreferred = (preferredAudioLanguage ?? string.Empty).Trim();
        var audioCandidates = formats
            .Where(f => f.Type == MediaType.Audio
                && f != Format.BestAudio
                && f != Format.WorstAudio
                && f != Format.NoneAudio
                && !string.IsNullOrEmpty(f.Id)
                && !f.HasAudioDescription)
            .ToList();

        var hasLanguageMetadata = audioCandidates.Any(f =>
            !string.IsNullOrEmpty(f.AudioLanguage)
            || f.LanguagePreference.HasValue
            || f.FormatNote.Contains("original", StringComparison.OrdinalIgnoreCase)
            || f.FormatNote.Contains("dubbed", StringComparison.OrdinalIgnoreCase));

        if (!hasLanguageMetadata)
        {
            return new AudioLanguageResolution(requestedAudioFormat ?? Format.BestAudio, null, requestedFileType, false);
        }

        var originalTrack = SelectOriginalTrack(audioCandidates, avoidOpus);
        var preferredTrack = !string.IsNullOrEmpty(normalizedPreferred)
            ? SelectPreferredLanguageTrack(audioCandidates, normalizedPreferred, avoidOpus)
            : null;

        if (requestedFileType.IsAudio)
        {
            var chosen = preferredTrack ?? originalTrack ?? requestedAudioFormat ?? Format.BestAudio;
            return new AudioLanguageResolution(chosen, null, requestedFileType, false);
        }

        if (string.IsNullOrEmpty(normalizedPreferred))
        {
            return new AudioLanguageResolution(originalTrack ?? requestedAudioFormat ?? Format.BestAudio, null, requestedFileType, false);
        }

        if (keepOriginalWithPreferred)
        {
            if (originalTrack is not null && preferredTrack is not null && !string.Equals(originalTrack.Id, preferredTrack.Id, StringComparison.Ordinal))
            {
                var effectiveFileType = requestedFileType.IsVideo && requestedFileType != MediaFileType.MKV && requestedFileType != MediaFileType.WEBM
                    ? MediaFileType.MKV
                    : requestedFileType;
                return new AudioLanguageResolution(originalTrack, preferredTrack, effectiveFileType, true);
            }
            return new AudioLanguageResolution(originalTrack ?? preferredTrack ?? requestedAudioFormat ?? Format.BestAudio, null, requestedFileType, false);
        }

        return new AudioLanguageResolution(preferredTrack ?? originalTrack ?? requestedAudioFormat ?? Format.BestAudio, null, requestedFileType, false);
    }

    public static List<SubtitleLanguage> ResolvePreferredSubtitles(
        IReadOnlyList<SubtitleLanguage> availableSubtitles,
        string? preferredSubtitleLanguage,
        bool includeAutoGenerated)
    {
        var normalizedPreferred = (preferredSubtitleLanguage ?? string.Empty).Trim();
        if (string.IsNullOrEmpty(normalizedPreferred) || availableSubtitles.Count == 0)
        {
            return [];
        }

        var matches = availableSubtitles
            .Where(s => MatchesLanguageCode(s.Language, normalizedPreferred))
            .ToList();

        if (matches.Count == 0)
        {
            return [];
        }

        var manualMatches = matches
            .Where(s => !s.IsAutoGenerated)
            .OrderBy(s => ScoreSubtitleMatch(s.Language, normalizedPreferred))
            .ThenBy(s => s.Language, StringComparer.OrdinalIgnoreCase)
            .ToList();

        if (manualMatches.Count > 0)
        {
            return [manualMatches[0]];
        }

        if (!includeAutoGenerated)
        {
            return [];
        }

        var autoMatches = matches
            .Where(s => s.IsAutoGenerated)
            .OrderBy(s => ScoreSubtitleMatch(s.Language, normalizedPreferred))
            .ThenBy(s => s.Language, StringComparer.OrdinalIgnoreCase)
            .ToList();

        return autoMatches.Count > 0 ? [autoMatches[0]] : [];
    }

    public static bool MatchesLanguageCode(string? candidate, string? target)
    {
        if (string.IsNullOrWhiteSpace(candidate) || string.IsNullOrWhiteSpace(target))
        {
            return false;
        }
        var c = candidate.Trim();
        var t = target.Trim();
        if (string.Equals(c, t, StringComparison.OrdinalIgnoreCase))
        {
            return true;
        }
        return c.StartsWith($"{t}-", StringComparison.OrdinalIgnoreCase)
            || c.StartsWith($"{t}_", StringComparison.OrdinalIgnoreCase);
    }

    public static string BuildOriginalBestAudioFallbackSelector(bool avoidOpus)
    {
        if (avoidOpus)
        {
            return "(bestaudio[format_note*=original][acodec!=opus]/bestaudio[format_note!*=dubbed][acodec!=opus]/bestaudio[acodec!=opus]/bestaudio)";
        }
        return "(bestaudio[format_note*=original]/bestaudio[format_note!*=dubbed]/bestaudio)";
    }

    private static bool IsDubbed(Format format)
    {
        return format.FormatNote.Contains("dubbed", StringComparison.OrdinalIgnoreCase)
            || (format.LanguagePreference.HasValue && format.LanguagePreference.Value < 0);
    }

    private static bool IsExplicitOriginal(Format format)
    {
        return format.FormatNote.Contains("original", StringComparison.OrdinalIgnoreCase)
            || (!IsDubbed(format) && format.LanguagePreference.HasValue && format.LanguagePreference.Value > 0);
    }

    private static Format? SelectOriginalTrack(List<Format> candidates, bool avoidOpus)
    {
        var explicitOriginal = candidates.Where(IsExplicitOriginal).ToList();
        if (explicitOriginal.Count > 0)
        {
            return PickBestFormat(explicitOriginal, avoidOpus);
        }

        var nonDubbed = candidates.Where(f => !IsDubbed(f)).ToList();
        if (nonDubbed.Count > 0)
        {
            return PickBestFormat(nonDubbed, avoidOpus);
        }

        return PickBestFormat(candidates, avoidOpus);
    }

    private static Format? SelectPreferredLanguageTrack(List<Format> candidates, string preferredCode, bool avoidOpus)
    {
        var matching = candidates.Where(f => MatchesLanguageCode(f.AudioLanguage, preferredCode)).ToList();
        if (matching.Count == 0)
        {
            return null;
        }
        var nonOriginalMatches = matching.Where(f => !IsExplicitOriginal(f)).ToList();
        var exactMatches = matching.Where(f => string.Equals(f.AudioLanguage?.Trim(), preferredCode, StringComparison.OrdinalIgnoreCase)).ToList();
        if (exactMatches.Count > 0)
        {
            return PickBestFormat(exactMatches, avoidOpus);
        }
        if (nonOriginalMatches.Count > 0 && matching.Count == nonOriginalMatches.Count)
        {
            return PickBestFormat(nonOriginalMatches, avoidOpus);
        }
        return PickBestFormat(matching, avoidOpus);
    }

    private static Format? PickBestFormat(List<Format> candidates, bool avoidOpus)
    {
        if (candidates.Count == 0)
        {
            return null;
        }
        IEnumerable<Format> pool = candidates;
        if (avoidOpus)
        {
            var nonOpus = candidates.Where(f => f.AudioCodec != AudioCodec.OPUS && !f.Extension.Equals("opus", StringComparison.OrdinalIgnoreCase)).ToList();
            if (nonOpus.Count > 0)
            {
                pool = nonOpus;
            }
        }
        return pool
            .OrderByDescending(f => f.LanguagePreference ?? 0)
            .ThenByDescending(f => f.Bitrate ?? 0.0)
            .ThenByDescending(f => f.Bytes)
            .FirstOrDefault();
    }

    private static int ScoreSubtitleMatch(string languageCode, string preferredCode)
    {
        if (string.Equals(languageCode, preferredCode, StringComparison.OrdinalIgnoreCase))
        {
            return 0;
        }
        if (string.Equals(languageCode, $"{preferredCode}-orig", StringComparison.OrdinalIgnoreCase))
        {
            return 1;
        }
        return 2;
    }
}
