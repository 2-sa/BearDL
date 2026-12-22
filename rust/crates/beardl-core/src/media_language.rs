use crate::models::{FormatOption, MediaFileType, SubtitleLanguage};

pub const LANGUAGE_CODES: &[(&str, &str)] = &[
    ("ar", "Arabic"),
    ("en", "English"),
    ("fr", "French"),
    ("es", "Spanish"),
    ("de", "German"),
    ("tr", "Turkish"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("ru", "Russian"),
    ("zh", "Chinese"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioLanguagePlan {
    pub primary_audio_format_id: Option<String>,
    pub secondary_audio_format_id: Option<String>,
    pub effective_file_type: MediaFileType,
    pub use_audio_multistreams: bool,
}

pub fn matches_language_code(candidate: &str, target: &str) -> bool {
    let c = candidate.trim();
    let t = target.trim();
    if c.is_empty() || t.is_empty() {
        return false;
    }
    if c.eq_ignore_ascii_case(t) {
        return true;
    }
    let c_lower = c.to_ascii_lowercase();
    let t_lower = t.to_ascii_lowercase();
    c_lower.starts_with(&format!("{t_lower}-")) || c_lower.starts_with(&format!("{t_lower}_"))
}

pub fn build_original_bestaudio_fallback_selector(avoid_opus: bool) -> &'static str {
    if avoid_opus {
        "(bestaudio[format_note*=original][acodec!=opus]/bestaudio[format_note!*=dubbed][acodec!=opus]/bestaudio[acodec!=opus]/bestaudio)"
    } else {
        "(bestaudio[format_note*=original]/bestaudio[format_note!*=dubbed]/bestaudio)"
    }
}

fn is_audio_description(f: &FormatOption) -> bool {
    let id_lower = f.format_id.to_ascii_lowercase();
    if id_lower.contains("audiodesc") {
        return true;
    }
    f.format_note.as_deref().is_some_and(|n| {
        let lower = n.to_ascii_lowercase();
        lower.contains("audio description") || lower.contains("audiodesc")
    })
}

fn is_dubbed(f: &FormatOption) -> bool {
    f.format_note
        .as_deref()
        .is_some_and(|n| n.to_ascii_lowercase().contains("dubbed"))
        || f.language_preference.is_some_and(|p| p < 0)
}

fn is_explicit_original(f: &FormatOption) -> bool {
    f.format_note
        .as_deref()
        .is_some_and(|n| n.to_ascii_lowercase().contains("original"))
        || (!is_dubbed(f) && f.language_preference.is_some_and(|p| p > 0))
}

fn is_opus(f: &FormatOption) -> bool {
    f.ext.eq_ignore_ascii_case("opus")
        || f.acodec
            .as_deref()
            .is_some_and(|c| c.to_ascii_lowercase().contains("opus"))
}

fn pick_best<'a>(candidates: &[&'a FormatOption], avoid_opus: bool) -> Option<&'a FormatOption> {
    if candidates.is_empty() {
        return None;
    }
    let non_opus: Vec<&FormatOption> = if avoid_opus {
        candidates.iter().copied().filter(|f| !is_opus(f)).collect()
    } else {
        Vec::new()
    };
    let pool: &[&FormatOption] = if !non_opus.is_empty() {
        &non_opus
    } else {
        candidates
    };
    pool.iter().copied().max_by(|a, b| {
        a.language_preference
            .unwrap_or(0)
            .cmp(&b.language_preference.unwrap_or(0))
            .then_with(|| {
                a.tbr_kbps
                    .unwrap_or(0.0)
                    .total_cmp(&b.tbr_kbps.unwrap_or(0.0))
            })
            .then_with(|| a.filesize_bytes.unwrap_or(0).cmp(&b.filesize_bytes.unwrap_or(0)))
    })
}

fn select_original<'a>(
    candidates: &[&'a FormatOption],
    avoid_opus: bool,
) -> Option<&'a FormatOption> {
    let explicit: Vec<&FormatOption> = candidates
        .iter()
        .copied()
        .filter(|f| is_explicit_original(f))
        .collect();
    if !explicit.is_empty() {
        return pick_best(&explicit, avoid_opus);
    }
    let non_dubbed: Vec<&FormatOption> = candidates
        .iter()
        .copied()
        .filter(|f| !is_dubbed(f))
        .collect();
    if !non_dubbed.is_empty() {
        return pick_best(&non_dubbed, avoid_opus);
    }
    pick_best(candidates, avoid_opus)
}

fn select_preferred<'a>(
    candidates: &[&'a FormatOption],
    preferred_code: &str,
    avoid_opus: bool,
) -> Option<&'a FormatOption> {
    let matching: Vec<&FormatOption> = candidates
        .iter()
        .copied()
        .filter(|f| {
            f.language
                .as_deref()
                .is_some_and(|l| matches_language_code(l, preferred_code))
        })
        .collect();
    if matching.is_empty() {
        return None;
    }
    let exact: Vec<&FormatOption> = matching
        .iter()
        .copied()
        .filter(|f| {
            f.language
                .as_deref()
                .is_some_and(|l| l.trim().eq_ignore_ascii_case(preferred_code))
        })
        .collect();
    if !exact.is_empty() {
        return pick_best(&exact, avoid_opus);
    }
    pick_best(&matching, avoid_opus)
}

pub fn resolve_audio_plan(
    formats: &[FormatOption],
    requested_file_type: MediaFileType,
    preferred_audio_language: &str,
    keep_original_with_preferred: bool,
    avoid_opus: bool,
) -> AudioLanguagePlan {
    let preferred = preferred_audio_language.trim();
    let audio_candidates: Vec<&FormatOption> = formats
        .iter()
        .filter(|f| {
            f.is_audio
                && !f.is_video
                && !f.format_id.trim().is_empty()
                && !is_audio_description(f)
        })
        .collect();

    let has_language_metadata = audio_candidates.iter().any(|f| {
        f.language.as_deref().is_some_and(|l| !l.trim().is_empty())
            || f.language_preference.is_some()
            || f.format_note.as_deref().is_some_and(|n| {
                let lower = n.to_ascii_lowercase();
                lower.contains("original") || lower.contains("dubbed")
            })
    });

    if !has_language_metadata {
        return AudioLanguagePlan {
            primary_audio_format_id: None,
            secondary_audio_format_id: None,
            effective_file_type: requested_file_type,
            use_audio_multistreams: false,
        };
    }

    let original_track = select_original(&audio_candidates, avoid_opus);
    let preferred_track = if !preferred.is_empty() {
        select_preferred(&audio_candidates, preferred, avoid_opus)
    } else {
        None
    };

    if requested_file_type.is_audio() {
        let chosen = preferred_track.or(original_track);
        return AudioLanguagePlan {
            primary_audio_format_id: chosen.map(|f| f.format_id.clone()),
            secondary_audio_format_id: None,
            effective_file_type: requested_file_type,
            use_audio_multistreams: false,
        };
    }

    if preferred.is_empty() {
        return AudioLanguagePlan {
            primary_audio_format_id: original_track.map(|f| f.format_id.clone()),
            secondary_audio_format_id: None,
            effective_file_type: requested_file_type,
            use_audio_multistreams: false,
        };
    }

    if keep_original_with_preferred {
        if let (Some(orig), Some(pref)) = (original_track, preferred_track)
            && orig.format_id != pref.format_id
        {
            let effective_file_type = if requested_file_type.is_video()
                && requested_file_type != MediaFileType::Mkv
                && requested_file_type != MediaFileType::Webm
            {
                MediaFileType::Mkv
            } else {
                requested_file_type
            };
            return AudioLanguagePlan {
                primary_audio_format_id: Some(orig.format_id.clone()),
                secondary_audio_format_id: Some(pref.format_id.clone()),
                effective_file_type,
                use_audio_multistreams: true,
            };
        }
        return AudioLanguagePlan {
            primary_audio_format_id: original_track
                .or(preferred_track)
                .map(|f| f.format_id.clone()),
            secondary_audio_format_id: None,
            effective_file_type: requested_file_type,
            use_audio_multistreams: false,
        };
    }

    AudioLanguagePlan {
        primary_audio_format_id: preferred_track
            .or(original_track)
            .map(|f| f.format_id.clone()),
        secondary_audio_format_id: None,
        effective_file_type: requested_file_type,
        use_audio_multistreams: false,
    }
}

fn score_subtitle_match(code: &str, preferred: &str) -> u8 {
    if code.eq_ignore_ascii_case(preferred) {
        0
    } else if code.eq_ignore_ascii_case(&format!("{preferred}-orig")) {
        1
    } else {
        2
    }
}

pub fn resolve_preferred_subtitles(
    available_subtitles: &[SubtitleLanguage],
    preferred_subtitle_language: &str,
    include_auto_generated: bool,
) -> Vec<SubtitleLanguage> {
    let preferred = preferred_subtitle_language.trim();
    if preferred.is_empty() || available_subtitles.is_empty() {
        return Vec::new();
    }

    let mut manual: Vec<&SubtitleLanguage> = available_subtitles
        .iter()
        .filter(|s| !s.is_auto_generated && matches_language_code(&s.code, preferred))
        .collect();
    if !manual.is_empty() {
        manual.sort_by(|a, b| {
            score_subtitle_match(&a.code, preferred)
                .cmp(&score_subtitle_match(&b.code, preferred))
                .then_with(|| a.code.to_ascii_lowercase().cmp(&b.code.to_ascii_lowercase()))
        });
        return vec![manual[0].clone()];
    }

    if !include_auto_generated {
        return Vec::new();
    }

    let mut auto_subs: Vec<&SubtitleLanguage> = available_subtitles
        .iter()
        .filter(|s| s.is_auto_generated && matches_language_code(&s.code, preferred))
        .collect();
    auto_subs.sort_by(|a, b| {
        score_subtitle_match(&a.code, preferred)
            .cmp(&score_subtitle_match(&b.code, preferred))
            .then_with(|| a.code.to_ascii_lowercase().cmp(&b.code.to_ascii_lowercase()))
    });
    auto_subs.into_iter().next().cloned().into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn audio_fmt(
        id: &str,
        lang: Option<&str>,
        note: Option<&str>,
        pref: Option<i32>,
        tbr: f32,
        acodec: &str,
    ) -> FormatOption {
        FormatOption {
            format_id: id.to_string(),
            ext: if acodec.contains("opus") {
                "webm".to_string()
            } else {
                "m4a".to_string()
            },
            resolution: None,
            width: None,
            height: None,
            fps: None,
            vcodec: None,
            acodec: Some(acodec.to_string()),
            language: lang.map(str::to_string),
            format_note: note.map(str::to_string),
            language_preference: pref,
            filesize_bytes: None,
            tbr_kbps: Some(tbr),
            is_video: false,
            is_audio: true,
        }
    }

    #[test]
    fn original_only_ignores_dubbed_track_and_keeps_mp4() {
        let formats = vec![
            audio_fmt("140-ar", Some("ar"), Some("Arabic dubbed"), Some(-1), 128.0, "mp4a"),
            audio_fmt("140-en", Some("en"), Some("English original"), Some(10), 128.0, "mp4a"),
        ];
        let plan = resolve_audio_plan(&formats, MediaFileType::Mp4, "", true, false);
        assert_eq!(plan.primary_audio_format_id.as_deref(), Some("140-en"));
        assert_eq!(plan.secondary_audio_format_id, None);
        assert_eq!(plan.effective_file_type, MediaFileType::Mp4);
        assert!(!plan.use_audio_multistreams);
    }

    #[test]
    fn dual_audio_promotes_mp4_to_mkv_with_original_first() {
        let formats = vec![
            audio_fmt("140-ar", Some("ar"), Some("Arabic dubbed"), Some(-1), 128.0, "mp4a"),
            audio_fmt("140-en", Some("en"), Some("English original"), Some(10), 128.0, "mp4a"),
        ];
        let plan = resolve_audio_plan(&formats, MediaFileType::Mp4, "ar", true, false);
        assert_eq!(plan.primary_audio_format_id.as_deref(), Some("140-en"));
        assert_eq!(plan.secondary_audio_format_id.as_deref(), Some("140-ar"));
        assert_eq!(plan.effective_file_type, MediaFileType::Mkv);
        assert!(plan.use_audio_multistreams);
    }

    #[test]
    fn video_already_in_preferred_language_stays_single_mp4() {
        let formats = vec![audio_fmt(
            "140-ar",
            Some("ar"),
            Some("Arabic original"),
            Some(10),
            128.0,
            "mp4a",
        )];
        let plan = resolve_audio_plan(&formats, MediaFileType::Mp4, "ar", true, false);
        assert_eq!(plan.primary_audio_format_id.as_deref(), Some("140-ar"));
        assert_eq!(plan.secondary_audio_format_id, None);
        assert_eq!(plan.effective_file_type, MediaFileType::Mp4);
        assert!(!plan.use_audio_multistreams);
    }

    #[test]
    fn no_dub_available_stays_single_mp4() {
        let formats = vec![audio_fmt(
            "140-en",
            Some("en"),
            Some("English original"),
            Some(10),
            128.0,
            "mp4a",
        )];
        let plan = resolve_audio_plan(&formats, MediaFileType::Mp4, "ar", true, false);
        assert_eq!(plan.primary_audio_format_id.as_deref(), Some("140-en"));
        assert_eq!(plan.secondary_audio_format_id, None);
        assert_eq!(plan.effective_file_type, MediaFileType::Mp4);
        assert!(!plan.use_audio_multistreams);
    }

    #[test]
    fn keep_original_disabled_selects_only_preferred_track() {
        let formats = vec![
            audio_fmt("140-ar", Some("ar"), Some("Arabic dubbed"), Some(-1), 128.0, "mp4a"),
            audio_fmt("140-en", Some("en"), Some("English original"), Some(10), 128.0, "mp4a"),
        ];
        let plan = resolve_audio_plan(&formats, MediaFileType::Mp4, "ar", false, false);
        assert_eq!(plan.primary_audio_format_id.as_deref(), Some("140-ar"));
        assert_eq!(plan.secondary_audio_format_id, None);
        assert_eq!(plan.effective_file_type, MediaFileType::Mp4);
        assert!(!plan.use_audio_multistreams);
    }

    #[test]
    fn audio_only_never_uses_dual_audio() {
        let formats = vec![
            audio_fmt("140-ar", Some("ar"), Some("Arabic dubbed"), Some(-1), 128.0, "mp4a"),
            audio_fmt("140-en", Some("en"), Some("English original"), Some(10), 128.0, "mp4a"),
        ];
        let plan = resolve_audio_plan(&formats, MediaFileType::Mp3, "ar", true, false);
        assert_eq!(plan.primary_audio_format_id.as_deref(), Some("140-ar"));
        assert_eq!(plan.secondary_audio_format_id, None);
        assert_eq!(plan.effective_file_type, MediaFileType::Mp3);
        assert!(!plan.use_audio_multistreams);
    }

    #[test]
    fn subtitle_resolution_prefers_manual_over_auto() {
        let subs = vec![
            SubtitleLanguage {
                code: "ar".to_string(),
                name: "Arabic (auto)".to_string(),
                is_auto_generated: true,
            },
            SubtitleLanguage {
                code: "ar-SA".to_string(),
                name: "Arabic".to_string(),
                is_auto_generated: false,
            },
        ];
        let picked = resolve_preferred_subtitles(&subs, "ar", true);
        assert_eq!(picked.len(), 1);
        assert_eq!(picked[0].code, "ar-SA");
        assert!(!picked[0].is_auto_generated);
    }
}
