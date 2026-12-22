use crate::app::BearDlApp;
use crate::i18n::{Strings, items_count_label, localize_core_error, media_file_type_label};
use crate::input::{TextKeyAction, apply_text_keystroke};
use crate::rtl;
use crate::theme::ThemePalette;
use crate::widgets;
use beardl_core::error::CoreError;
use beardl_core::keyring::{CredentialEntry, find_matching_credential};
use beardl_core::media_language::{resolve_audio_plan, resolve_preferred_subtitles};
use beardl_core::models::{
    AppSettings, CredentialPair, DiscoveryResult, DownloadRequest, Language, MediaFileType,
    MediaInfo, PlaylistInfo, QualityPreset, SubtitleLanguage, TimeFrame,
};
use gpui::{
    AnyElement, ClickEvent, Context, CursorStyle, FocusHandle, FontWeight, Image,
    InteractiveElement, IntoElement, KeyDownEvent, Keystroke, MouseButton, ObjectFit,
    ParentElement, Pixels, SharedString, Size, StatefulInteractiveElement, Styled, StyledImage,
    Window, div, img, prelude::FluentBuilder, px, rgb,
};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QualityChoice {
    pub label: String,
    pub preset: QualityPreset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UrlKeyOutcome {
    Ignored,
    Changed,
    Submit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AddStage {
    #[default]
    UrlInput,
    Discovering,
    SingleConfig,
    PlaylistConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SingleConfigTab {
    #[default]
    General,
    Subtitles,
    Advanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaylistConfigTab {
    #[default]
    General,
    Items,
    Subtitles,
    Advanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AddInputField {
    #[default]
    Url,
    SaveFilename,
    SubtitleSearch,
    StartTime,
    EndTime,
    ManualUsername,
    ManualPassword,
    PlaylistItemFilename(usize),
    PlaylistItemStart(usize),
    PlaylistItemEnd(usize),
}

pub fn format_duration(secs: u64) -> String {
    if secs >= 3600 {
        let hours = secs / 3600;
        let minutes = (secs % 3600) / 60;
        let seconds = secs % 60;
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    } else {
        let minutes = secs / 60;
        let seconds = secs % 60;
        format!("{minutes:02}:{seconds:02}")
    }
}

pub fn build_quality_choices(info: &MediaInfo, strings: &Strings) -> Vec<QualityChoice> {
    let mut choices = vec![QualityChoice {
        label: strings.best_video_quality.to_string(),
        preset: QualityPreset::BestVideo,
    }];

    let mut seen: HashSet<(Option<u32>, String)> = HashSet::new();
    let mut video_count = 0usize;

    for format in &info.formats {
        if !format.is_video {
            continue;
        }
        if !seen.insert((format.height, format.ext.clone())) {
            continue;
        }
        let label = format.display_label();
        choices.push(QualityChoice {
            label: label.clone(),
            preset: QualityPreset::VideoFormat {
                format_id: format.format_id.clone(),
                has_audio: format.is_audio,
                label,
            },
        });
        video_count += 1;
        if video_count >= 6 {
            break;
        }
    }

    choices.push(QualityChoice {
        label: format!("{} (MP3)", strings.audio_only),
        preset: QualityPreset::AudioOnly {
            format_id: None,
            ext: "mp3".to_string(),
        },
    });
    choices.push(QualityChoice {
        label: format!("{} (M4A)", strings.audio_only),
        preset: QualityPreset::AudioOnly {
            format_id: None,
            ext: "m4a".to_string(),
        },
    });

    choices
}

pub fn build_video_choices(info: &MediaInfo, strings: &Strings) -> Vec<QualityChoice> {
    let mut choices = vec![QualityChoice {
        label: strings.quality_best.to_string(),
        preset: QualityPreset::BestVideo,
    }];

    let mut seen: HashSet<(Option<u32>, String, Option<u32>)> = HashSet::new();
    let mut count = 0usize;
    for format in &info.formats {
        if !format.is_video {
            continue;
        }
        let fps_key = format.fps.map(|f| f.round() as u32);
        if !seen.insert((format.height, format.ext.clone(), fps_key)) {
            continue;
        }
        let label = format.display_label();
        choices.push(QualityChoice {
            label: label.clone(),
            preset: QualityPreset::VideoFormat {
                format_id: format.format_id.clone(),
                has_audio: format.is_audio,
                label,
            },
        });
        count += 1;
        if count >= 12 {
            break;
        }
    }

    if info.has_video_formats {
        choices.push(QualityChoice {
            label: strings.quality_worst.to_string(),
            preset: QualityPreset::SuggestedVideoResolution {
                height: None,
                worst: true,
                audio_bitrate_kbps: None,
                worst_audio: false,
            },
        });
    }

    choices
}

pub fn build_audio_choices(info: &MediaInfo, strings: &Strings) -> Vec<QualityChoice> {
    let mut choices = vec![QualityChoice {
        label: strings.quality_best.to_string(),
        preset: QualityPreset::AudioOnly {
            format_id: None,
            ext: String::new(),
        },
    }];

    let mut seen: HashSet<(Option<u32>, String)> = HashSet::new();
    let mut count = 0usize;
    for format in &info.formats {
        if !format.is_audio || format.is_video {
            continue;
        }
        let tbr_key = format.tbr_kbps.map(|t| t.round() as u32);
        if !seen.insert((tbr_key, format.ext.clone())) {
            continue;
        }
        choices.push(QualityChoice {
            label: format.display_label(),
            preset: QualityPreset::AudioOnly {
                format_id: Some(format.format_id.clone()),
                ext: format.ext.clone(),
            },
        });
        count += 1;
        if count >= 12 {
            break;
        }
    }

    choices.push(QualityChoice {
        label: strings.quality_worst.to_string(),
        preset: QualityPreset::SuggestedVideoResolution {
            height: None,
            worst: false,
            audio_bitrate_kbps: None,
            worst_audio: true,
        },
    });

    choices
}

pub fn filter_subtitles<'a>(
    subtitles: &'a [SubtitleLanguage],
    query: &str,
) -> Vec<&'a SubtitleLanguage> {
    let trimmed = query.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return subtitles.iter().collect();
    }
    subtitles
        .iter()
        .filter(|sub| {
            sub.name.to_ascii_lowercase().contains(&trimmed)
                || sub.code.to_ascii_lowercase().contains(&trimmed)
        })
        .collect()
}

pub fn apply_url_keystroke(
    url_input: &mut String,
    discovery_error: &mut Option<CoreError>,
    is_discovering: bool,
    keystroke: &Keystroke,
    pasted: Option<&str>,
) -> UrlKeyOutcome {
    match apply_text_keystroke(url_input, keystroke, pasted, !is_discovering) {
        TextKeyAction::Submit => UrlKeyOutcome::Submit,
        TextKeyAction::Cleared => {
            *discovery_error = None;
            UrlKeyOutcome::Changed
        }
        TextKeyAction::Changed => {
            if pasted.is_some() {
                *discovery_error = None;
            }
            UrlKeyOutcome::Changed
        }
        TextKeyAction::Ignored => UrlKeyOutcome::Ignored,
    }
}

pub struct AddDownloadState {
    pub is_open: bool,
    pub url_input: String,
    pub url_focus: FocusHandle,
    pub input_focus: FocusHandle,
    pub caret_visible: bool,
    pub is_discovering: bool,
    pub discovery_error: Option<CoreError>,
    pub discovered: Option<MediaInfo>,
    pub quality_choices: Vec<QualityChoice>,
    pub selected_quality_ix: usize,

    pub stage: AddStage,
    pub single_tab: SingleConfigTab,
    pub playlist_tab: PlaylistConfigTab,
    pub active_field: AddInputField,

    pub playlist: Option<PlaylistInfo>,
    pub selected_playlist_items: Vec<bool>,
    pub playlist_filenames: Vec<String>,
    pub playlist_original_filenames: Vec<String>,
    pub playlist_start_times: Vec<String>,
    pub playlist_end_times: Vec<String>,
    pub playlist_reverse_order: bool,
    pub playlist_number_titles: bool,
    pub playlist_export_m3u: bool,
    pub playlist_resolution_height: Option<u32>,
    pub playlist_worst_resolution: bool,
    pub playlist_audio_bitrate_kbps: Option<u32>,
    pub playlist_worst_audio: bool,

    pub file_type: MediaFileType,
    pub video_choices: Vec<QualityChoice>,
    pub selected_video_ix: usize,
    pub audio_choices: Vec<QualityChoice>,
    pub selected_audio_ix: usize,
    pub custom_filename: String,
    pub original_filename: String,
    pub save_folder: PathBuf,
    pub subtitle_search: String,
    pub selected_subtitles: Vec<String>,
    pub split_chapters: bool,
    pub export_description: bool,
    pub exclude_from_history: bool,
    pub selected_pp_arg_name: Option<String>,
    pub start_time: String,
    pub end_time: String,
    pub timeframe_error: bool,

    pub use_authentication: bool,
    pub auth_user_override: bool,
    pub selected_credential_id: Option<String>,
    pub manual_username: String,
    pub manual_password: String,
    pub download_immediately_video: bool,
    pub download_immediately_audio: bool,
    pub batch_items: Vec<DiscoveryResult>,

    pub available_credentials: Vec<CredentialEntry>,
    pub thumbnail_image: Option<Arc<Image>>,
    pub expanded_playlist_item_timeframe: Option<usize>,
}

impl AddDownloadState {
    pub fn new(cx: &mut Context<BearDlApp>) -> Self {
        Self::with_focus_handles(cx.focus_handle(), cx.focus_handle())
    }

    fn with_focus_handles(url_focus: FocusHandle, input_focus: FocusHandle) -> Self {
        Self {
            is_open: false,
            url_input: String::new(),
            url_focus,
            input_focus,
            caret_visible: true,
            is_discovering: false,
            discovery_error: None,
            discovered: None,
            quality_choices: Vec::new(),
            selected_quality_ix: 0,

            stage: AddStage::UrlInput,
            single_tab: SingleConfigTab::General,
            playlist_tab: PlaylistConfigTab::General,
            active_field: AddInputField::Url,

            playlist: None,
            selected_playlist_items: Vec::new(),
            playlist_filenames: Vec::new(),
            playlist_original_filenames: Vec::new(),
            playlist_start_times: Vec::new(),
            playlist_end_times: Vec::new(),
            playlist_reverse_order: false,
            playlist_number_titles: false,
            playlist_export_m3u: false,
            playlist_resolution_height: None,
            playlist_worst_resolution: false,
            playlist_audio_bitrate_kbps: None,
            playlist_worst_audio: false,

            file_type: MediaFileType::Mp4,
            video_choices: Vec::new(),
            selected_video_ix: 0,
            audio_choices: Vec::new(),
            selected_audio_ix: 0,
            custom_filename: String::new(),
            original_filename: String::new(),
            save_folder: PathBuf::new(),
            subtitle_search: String::new(),
            selected_subtitles: Vec::new(),
            split_chapters: false,
            // CRITICAL: export_description MUST ALWAYS start false and never load from settings.
            export_description: false,
            exclude_from_history: false,
            selected_pp_arg_name: None,
            start_time: String::new(),
            end_time: String::new(),
            timeframe_error: false,

            use_authentication: false,
            auth_user_override: false,
            selected_credential_id: None,
            manual_username: String::new(),
            manual_password: String::new(),
            download_immediately_video: false,
            download_immediately_audio: false,
            batch_items: Vec::new(),

            available_credentials: Vec::new(),
            thumbnail_image: None,
            expanded_playlist_item_timeframe: None,
        }
    }

    pub fn selected_preset(&self) -> QualityPreset {
        self.quality_choices
            .get(self.selected_quality_ix)
            .map(|choice| choice.preset.clone())
            .unwrap_or(QualityPreset::BestVideo)
    }

    pub fn reset_for_open(&mut self, settings: &AppSettings, initial_url: Option<String>) {
        self.stage = AddStage::UrlInput;
        self.single_tab = SingleConfigTab::General;
        self.playlist_tab = PlaylistConfigTab::General;
        self.active_field = AddInputField::Url;

        self.url_input = initial_url.unwrap_or_default();
        self.is_discovering = false;
        self.discovery_error = None;
        self.discovered = None;
        self.playlist = None;
        self.batch_items.clear();

        self.quality_choices.clear();
        self.selected_quality_ix = 0;
        self.video_choices.clear();
        self.selected_video_ix = 0;
        self.audio_choices.clear();
        self.selected_audio_ix = 0;

        self.custom_filename.clear();
        self.original_filename.clear();

        self.selected_playlist_items.clear();
        self.playlist_filenames.clear();
        self.playlist_original_filenames.clear();
        self.playlist_start_times.clear();
        self.playlist_end_times.clear();
        self.expanded_playlist_item_timeframe = None;

        self.subtitle_search.clear();
        self.selected_subtitles.clear();

        let prev = &settings.previous_download;
        self.save_folder = prev
            .save_folder
            .clone()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| settings.download_dir.clone());
        self.file_type = prev.file_type;
        self.split_chapters = prev.split_chapters;
        self.exclude_from_history = prev.exclude_from_history;
        self.playlist_reverse_order = prev.reverse_download_order;
        self.playlist_number_titles = prev.number_titles;
        self.playlist_export_m3u = prev.export_m3u;

        // Mutually exclusive fast download toggles; disabled when fast_download setting is active.
        if settings.fast_download {
            self.download_immediately_video = false;
            self.download_immediately_audio = false;
        } else {
            self.download_immediately_video = prev.download_immediately_as_video;
            self.download_immediately_audio =
                prev.download_immediately_as_audio && !prev.download_immediately_as_video;
        }

        // CRITICAL: export_description MUST ALWAYS reset to false, never loaded from AppSettings.
        self.export_description = false;

        self.selected_pp_arg_name = None;
        self.playlist_resolution_height = None;
        self.playlist_worst_resolution = false;
        self.playlist_audio_bitrate_kbps = None;
        self.playlist_worst_audio = false;
        self.start_time.clear();
        self.end_time.clear();
        self.timeframe_error = false;

        self.use_authentication = false;
        self.auth_user_override = false;
        self.selected_credential_id = None;
        self.manual_username.clear();
        self.manual_password.clear();
        self.thumbnail_image = None;
        self.sync_auto_credential(settings.auto_use_keyring_credentials);
    }

    pub fn sync_auto_credential(&mut self, auto_use: bool) {
        if !auto_use || self.auth_user_override {
            return;
        }
        if let Some(entry) =
            find_matching_credential(&self.available_credentials, &self.url_input)
        {
            self.use_authentication = true;
            self.selected_credential_id = Some(entry.id.clone());
        } else {
            self.selected_credential_id = None;
            self.use_authentication = false;
        }
    }

    pub fn apply_discovery_result(
        &mut self,
        result: DiscoveryResult,
        settings: &AppSettings,
        strings: &Strings,
    ) {
        self.is_discovering = false;
        self.discovery_error = None;
        self.export_description = false;
        self.subtitle_search.clear();
        self.selected_subtitles.clear();
        self.start_time.clear();
        self.end_time.clear();
        self.timeframe_error = false;
        self.thumbnail_image = None;
        self.expanded_playlist_item_timeframe = None;
        self.playlist_resolution_height = None;
        self.playlist_worst_resolution = false;
        self.playlist_audio_bitrate_kbps = None;
        self.playlist_worst_audio = false;

        if self.save_folder.as_os_str().is_empty() {
            self.save_folder = settings
                .previous_download
                .save_folder
                .clone()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| settings.download_dir.clone());
        }

        match result {
            DiscoveryResult::Single(info) => {
                let info = *info;
                self.playlist = None;
                self.selected_playlist_items.clear();
                self.playlist_filenames.clear();
                self.playlist_original_filenames.clear();
                self.playlist_start_times.clear();
                self.playlist_end_times.clear();

                if let Some(ref suggested_dir) = info.suggested_save_folder
                    && !suggested_dir.as_os_str().is_empty()
                {
                    self.save_folder = suggested_dir.clone();
                }

                self.quality_choices = build_quality_choices(&info, strings);
                self.selected_quality_ix = 0;
                self.video_choices = build_video_choices(&info, strings);
                self.selected_video_ix = 0;
                self.audio_choices = build_audio_choices(&info, strings);
                self.selected_audio_ix = 0;

                self.custom_filename = info.title.clone();
                self.original_filename = info.title.clone();

                for sub in resolve_preferred_subtitles(
                    &info.subtitles,
                    &settings.preferred_subtitle_language,
                    settings.include_auto_generated_subtitles,
                ) {
                    if !self.selected_subtitles.iter().any(|c| c == &sub.code) {
                        self.selected_subtitles.push(sub.code);
                    }
                }

                if !info.has_video_formats && info.has_audio_formats && !self.file_type.is_audio() {
                    self.file_type = MediaFileType::Mp3;
                }

                self.discovered = Some(info);
                self.stage = AddStage::SingleConfig;
                self.single_tab = SingleConfigTab::General;
                self.export_description = false;
            }
            DiscoveryResult::Playlist(pl) => {
                self.discovered = None;
                self.quality_choices.clear();
                self.selected_quality_ix = 0;
                self.video_choices.clear();
                self.selected_video_ix = 0;
                self.audio_choices.clear();
                self.selected_audio_ix = 0;
                self.custom_filename.clear();
                self.original_filename.clear();

                let count = pl.items.len();
                self.selected_playlist_items = vec![true; count];
                let names: Vec<String> = pl.items.iter().map(|item| item.title.clone()).collect();
                self.playlist_filenames = names.clone();
                self.playlist_original_filenames = names;
                self.playlist_start_times = vec![String::new(); count];
                self.playlist_end_times = vec![String::new(); count];

                for item in &pl.items {
                    for sub in resolve_preferred_subtitles(
                        &item.subtitles,
                        &settings.preferred_subtitle_language,
                        settings.include_auto_generated_subtitles,
                    ) {
                        if !self.selected_subtitles.iter().any(|c| c == &sub.code) {
                            self.selected_subtitles.push(sub.code);
                        }
                    }
                }

                self.playlist = Some(pl);
                self.stage = AddStage::PlaylistConfig;
                self.playlist_tab = PlaylistConfigTab::General;
                self.export_description = false;
            }
        }
    }

    pub fn toggle_download_immediately_video(&mut self) {
        self.download_immediately_video = !self.download_immediately_video;
        if self.download_immediately_video {
            self.download_immediately_audio = false;
        }
    }

    pub fn toggle_download_immediately_audio(&mut self) {
        self.download_immediately_audio = !self.download_immediately_audio;
        if self.download_immediately_audio {
            self.download_immediately_video = false;
        }
    }

    pub fn validate_single_timeframe(&mut self) -> bool {
        let start = self.start_time.trim();
        let end = self.end_time.trim();
        if start.is_empty() && end.is_empty() {
            self.timeframe_error = false;
            return true;
        }
        let duration = self.discovered.as_ref().and_then(|d| d.duration_secs);
        let valid = TimeFrame::parse(start, end, duration).is_some();
        self.timeframe_error = !valid;
        valid
    }

    pub fn item_timeframe_invalid(&self, ix: usize) -> bool {
        let Some(pl) = &self.playlist else {
            return false;
        };
        let Some(item) = pl.items.get(ix) else {
            return false;
        };
        let start = self
            .playlist_start_times
            .get(ix)
            .map(|s| s.trim())
            .unwrap_or("");
        let end = self
            .playlist_end_times
            .get(ix)
            .map(|s| s.trim())
            .unwrap_or("");
        if start.is_empty() && end.is_empty() {
            return false;
        }
        TimeFrame::parse(start, end, item.duration_secs).is_none()
    }

    pub fn has_invalid_playlist_timeframe(&self) -> bool {
        let Some(pl) = &self.playlist else {
            return false;
        };
        for ix in 0..pl.items.len() {
            let selected = self.selected_playlist_items.get(ix).copied().unwrap_or(true);
            if selected && self.item_timeframe_invalid(ix) {
                return true;
            }
        }
        false
    }

    pub fn select_all_subtitles(&mut self, subtitles: &[SubtitleLanguage]) {
        for sub in filter_subtitles(subtitles, &self.subtitle_search) {
            if !self.selected_subtitles.iter().any(|c| c == &sub.code) {
                self.selected_subtitles.push(sub.code.clone());
            }
        }
    }

    pub fn deselect_all_subtitles(&mut self, subtitles: &[SubtitleLanguage]) {
        let filtered_codes: HashSet<&str> = filter_subtitles(subtitles, &self.subtitle_search)
            .into_iter()
            .map(|s| s.code.as_str())
            .collect();
        self.selected_subtitles
            .retain(|code| !filtered_codes.contains(code.as_str()));
    }

    pub fn toggle_subtitle(&mut self, code: &str) {
        if let Some(pos) = self.selected_subtitles.iter().position(|c| c == code) {
            self.selected_subtitles.remove(pos);
        } else {
            self.selected_subtitles.push(code.to_string());
        }
    }

    pub fn resolve_credential(&self, keyring_entries: &[CredentialEntry]) -> Option<CredentialPair> {
        if !self.use_authentication {
            return None;
        }
        if let Some(id) = &self.selected_credential_id {
            if let Some(entry) = keyring_entries.iter().find(|e| &e.id == id) {
                return Some(entry.to_pair());
            }
            if let Some(entry) = self.available_credentials.iter().find(|e| &e.id == id) {
                return Some(entry.to_pair());
            }
            return None;
        }
        let user = self.manual_username.trim();
        if user.is_empty() && self.manual_password.is_empty() {
            None
        } else {
            Some(CredentialPair {
                username: user.to_string(),
                password: self.manual_password.clone(),
            })
        }
    }

    fn effective_save_folder(&self, settings: &AppSettings) -> PathBuf {
        if !self.save_folder.as_os_str().is_empty() {
            self.save_folder.clone()
        } else {
            settings
                .previous_download
                .save_folder
                .clone()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| settings.download_dir.clone())
        }
    }

    fn resolved_single_quality(&self) -> QualityPreset {
        if self.file_type.is_audio() {
            let ext = self.file_type.ext_no_dot().to_string();
            return match self.audio_choices.get(self.selected_audio_ix) {
                Some(choice) => match &choice.preset {
                    QualityPreset::AudioOnly { format_id, .. } => QualityPreset::AudioOnly {
                        format_id: format_id.clone(),
                        ext,
                    },
                    other => other.clone(),
                },
                None => QualityPreset::AudioOnly {
                    format_id: None,
                    ext,
                },
            };
        }

        let video_preset = self
            .video_choices
            .get(self.selected_video_ix)
            .map(|c| c.preset.clone())
            .unwrap_or_else(|| self.selected_preset());
        let audio_preset = self
            .audio_choices
            .get(self.selected_audio_ix)
            .map(|c| c.preset.clone());

        let (audio_format_id, worst_audio) = match audio_preset {
            Some(QualityPreset::AudioOnly {
                format_id: Some(aid),
                ..
            }) => (Some(aid), false),
            Some(QualityPreset::SuggestedVideoResolution {
                worst_audio: true, ..
            }) => (None, true),
            _ => (None, false),
        };

        match video_preset {
            QualityPreset::VideoFormat {
                format_id,
                has_audio,
                label,
            } => {
                if !has_audio && (audio_format_id.is_some() || worst_audio) {
                    QualityPreset::VideoWithAudio {
                        video_format_id: Some(format_id),
                        audio_format_id,
                        worst_video: false,
                        worst_audio,
                        has_muxed_audio: false,
                        label,
                    }
                } else {
                    QualityPreset::VideoFormat {
                        format_id,
                        has_audio,
                        label,
                    }
                }
            }
            QualityPreset::BestVideo => {
                if audio_format_id.is_some() || worst_audio {
                    QualityPreset::VideoWithAudio {
                        video_format_id: None,
                        audio_format_id,
                        worst_video: false,
                        worst_audio,
                        has_muxed_audio: false,
                        label: String::new(),
                    }
                } else {
                    QualityPreset::BestVideo
                }
            }
            QualityPreset::SuggestedVideoResolution {
                height,
                worst,
                audio_bitrate_kbps,
                worst_audio: preset_worst_audio,
            } => {
                if audio_format_id.is_some() || (worst && worst_audio) {
                    QualityPreset::VideoWithAudio {
                        video_format_id: None,
                        audio_format_id,
                        worst_video: worst,
                        worst_audio,
                        has_muxed_audio: false,
                        label: String::new(),
                    }
                } else {
                    QualityPreset::SuggestedVideoResolution {
                        height,
                        worst,
                        audio_bitrate_kbps,
                        worst_audio: worst_audio || preset_worst_audio,
                    }
                }
            }
            QualityPreset::VideoWithAudio { .. } => video_preset,
            QualityPreset::AudioOnly { .. } => QualityPreset::BestVideo,
        }
    }

    pub fn build_submit_requests(
        &self,
        settings: &AppSettings,
        keyring_entries: &[CredentialEntry],
    ) -> Option<(
        Vec<DownloadRequest>,
        Option<(PathBuf, String, Vec<DownloadRequest>)>,
    )> {
        let save_dir = self.effective_save_folder(settings);
        let credential = self.resolve_credential(keyring_entries);
        let post_processor_arg = self.selected_pp_arg_name.as_ref().and_then(|name| {
            settings
                .post_processor_arguments
                .iter()
                .find(|arg| &arg.name == name)
                .cloned()
        });

        if let Some(pl) = &self.playlist {
            let mut selected: Vec<(usize, &MediaInfo)> = pl
                .items
                .iter()
                .enumerate()
                .filter(|(ix, _)| self.selected_playlist_items.get(*ix).copied().unwrap_or(true))
                .collect();
            if selected.is_empty() {
                return None;
            }
            if self.playlist_reverse_order {
                selected.reverse();
            }

            let selected_sub_set: HashSet<&str> =
                self.selected_subtitles.iter().map(String::as_str).collect();
            let mut shared_subs = Vec::new();
            let mut seen_subs = HashSet::new();
            for sub in &pl.subtitles {
                if selected_sub_set.contains(sub.code.as_str())
                    && seen_subs.insert(sub.code.clone())
                {
                    shared_subs.push(sub.clone());
                }
            }

            let quality = QualityPreset::SuggestedVideoResolution {
                height: if self.file_type.is_audio() || self.playlist_worst_resolution {
                    None
                } else {
                    self.playlist_resolution_height
                },
                worst: !self.file_type.is_audio() && self.playlist_worst_resolution,
                audio_bitrate_kbps: if self.playlist_worst_audio {
                    None
                } else {
                    self.playlist_audio_bitrate_kbps
                },
                worst_audio: self.playlist_worst_audio,
            };

            let mut requests = Vec::with_capacity(selected.len());
            for (order_ix, (orig_ix, item)) in selected.into_iter().enumerate() {
                let start = self
                    .playlist_start_times
                    .get(orig_ix)
                    .map(|s| s.trim())
                    .unwrap_or("");
                let end = self
                    .playlist_end_times
                    .get(orig_ix)
                    .map(|s| s.trim())
                    .unwrap_or("");
                let time_frame = if start.is_empty() && end.is_empty() {
                    None
                } else {
                    Some(TimeFrame::parse(start, end, item.duration_secs)?)
                };

                let base_name = self
                    .playlist_filenames
                    .get(orig_ix)
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(item.title.as_str());

                let final_name = if self.playlist_number_titles {
                    format!("{:02} - {base_name}", order_ix + 1)
                } else {
                    base_name.to_string()
                };

                let custom_filename = if self.playlist_number_titles || final_name != item.title {
                    Some(final_name.clone())
                } else {
                    None
                };

                let item_subs = if item.subtitles.is_empty() {
                    shared_subs.clone()
                } else {
                    let filtered: Vec<SubtitleLanguage> = item
                        .subtitles
                        .iter()
                        .filter(|s| selected_sub_set.contains(s.code.as_str()))
                        .cloned()
                        .collect();
                    if filtered.is_empty() {
                        shared_subs.clone()
                    } else {
                        filtered
                    }
                };

                let base_item_file_type = if !item.has_video_formats
                    && item.has_audio_formats
                    && self.file_type.is_video()
                {
                    MediaFileType::Mp3
                } else {
                    self.file_type
                };
                let is_youtube_item = item.url.to_ascii_lowercase().contains("youtube");
                let avoid_opus_item = cfg!(windows)
                    && is_youtube_item
                    && settings.preferred_audio_codec == beardl_core::models::AudioCodec::Any
                    && base_item_file_type != MediaFileType::Webm;
                let (item_file_type, item_quality, secondary_audio_format_id, use_audio_multistreams) =
                    if self.playlist_audio_bitrate_kbps.is_none() && !self.playlist_worst_audio {
                        let plan = resolve_audio_plan(
                            &item.formats,
                            base_item_file_type,
                            &settings.preferred_audio_language,
                            settings.keep_original_audio_with_preferred,
                            avoid_opus_item,
                        );
                        if self.playlist_resolution_height.is_some() {
                            (
                                plan.effective_file_type,
                                quality.clone(),
                                plan.secondary_audio_format_id,
                                plan.use_audio_multistreams,
                            )
                        } else if plan.use_audio_multistreams
                            && plan.primary_audio_format_id.is_some()
                        {
                            (
                                plan.effective_file_type,
                                QualityPreset::VideoWithAudio {
                                    video_format_id: None,
                                    audio_format_id: plan.primary_audio_format_id,
                                    worst_video: self.playlist_worst_resolution,
                                    worst_audio: false,
                                    has_muxed_audio: false,
                                    label: String::new(),
                                },
                                plan.secondary_audio_format_id,
                                true,
                            )
                        } else if let Some(primary) = plan.primary_audio_format_id {
                            let q = if plan.effective_file_type.is_audio() {
                                QualityPreset::AudioOnly {
                                    format_id: Some(primary),
                                    ext: plan.effective_file_type.ext_no_dot().to_string(),
                                }
                            } else {
                                QualityPreset::VideoWithAudio {
                                    video_format_id: None,
                                    audio_format_id: Some(primary),
                                    worst_video: self.playlist_worst_resolution,
                                    worst_audio: false,
                                    has_muxed_audio: false,
                                    label: String::new(),
                                }
                            };
                            (plan.effective_file_type, q, None, false)
                        } else {
                            (base_item_file_type, quality.clone(), None, false)
                        }
                    } else {
                        (base_item_file_type, quality.clone(), None, false)
                    };

                let item_save_dir = item
                    .suggested_save_folder
                    .clone()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or_else(|| save_dir.clone());

                let item_credential = credential.clone().or_else(|| {
                    if settings.auto_use_keyring_credentials && !self.auth_user_override {
                        find_matching_credential(keyring_entries, &item.url)
                            .map(CredentialEntry::to_pair)
                    } else {
                        None
                    }
                });

                requests.push(DownloadRequest {
                    url: item.url.clone(),
                    title: if self.playlist_number_titles {
                        final_name
                    } else {
                        item.title.clone()
                    },
                    save_dir: item_save_dir,
                    quality: item_quality,
                    file_type: item_file_type,
                    custom_filename,
                    playlist_position: Some(orig_ix + 1),
                    requires_playlist_items: item.url == pl.url,
                    subtitle_languages: item_subs,
                    split_chapters: self.split_chapters,
                    export_description: self.export_description,
                    exclude_from_history: self.exclude_from_history,
                    time_frame,
                    credential: item_credential,
                    post_processor_arg: post_processor_arg.clone(),
                    thumbnail_url: item.thumbnail_url.clone(),
                    duration_secs: item.duration_secs,
                    suggested_save_folder: item.suggested_save_folder.clone(),
                    suggested_filename: None,
                    use_best_quality: false,
                    secondary_audio_format_id,
                    use_audio_multistreams,
                });
            }

            let m3u_export = if self.playlist_export_m3u {
                Some((save_dir, pl.title.clone(), requests.clone()))
            } else {
                None
            };
            return Some((requests, m3u_export));
        }

        if let Some(info) = &self.discovered {
            let start = self.start_time.trim();
            let end = self.end_time.trim();
            let time_frame = if start.is_empty() && end.is_empty() {
                None
            } else {
                Some(TimeFrame::parse(start, end, info.duration_secs)?)
            };

            let trimmed_name = self.custom_filename.trim();
            let custom_filename = if trimmed_name.is_empty() || trimmed_name == info.title {
                None
            } else {
                Some(trimmed_name.to_string())
            };

            let selected_sub_set: HashSet<&str> =
                self.selected_subtitles.iter().map(String::as_str).collect();
            let subtitle_languages: Vec<SubtitleLanguage> = info
                .subtitles
                .iter()
                .filter(|s| selected_sub_set.contains(s.code.as_str()))
                .cloned()
                .collect();

            let item_save_dir = info
                .suggested_save_folder
                .clone()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(save_dir);

            let single_credential = credential.or_else(|| {
                if settings.auto_use_keyring_credentials && !self.auth_user_override {
                    find_matching_credential(keyring_entries, &info.url)
                        .map(CredentialEntry::to_pair)
                } else {
                    None
                }
            });

            let mut resolved_quality = self.resolved_single_quality();
            let mut effective_file_type = self.file_type;
            let mut secondary_audio_format_id = None;
            let mut use_audio_multistreams = false;
            let user_picked_manual_audio = matches!(
                self.audio_choices.get(self.selected_audio_ix).map(|c| &c.preset),
                Some(QualityPreset::AudioOnly { format_id: Some(_), .. })
                    | Some(QualityPreset::SuggestedVideoResolution { worst_audio: true, .. })
            );
            if !user_picked_manual_audio {
                let is_youtube = info.url.to_ascii_lowercase().contains("youtube");
                let avoid_opus = cfg!(windows)
                    && is_youtube
                    && settings.preferred_audio_codec == beardl_core::models::AudioCodec::Any
                    && self.file_type != MediaFileType::Webm;
                let plan = resolve_audio_plan(
                    &info.formats,
                    self.file_type,
                    &settings.preferred_audio_language,
                    settings.keep_original_audio_with_preferred,
                    avoid_opus,
                );
                if let Some(primary) = plan.primary_audio_format_id {
                    effective_file_type = plan.effective_file_type;
                    secondary_audio_format_id = plan.secondary_audio_format_id;
                    use_audio_multistreams = plan.use_audio_multistreams;
                    resolved_quality = match resolved_quality {
                        QualityPreset::AudioOnly { ext, .. } => QualityPreset::AudioOnly {
                            format_id: Some(primary),
                            ext,
                        },
                        QualityPreset::VideoWithAudio {
                            video_format_id,
                            worst_video,
                            label,
                            ..
                        } => QualityPreset::VideoWithAudio {
                            video_format_id,
                            audio_format_id: Some(primary),
                            worst_video,
                            worst_audio: false,
                            has_muxed_audio: false,
                            label,
                        },
                        QualityPreset::VideoFormat {
                            format_id,
                            has_audio: false,
                            label,
                        } => QualityPreset::VideoWithAudio {
                            video_format_id: Some(format_id),
                            audio_format_id: Some(primary),
                            worst_video: false,
                            worst_audio: false,
                            has_muxed_audio: false,
                            label,
                        },
                        other if effective_file_type.is_video() => QualityPreset::VideoWithAudio {
                            video_format_id: None,
                            audio_format_id: Some(primary),
                            worst_video: matches!(
                                other,
                                QualityPreset::SuggestedVideoResolution { worst: true, .. }
                            ),
                            worst_audio: false,
                            has_muxed_audio: false,
                            label: String::new(),
                        },
                        other => other,
                    };
                }
            }

            let req = DownloadRequest {
                url: info.url.clone(),
                title: info.title.clone(),
                save_dir: item_save_dir,
                quality: resolved_quality,
                file_type: effective_file_type,
                custom_filename,
                playlist_position: None,
                requires_playlist_items: false,
                subtitle_languages,
                split_chapters: self.split_chapters,
                export_description: self.export_description,
                exclude_from_history: self.exclude_from_history,
                time_frame,
                credential: single_credential,
                post_processor_arg,
                thumbnail_url: info.thumbnail_url.clone(),
                duration_secs: info.duration_secs,
                suggested_save_folder: info.suggested_save_folder.clone(),
                suggested_filename: None,
                use_best_quality: false,
                secondary_audio_format_id,
                use_audio_multistreams,
            };

            return Some((vec![req], None));
        }

        None
    }
}

fn effective_stage(state: &AddDownloadState) -> AddStage {
    if state.is_discovering || state.stage == AddStage::Discovering {
        AddStage::Discovering
    } else if state.stage == AddStage::PlaylistConfig && state.playlist.is_some() {
        AddStage::PlaylistConfig
    } else if state.stage == AddStage::SingleConfig && state.discovered.is_some() {
        AddStage::SingleConfig
    } else if state.stage == AddStage::UrlInput && state.discovered.is_some() {
        AddStage::SingleConfig
    } else if state.stage == AddStage::UrlInput && state.playlist.is_some() {
        AddStage::PlaylistConfig
    } else {
        AddStage::UrlInput
    }
}

fn sync_thumbnail_and_credentials(this: &mut BearDlApp, cx: &mut Context<BearDlApp>) {
    this.add_download.available_credentials = this.keyring_view.entries.clone();
    let thumb_url = this
        .add_download
        .discovered
        .as_ref()
        .and_then(|d| d.thumbnail_url.clone())
        .or_else(|| {
            this.add_download
                .playlist
                .as_ref()
                .and_then(|p| p.thumbnail_url.clone())
        });
    if let Some(url) = thumb_url {
        if let Some(cached) = this.thumbnail_cache_ui.get(&url) {
            this.add_download.thumbnail_image = Some(Arc::clone(cached));
        } else {
            this.request_thumbnail(url, cx);
        }
    }
}

fn handle_secondary_key_down(
    this: &mut BearDlApp,
    event: &KeyDownEvent,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) {
    if !this.add_download.input_focus.is_focused(window) {
        return;
    }
    let field = this.add_download.active_field;
    if field == AddInputField::Url {
        return;
    }

    let ks = &event.keystroke;
    let pasted = if ((ks.modifiers.control && !ks.modifiers.alt) || ks.modifiers.platform)
        && ks.key.eq_ignore_ascii_case("v")
    {
        cx.read_from_clipboard().and_then(|item| item.text())
    } else {
        None
    };

    let target: Option<&mut String> = match field {
        AddInputField::Url => None,
        AddInputField::SaveFilename => Some(&mut this.add_download.custom_filename),
        AddInputField::SubtitleSearch => Some(&mut this.add_download.subtitle_search),
        AddInputField::StartTime => Some(&mut this.add_download.start_time),
        AddInputField::EndTime => Some(&mut this.add_download.end_time),
        AddInputField::ManualUsername => Some(&mut this.add_download.manual_username),
        AddInputField::ManualPassword => Some(&mut this.add_download.manual_password),
        AddInputField::PlaylistItemFilename(ix) => this.add_download.playlist_filenames.get_mut(ix),
        AddInputField::PlaylistItemStart(ix) => this.add_download.playlist_start_times.get_mut(ix),
        AddInputField::PlaylistItemEnd(ix) => this.add_download.playlist_end_times.get_mut(ix),
    };

    let Some(buf) = target else {
        return;
    };

    match apply_text_keystroke(buf, ks, pasted.as_deref(), false) {
        TextKeyAction::Changed | TextKeyAction::Cleared => {
            if matches!(
                field,
                AddInputField::ManualUsername | AddInputField::ManualPassword
            ) {
                this.add_download.auth_user_override = true;
            }
            if matches!(field, AddInputField::StartTime | AddInputField::EndTime) {
                this.add_download.validate_single_timeframe();
            }
            cx.stop_propagation();
            cx.notify();
        }
        TextKeyAction::Submit | TextKeyAction::Ignored => {}
    }
}

fn render_text_input_box(
    id: impl Into<gpui::ElementId>,
    field: AddInputField,
    label: Option<&str>,
    value: &str,
    placeholder: &str,
    is_ltr: bool,
    is_secret: bool,
    has_error: bool,
    state: &AddDownloadState,
    is_rtl: bool,
    palette: ThemePalette,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let active = state.input_focus.is_focused(window) && state.active_field == field;
    let display_text = if is_secret && !value.is_empty() {
        "•".repeat(value.chars().count())
    } else {
        value.to_string()
    };

    let mut wrapper = rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_1());
    if let Some(lbl) = label {
        wrapper = wrapper.child(
            rtl::text_dir(
                is_rtl,
                div()
                    .w_full()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.muted),
            )
            .child(lbl.to_string()),
        );
    }

    let border_color = if has_error {
        palette.error
    } else if active {
        palette.accent
    } else {
        palette.border
    };

    wrapper.child(
        div()
            .id(id)
            .w_full()
            .min_h(px(34.))
            .px_3()
            .py_1p5()
            .rounded(px(8.))
            .bg(palette.input_bg)
            .border_1()
            .border_color(border_color)
            .flex()
            .items_center()
            .overflow_hidden()
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    this.add_download.active_field = field;
                    window.focus(&this.add_download.input_focus);
                    cx.notify();
                }),
            )
            .child(widgets::text_input_content(
                &display_text,
                placeholder,
                active,
                state.caret_visible,
                is_ltr,
                is_rtl,
                &palette,
            )),
    )
}

fn render_save_folder_row(
    id_prefix: &'static str,
    save_folder: &std::path::Path,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let folder_str = save_folder.to_string_lossy().into_owned();
    rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_1())
        .child(
            rtl::text_dir(
                is_rtl,
                div()
                    .w_full()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.muted),
            )
            .child(strings.save_folder),
        )
        .child(
            rtl::row_dir(is_rtl, div().w_full().flex().items_center().gap_2())
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .min_h(px(34.))
                        .px_3()
                        .py_1p5()
                        .rounded(px(8.))
                        .bg(palette.surface_alt)
                        .border_1()
                        .border_color(palette.border)
                        .flex()
                        .items_center()
                        .overflow_hidden()
                        .child(
                            rtl::ltr_chip(folder_str, palette.muted)
                                .text_xs()
                                .whitespace_nowrap()
                                .overflow_hidden(),
                        ),
                )
                .child(widgets::icon_button_glyph(
                    (id_prefix, 1usize),
                    widgets::icons::FOLDER,
                    15.0,
                    &palette,
                    true,
                    cx.listener(|this, _, _, cx| {
                        this.pick_save_folder_for_add(cx);
                    }),
                )),
        )
}

fn render_media_header(
    title: &str,
    url: &str,
    subtitle_meta: Option<String>,
    duration_secs: Option<u64>,
    thumbnail_url: Option<&str>,
    thumbnail_image: Option<&Arc<Image>>,
    fallback_glyph: &'static str,
    is_rtl: bool,
    palette: ThemePalette,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let thumb_url_owned = thumbnail_url.map(str::to_string);
    let thumb_box = div()
        .id("add-download-thumb-box")
        .w(px(96.))
        .h(px(54.))
        .rounded(px(8.))
        .bg(palette.thumbnail_bg)
        .border_1()
        .border_color(palette.border)
        .overflow_hidden()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .when(thumb_url_owned.is_some(), |el| {
            let url = thumb_url_owned.clone().unwrap_or_default();
            el.cursor_pointer().on_click(cx.listener(move |this, _, _, cx| {
                if let Some(cached) = this.thumbnail_cache_ui.get(&url) {
                    this.add_download.thumbnail_image = Some(Arc::clone(cached));
                    cx.notify();
                } else {
                    this.request_thumbnail(url.clone(), cx);
                }
            }))
        })
        .child(if let Some(image_arc) = thumbnail_image {
            img(Arc::clone(image_arc))
                .w(px(96.))
                .h(px(54.))
                .object_fit(ObjectFit::Cover)
                .into_any_element()
        } else {
            widgets::fluent_icon(fallback_glyph, 22.0, palette.muted).into_any_element()
        });

    let mut info_col = rtl::align_start(
        is_rtl,
        div().flex_1().min_w(px(0.)).flex().flex_col().gap_1(),
    )
    .child(
        rtl::text_dir(
            is_rtl,
            div()
                .w_full()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.text)
                .overflow_hidden(),
        )
        .child(title.to_string()),
    )
    .child(
        div()
            .w_full()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_xs()
            .child(rtl::ltr_chip(url.to_string(), palette.muted)),
    );

    if subtitle_meta.is_some() || duration_secs.is_some() {
        let mut meta_row = rtl::row_dir(
            is_rtl,
            div().w_full().flex().flex_wrap().items_center().gap_2(),
        );
        if let Some(meta) = subtitle_meta {
            meta_row = meta_row.child(
                rtl::text_dir(is_rtl, div().text_xs().text_color(palette.muted)).child(meta),
            );
        }
        if let Some(secs) = duration_secs {
            meta_row = meta_row.child(
                div()
                    .px_1p5()
                    .py(px(1.))
                    .rounded(px(4.))
                    .bg(palette.surface_alt)
                    .border_1()
                    .border_color(palette.border)
                    .text_xs()
                    .child(rtl::ltr_chip(format_duration(secs), palette.muted)),
            );
        }
        info_col = info_col.child(meta_row);
    }

    rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .flex()
            .items_center()
            .gap_3()
            .p_3()
            .rounded(px(10.))
            .bg(palette.card_bg)
            .border_1()
            .border_color(palette.border),
    )
    .child(thumb_box)
    .child(info_col)
}

#[allow(clippy::too_many_arguments)]
fn add_combo_card(
    id: &'static str,
    icon: &'static str,
    title: &'static str,
    selected_label: SharedString,
    items: Vec<widgets::ComboItem>,
    selected_idx: usize,
    open_dropdown: Option<&'static str>,
    min_w: f32,
    viewport: Size<Pixels>,
    is_rtl: bool,
    palette: &ThemePalette,
    cx: &mut Context<BearDlApp>,
) -> gpui::Div {
    widgets::settings_card_with_icon(
        Some(icon),
        title,
        None,
        is_rtl,
        palette,
        widgets::combo_box(
            id,
            selected_label,
            items,
            Some(selected_idx),
            open_dropdown == Some(id),
            is_rtl,
            true,
            min_w,
            viewport,
            palette,
            cx.listener(move |this, _, _, cx| this.toggle_dropdown(id, cx)),
            cx.listener(|this, _, _, cx| this.close_dropdown(cx)),
        ),
    )
}

#[allow(clippy::too_many_arguments)]
fn add_toggle_card(
    id: &'static str,
    icon: &'static str,
    title: &'static str,
    subtitle: Option<&str>,
    value: bool,
    is_rtl: bool,
    palette: &ThemePalette,
    cx: &mut Context<BearDlApp>,
    mutate: impl Fn(&mut AddDownloadState) + 'static,
) -> gpui::Div {
    widgets::settings_toggle_card_with_icon(
        id,
        Some(icon),
        title,
        subtitle,
        value,
        is_rtl,
        true,
        palette,
        cx.listener(move |this, _, _, cx| {
            mutate(&mut this.add_download);
            cx.notify();
        }),
    )
}

fn render_file_type_selector(
    selected: MediaFileType,
    open_dropdown: Option<&'static str>,
    viewport: Size<Pixels>,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let lang = if is_rtl { Language::Arabic } else { Language::English };
    let selected_idx = MediaFileType::ALL
        .iter()
        .position(|ft| *ft == selected)
        .unwrap_or(0);
    let items: Vec<widgets::ComboItem> = MediaFileType::ALL
        .iter()
        .copied()
        .map(|ft| {
            widgets::ComboItem::new(
                media_file_type_label(ft, lang),
                cx.listener(move |this, _, _, cx| {
                    this.add_download.file_type = ft;
                    sync_thumbnail_and_credentials(this, cx);
                    this.close_dropdown(cx);
                    cx.notify();
                }),
            )
        })
        .collect();

    rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_1p5())
        .child(add_combo_card(
            "add-download-file-type",
            widgets::icons::DOCUMENT,
            strings.file_type_label,
            media_file_type_label(selected, lang).into(),
            items,
            selected_idx,
            open_dropdown,
            190.0,
            viewport,
            is_rtl,
            &palette,
            cx,
        ))
        .when(selected.is_generic(), |col| {
            col.child(
                rtl::text_dir(
                    is_rtl,
                    div()
                        .w_full()
                        .text_xs()
                        .text_color(palette.status_warning_fg),
                )
                .child(strings.generic_type_note),
            )
        })
}

fn render_pp_arg_selector(
    selected_name: Option<&str>,
    settings: &AppSettings,
    open_dropdown: Option<&'static str>,
    viewport: Size<Pixels>,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let mut selected_idx = 0usize;
    let mut selected_label: SharedString = strings.quality_none.into();
    let mut items = vec![widgets::ComboItem::new(
        strings.quality_none,
        cx.listener(|this, _, _, cx| {
            this.add_download.selected_pp_arg_name = None;
            this.close_dropdown(cx);
            cx.notify();
        }),
    )];

    for (ix, arg) in settings.post_processor_arguments.iter().enumerate() {
        let name = arg.name.clone();
        if selected_name == Some(arg.name.as_str()) {
            selected_idx = ix + 1;
            selected_label = arg.name.clone().into();
        }
        items.push(widgets::ComboItem::new(
            arg.name.clone(),
            cx.listener(move |this, _, _, cx| {
                this.add_download.selected_pp_arg_name = Some(name.clone());
                this.close_dropdown(cx);
                cx.notify();
            }),
        ));
    }

    add_combo_card(
        "add-download-pp-arg",
        widgets::icons::CODE,
        strings.post_processor_arg_label,
        selected_label,
        items,
        selected_idx,
        open_dropdown,
        190.0,
        viewport,
        is_rtl,
        &palette,
        cx,
    )
}

fn render_checkbox_indicator(checked: bool, palette: &ThemePalette) -> impl IntoElement {
    div()
        .w(px(18.))
        .h(px(18.))
        .rounded(px(5.))
        .border_1()
        .border_color(if checked {
            palette.accent
        } else {
            palette.border
        })
        .bg(if checked {
            palette.accent
        } else {
            palette.input_bg
        })
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .when(checked, |el| {
            el.child(widgets::fluent_icon(
                widgets::icons::CHECKMARK,
                11.0,
                rgb(0xffffff),
            ))
        })
}

fn render_subtitles_tab(
    subtitles: &[SubtitleLanguage],
    is_playlist: bool,
    state: &AddDownloadState,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    if subtitles.is_empty() {
        return rtl::align_start(
            is_rtl,
            div()
                .w_full()
                .p_6()
                .rounded(px(10.))
                .bg(palette.card_bg)
                .border_1()
                .border_color(palette.border)
                .flex()
                .flex_col()
                .items_center()
                .justify_center(),
        )
        .child(
            div()
                .text_sm()
                .text_color(palette.muted)
                .child(strings.no_subtitles_available),
        )
        .into_any_element();
    }

    let subs_for_all = subtitles.to_vec();
    let subs_for_none = subtitles.to_vec();
    let filtered = filter_subtitles(subtitles, &state.subtitle_search);
    let selected_set: HashSet<&str> = state.selected_subtitles.iter().map(String::as_str).collect();
    let auto_badge = strings.subtitle_auto_badge;

    let mut col = rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_2p5())
        .child(
            rtl::row_dir(
                is_rtl,
                div().w_full().flex().flex_wrap().items_center().gap_2(),
            )
            .child(widgets::secondary_button(
                "add-subs-select-all",
                strings.action_select_all,
                &palette,
                true,
                cx.listener(move |this, _, _, cx| {
                    this.add_download.select_all_subtitles(&subs_for_all);
                    cx.notify();
                }),
            ))
            .child(widgets::secondary_button(
                "add-subs-deselect-all",
                strings.action_deselect_all,
                &palette,
                true,
                cx.listener(move |this, _, _, cx| {
                    this.add_download.deselect_all_subtitles(&subs_for_none);
                    cx.notify();
                }),
            ))
            .child(widgets::status_pill(
                format!("{}/{}", state.selected_subtitles.len(), subtitles.len()),
                palette.pill_neutral_fg,
                palette.pill_neutral_bg,
            )),
        );

    if is_playlist {
        col = col.child(
            rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(palette.muted))
                .child(strings.playlist_subtitles_note),
        );
    }

    col = col.child(render_text_input_box(
        "add-subs-search",
        AddInputField::SubtitleSearch,
        None,
        &state.subtitle_search,
        strings.search_subtitles_placeholder,
        false,
        false,
        false,
        state,
        is_rtl,
        palette,
        window,
        cx,
    ));

    let mut list = div().w_full().flex().flex_col().gap_1();
    for (ix, sub) in filtered.into_iter().enumerate() {
        let checked = selected_set.contains(sub.code.as_str());
        let code_owned = sub.code.clone();
        list = list.child(
            rtl::row_dir(
                is_rtl,
                div()
                    .w_full()
                    .px_3()
                    .py_2()
                    .rounded(px(8.))
                    .bg(if checked {
                        palette.accent_subtle
                    } else {
                        palette.card_bg
                    })
                    .border_1()
                    .border_color(if checked {
                        palette.accent_subtle_border
                    } else {
                        palette.border
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2(),
            )
            .id(("add-sub-row", ix))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.add_download.toggle_subtitle(&code_owned);
                cx.notify();
            }))
            .child(
                rtl::row_dir(
                    is_rtl,
                    div().flex_1().min_w(px(0.)).flex().items_center().gap_2(),
                )
                .child(render_checkbox_indicator(checked, &palette))
                .child(
                    rtl::text_dir(
                        is_rtl,
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_sm()
                            .text_color(palette.text)
                            .overflow_hidden(),
                    )
                    .child(sub.name.clone()),
                )
                .child(
                    div()
                        .px_1p5()
                        .py(px(1.))
                        .rounded(px(4.))
                        .bg(palette.surface_alt)
                        .text_xs()
                        .child(rtl::ltr_chip(sub.code.clone(), palette.muted)),
                ),
            )
            .when(sub.is_auto_generated, |row| {
                row.child(widgets::status_pill(
                    auto_badge,
                    palette.status_warning_fg,
                    palette.status_warning_bg,
                ))
            }),
        );
    }

    col.child(
        div()
            .id("add-subs-scroll")
            .w_full()
            .max_h(px(220.))
            .overflow_y_scroll()
            .child(list),
    )
    .into_any_element()
}

fn tab_pill(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    active: bool,
    is_rtl: bool,
    palette: &ThemePalette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let hover_bg = palette.subtle_hover;
    div()
        .id(id)
        .flex_1()
        .px_2()
        .pt_1p5()
        .pb(px(0.))
        .rounded_t(px(6.))
        .flex()
        .flex_col()
        .items_center()
        .bg(if active {
            palette.card_bg
        } else {
            gpui::rgba(0x00000000)
        })
        .cursor_pointer()
        .when(!active, |el| el.hover(move |s| s.bg(hover_bg)))
        .on_click(on_click)
        .child(
            rtl::row_dir(
                is_rtl,
                div().pb(px(6.)).flex().items_center().justify_center().gap_1p5(),
            )
            .child(widgets::fluent_icon(
                icon,
                13.0,
                if active {
                    palette.accent
                } else {
                    palette.muted
                },
            ))
            .child(
                div()
                    .text_xs()
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if active {
                        palette.text
                    } else {
                        palette.muted
                    })
                    .whitespace_nowrap()
                    .child(label),
            ),
        )
        .child(
            div()
                .w_full()
                .h(px(2.))
                .rounded_full()
                .bg(if active {
                    palette.accent
                } else {
                    gpui::rgba(0x00000000)
                }),
        )
}

fn render_back_button(
    id: &'static str,
    is_rtl: bool,
    palette: &ThemePalette,
    strings: &'static Strings,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let glyph = if is_rtl {
        widgets::icons::FORWARD
    } else {
        widgets::icons::BACK
    };
    widgets::secondary_button(id, "", palette, true, on_click).child(
        rtl::row_dir(is_rtl, div().flex().items_center().gap_1p5())
            .child(widgets::fluent_icon(glyph, 12.0, palette.text))
            .child(strings.action_back),
    )
}

fn render_url_input_stage(
    app: &BearDlApp,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> (AnyElement, AnyElement) {
    let state = &app.add_download;
    let settings = &app.settings;
    let viewport = window.viewport_size();
    let url_focused = state.url_focus.is_focused(window);
    let can_discover = !state.url_input.trim().is_empty() && !state.is_discovering;

    let url_box = div()
        .id("add-download-url-input")
        .track_focus(&state.url_focus)
        .flex_1()
        .min_w(px(0.))
        .min_h(px(36.))
        .px_3()
        .py_1p5()
        .rounded(px(8.))
        .bg(palette.input_bg)
        .border_1()
        .border_color(if url_focused {
            palette.accent
        } else {
            palette.border
        })
        .flex()
        .items_center()
        .overflow_hidden()
        .cursor(CursorStyle::IBeam)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, window, cx| {
                this.add_download.active_field = AddInputField::Url;
                window.focus(&this.add_download.url_focus);
                cx.notify();
            }),
        )
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
            let ks = &event.keystroke;
            let pasted = if (ks.modifiers.control && !ks.modifiers.alt || ks.modifiers.platform)
                && ks.key.eq_ignore_ascii_case("v")
            {
                cx.read_from_clipboard()
                    .and_then(|item| item.text())
                    .map(|t| t.trim().to_string())
            } else {
                None
            };

            let is_discovering = this.add_download.is_discovering;
            match apply_url_keystroke(
                &mut this.add_download.url_input,
                &mut this.add_download.discovery_error,
                is_discovering,
                ks,
                pasted.as_deref(),
            ) {
                UrlKeyOutcome::Submit => {
                    cx.stop_propagation();
                    sync_thumbnail_and_credentials(this, cx);
                    this.add_download
                        .sync_auto_credential(this.settings.auto_use_keyring_credentials);
                    this.start_discovery(cx);
                }
                UrlKeyOutcome::Changed => {
                    this.add_download
                        .sync_auto_credential(this.settings.auto_use_keyring_credentials);
                    cx.stop_propagation();
                    cx.notify();
                }
                UrlKeyOutcome::Ignored => {}
            }
        }))
        .child(widgets::text_input_content(
            &state.url_input,
            strings.url_placeholder,
            url_focused,
            state.caret_visible,
            true,
            is_rtl,
            &palette,
        ));

    let paste_hover = palette.subtle_hover;
    let paste_btn = div()
        .id("add-download-paste-btn")
        .min_h(px(36.))
        .px_3()
        .rounded(px(8.))
        .bg(palette.elevated_bg)
        .border_1()
        .border_color(palette.control_border)
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .cursor_pointer()
        .hover(move |s| s.bg(paste_hover))
        .on_click(cx.listener(|this, _, window, cx| {
            if let Some(raw) = cx.read_from_clipboard().and_then(|item| item.text()) {
                let cleaned = raw.trim().replace(['\r', '\n'], "");
                if !cleaned.is_empty() {
                    this.add_download.url_input = cleaned;
                    this.add_download.discovery_error = None;
                    this.add_download.active_field = AddInputField::Url;
                    this.add_download
                        .sync_auto_credential(this.settings.auto_use_keyring_credentials);
                    window.focus(&this.add_download.url_focus);
                    cx.notify();
                }
            }
        }))
        .child(
            rtl::row_dir(is_rtl, div().flex().items_center().gap_1p5())
                .child(widgets::fluent_icon(
                    widgets::icons::PASTE,
                    13.0,
                    palette.text,
                ))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette.text)
                        .whitespace_nowrap()
                        .child(strings.action_paste),
                ),
        );

    let batch_hover = palette.control_hover_bg;
    let batch_btn = div()
        .id("add-download-batch-btn")
        .w_full()
        .min_h(px(34.))
        .px_3()
        .rounded(px(8.))
        .bg(palette.control_bg)
        .border_1()
        .border_color(palette.control_border)
        .flex()
        .items_center()
        .justify_center()
        .when(!state.is_discovering, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(batch_hover))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.pick_batch_file(cx);
                }))
        })
        .when(state.is_discovering, |el| el.opacity(0.45))
        .child(
            rtl::row_dir(is_rtl, div().flex().items_center().gap_2())
                .child(widgets::fluent_icon(
                    widgets::icons::DOCUMENT,
                    14.0,
                    palette.text,
                ))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette.text)
                        .whitespace_nowrap()
                        .child(strings.select_batch_file),
                ),
        );

    let mut root = rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_2p5()).child(
        rtl::align_start(
            is_rtl,
            div()
                .w_full()
                .p_3()
                .rounded(px(8.))
                .bg(palette.card_bg)
                .border_1()
                .border_color(palette.border)
                .flex()
                .flex_col()
                .gap_2(),
        )
        .child(
            rtl::text_dir(
                is_rtl,
                div()
                    .w_full()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.muted),
            )
            .child(strings.url_label),
        )
        .child(
            rtl::row_dir(is_rtl, div().w_full().flex().items_center().gap_2())
                .child(url_box)
                .child(paste_btn),
        )
        .child(batch_btn),
    );

    if let Some(err) = &state.discovery_error {
        let lang = if is_rtl {
            Language::Arabic
        } else {
            Language::English
        };
        let localized = localize_core_error(err, lang);
        root = root.child(
            rtl::align_start(
                is_rtl,
                div()
                    .w_full()
                    .p_3()
                    .rounded(px(8.))
                    .bg(palette.status_error_bg)
                    .border_1()
                    .border_color(palette.error),
            )
            .child(
                rtl::text_dir(is_rtl, div().w_full().text_sm().text_color(palette.error))
                    .child(localized),
            ),
        );
    }

    if settings.fast_download {
        let folder = state.effective_save_folder(settings);
        root = root.child(render_save_folder_row(
            "add-fast-folder",
            &folder,
            is_rtl,
            palette,
            strings,
            cx,
        ));
    }

    root = root.child(widgets::settings_toggle_card_with_icon(
        "add-download-use-auth",
        Some(widgets::icons::KEY),
        strings.use_authentication,
        None,
        state.use_authentication,
        is_rtl,
        true,
        &palette,
        cx.listener(|this, _, _, cx| {
            this.add_download.auth_user_override = true;
            this.add_download.use_authentication = !this.add_download.use_authentication;
            sync_thumbnail_and_credentials(this, cx);
            cx.notify();
        }),
    ));

    if state.use_authentication {
        let mut cred_selected_idx = 0usize;
        let mut cred_selected_label: SharedString = strings.manual_credential.into();
        let mut cred_items = vec![widgets::ComboItem::new(
            strings.manual_credential,
            cx.listener(|this, _, _, cx| {
                this.add_download.auth_user_override = true;
                this.add_download.selected_credential_id = None;
                this.close_dropdown(cx);
                cx.notify();
            }),
        )];

        for (ix, cred) in state.available_credentials.iter().enumerate() {
            let cred_id = cred.id.clone();
            let label = if cred.name.trim().is_empty() {
                cred.username.clone()
            } else {
                cred.name.clone()
            };
            if state.selected_credential_id.as_deref() == Some(cred.id.as_str()) {
                cred_selected_idx = ix + 1;
                cred_selected_label = label.clone().into();
            }
            cred_items.push(widgets::ComboItem::new(
                label,
                cx.listener(move |this, _, _, cx| {
                    this.add_download.auth_user_override = true;
                    this.add_download.selected_credential_id = Some(cred_id.clone());
                    this.close_dropdown(cx);
                    cx.notify();
                }),
            ));
        }

        let mut auth_card = rtl::align_start(
            is_rtl,
            div()
                .w_full()
                .p_3()
                .rounded(px(8.))
                .bg(palette.card_bg)
                .border_1()
                .border_color(palette.border)
                .flex()
                .flex_col()
                .gap_2(),
        )
        .child(add_combo_card(
            "add-download-credential",
            widgets::icons::USER,
            strings.credential_label,
            cred_selected_label,
            cred_items,
            cred_selected_idx,
            app.open_dropdown,
            180.0,
            viewport,
            is_rtl,
            &palette,
            cx,
        ));

        if state.selected_credential_id.is_none() {
            auth_card = auth_card
                .child(render_text_input_box(
                    "add-cred-username",
                    AddInputField::ManualUsername,
                    Some(strings.username_label),
                    &state.manual_username,
                    strings.username_placeholder,
                    true,
                    false,
                    false,
                    state,
                    is_rtl,
                    palette,
                    window,
                    cx,
                ))
                .child(render_text_input_box(
                    "add-cred-password",
                    AddInputField::ManualPassword,
                    Some(strings.password_label),
                    &state.manual_password,
                    strings.password_placeholder,
                    true,
                    true,
                    false,
                    state,
                    is_rtl,
                    palette,
                    window,
                    cx,
                ));
        }

        root = root.child(auth_card);
    }

    if !settings.fast_download {
        root = root
            .child(add_toggle_card(
                "add-download-imm-video",
                widgets::icons::VIDEO,
                strings.download_immediately_video,
                None,
                state.download_immediately_video,
                is_rtl,
                &palette,
                cx,
                |s| s.toggle_download_immediately_video(),
            ))
            .child(add_toggle_card(
                "add-download-imm-audio",
                widgets::icons::AUDIO,
                strings.download_immediately_audio,
                (state.download_immediately_video || state.download_immediately_audio)
                    .then_some(strings.download_immediately_hint),
                state.download_immediately_audio,
                is_rtl,
                &palette,
                cx,
                |s| s.toggle_download_immediately_audio(),
            ));
    }

    let footer = rtl::row_dir(
        is_rtl,
        div().w_full().flex().items_center().gap_2(),
    )
    .child(
        widgets::primary_button(
            "add-download-discover-btn",
            strings.action_discover,
            &palette,
            can_discover,
            cx.listener(|this, _, _, cx| {
                sync_thumbnail_and_credentials(this, cx);
                this.start_discovery(cx);
            }),
        )
        .flex_1(),
    )
    .child(
        widgets::secondary_button(
            "add-download-cancel-btn",
            strings.action_cancel,
            &palette,
            true,
            cx.listener(|this, _, _, cx| {
                this.close_add_download_modal(cx);
            }),
        )
        .flex_1(),
    );

    (root.into_any_element(), footer.into_any_element())
}

fn render_discovering_stage(
    state: &AddDownloadState,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    cx: &mut Context<BearDlApp>,
) -> (AnyElement, AnyElement) {
    let card = div()
        .w_full()
        .p_6()
        .rounded(px(8.))
        .bg(palette.card_bg)
        .border_1()
        .border_color(palette.border)
        .flex()
        .flex_col()
        .items_center()
        .gap_3()
        .child(widgets::fluent_icon(
            widgets::icons::SEARCH,
            24.0,
            palette.accent,
        ))
        .child(widgets::status_pill(
            strings.discovering_media,
            palette.status_running_fg,
            palette.status_running_bg,
        ))
        .child(
            div()
                .text_xs()
                .text_color(palette.muted)
                .child(strings.discovering_hint),
        )
        .when(!state.url_input.trim().is_empty(), |col| {
            col.child(
                div()
                    .max_w_full()
                    .px_3()
                    .py_1p5()
                    .rounded(px(6.))
                    .bg(palette.surface_alt)
                    .border_1()
                    .border_color(palette.border)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_xs()
                    .child(rtl::ltr_chip(state.url_input.clone(), palette.muted)),
            )
        });

    let footer = rtl::row_dir(
        is_rtl,
        div().w_full().flex().items_center().gap_2(),
    )
    .child(
        render_back_button(
            "add-discovering-back-btn",
            is_rtl,
            &palette,
            strings,
            cx.listener(|this, _, window, cx| {
                this.add_download.is_discovering = false;
                this.add_download.stage = AddStage::UrlInput;
                this.add_download.active_field = AddInputField::Url;
                window.focus(&this.add_download.url_focus);
                cx.notify();
            }),
        )
        .flex_1(),
    )
    .child(
        widgets::secondary_button(
            "add-discovering-cancel-btn",
            strings.action_cancel,
            &palette,
            true,
            cx.listener(|this, _, _, cx| {
                this.close_add_download_modal(cx);
            }),
        )
        .flex_1(),
    );

    (card.into_any_element(), footer.into_any_element())
}

fn render_single_general_tab(
    info: &MediaInfo,
    app: &BearDlApp,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let state = &app.add_download;
    let settings = &app.settings;
    let viewport = window.viewport_size();
    let effective_filename = if state.custom_filename.is_empty() && state.original_filename.is_empty()
    {
        info.title.as_str()
    } else {
        state.custom_filename.as_str()
    };
    let save_folder = state.effective_save_folder(settings);

    let video_choices: Vec<QualityChoice> = if !state.video_choices.is_empty() {
        state.video_choices.clone()
    } else {
        build_video_choices(info, strings)
    };
    let audio_choices: Vec<QualityChoice> = if !state.audio_choices.is_empty() {
        state.audio_choices.clone()
    } else {
        build_audio_choices(info, strings)
    };

    let mut col = rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_2p5())
        .child(render_media_header(
            &info.title,
            &info.url,
            info.uploader.clone(),
            info.duration_secs,
            info.thumbnail_url.as_deref(),
            state.thumbnail_image.as_ref(),
            if info.has_video_formats {
                widgets::icons::VIDEO
            } else {
                widgets::icons::AUDIO
            },
            is_rtl,
            palette,
            cx,
        ))
        .child(
            rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_1())
                .child(
                    rtl::text_dir(
                        is_rtl,
                        div()
                            .w_full()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(palette.muted),
                    )
                    .child(strings.file_name_label),
                )
                .child(
                    rtl::row_dir(is_rtl, div().w_full().flex().items_center().gap_2())
                        .child(div().flex_1().min_w(px(0.)).child(render_text_input_box(
                            "add-single-filename",
                            AddInputField::SaveFilename,
                            None,
                            effective_filename,
                            strings.file_name_placeholder,
                            false,
                            false,
                            false,
                            state,
                            is_rtl,
                            palette,
                            window,
                            cx,
                        )))
                        .child(widgets::icon_button_glyph(
                            "add-single-revert-btn",
                            widgets::icons::UNDO,
                            15.0,
                            &palette,
                            true,
                            cx.listener(|this, _, _, cx| {
                                let fallback = this
                                    .add_download
                                    .discovered
                                    .as_ref()
                                    .map(|d| d.title.clone())
                                    .unwrap_or_default();
                                if this.add_download.original_filename.is_empty() {
                                    this.add_download.custom_filename = fallback;
                                } else {
                                    this.add_download.custom_filename =
                                        this.add_download.original_filename.clone();
                                }
                                cx.notify();
                            }),
                        )),
                ),
        )
        .child(render_save_folder_row(
            "add-single-folder",
            &save_folder,
            is_rtl,
            palette,
            strings,
            cx,
        ))
        .child(render_file_type_selector(
            state.file_type,
            app.open_dropdown,
            viewport,
            is_rtl,
            palette,
            strings,
            cx,
        ));

    if !state.file_type.is_audio() && info.has_video_formats && !video_choices.is_empty() {
        let v_idx = state.selected_video_ix.min(video_choices.len() - 1);
        let v_items: Vec<widgets::ComboItem> = video_choices
            .iter()
            .enumerate()
            .map(|(ix, choice)| {
                widgets::ComboItem::new(
                    choice.label.clone(),
                    cx.listener(move |this, _, _, cx| {
                        this.add_download.selected_video_ix = ix;
                        this.add_download.selected_quality_ix = ix;
                        this.close_dropdown(cx);
                        cx.notify();
                    }),
                )
            })
            .collect();
        col = col.child(add_combo_card(
            "add-single-vfmt",
            widgets::icons::VIDEO,
            strings.video_format_label,
            video_choices[v_idx].label.clone().into(),
            v_items,
            v_idx,
            app.open_dropdown,
            210.0,
            viewport,
            is_rtl,
            &palette,
            cx,
        ));
    }

    if (state.file_type.is_audio() || info.has_audio_formats) && !audio_choices.is_empty() {
        let a_idx = state.selected_audio_ix.min(audio_choices.len() - 1);
        let a_items: Vec<widgets::ComboItem> = audio_choices
            .iter()
            .enumerate()
            .map(|(ix, choice)| {
                widgets::ComboItem::new(
                    choice.label.clone(),
                    cx.listener(move |this, _, _, cx| {
                        this.add_download.selected_audio_ix = ix;
                        this.close_dropdown(cx);
                        cx.notify();
                    }),
                )
            })
            .collect();
        col = col.child(add_combo_card(
            "add-single-afmt",
            widgets::icons::AUDIO,
            strings.audio_format_label,
            audio_choices[a_idx].label.clone().into(),
            a_items,
            a_idx,
            app.open_dropdown,
            210.0,
            viewport,
            is_rtl,
            &palette,
            cx,
        ));
    }

    col
}

#[allow(clippy::too_many_arguments)]
fn append_common_advanced_controls(
    col: gpui::Div,
    split_id: &'static str,
    export_desc_id: &'static str,
    exclude_hist_id: &'static str,
    app: &BearDlApp,
    viewport: Size<Pixels>,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    cx: &mut Context<BearDlApp>,
) -> gpui::Div {
    let state = &app.add_download;
    col.child(add_toggle_card(
        split_id,
        widgets::icons::TAG,
        strings.split_chapters,
        Some(strings.split_chapters_desc),
        state.split_chapters,
        is_rtl,
        &palette,
        cx,
        |s| s.split_chapters = !s.split_chapters,
    ))
    .child(add_toggle_card(
        export_desc_id,
        widgets::icons::DOCUMENT,
        strings.export_description,
        Some(strings.export_description_desc),
        state.export_description,
        is_rtl,
        &palette,
        cx,
        |s| s.export_description = !s.export_description,
    ))
    .child(add_toggle_card(
        exclude_hist_id,
        widgets::icons::HISTORY,
        strings.exclude_from_history,
        None,
        state.exclude_from_history,
        is_rtl,
        &palette,
        cx,
        |s| s.exclude_from_history = !s.exclude_from_history,
    ))
    .child(render_pp_arg_selector(
        state.selected_pp_arg_name.as_deref(),
        &app.settings,
        app.open_dropdown,
        viewport,
        is_rtl,
        palette,
        strings,
        cx,
    ))
}

#[allow(clippy::too_many_arguments)]
fn render_config_footer(
    download_id: &'static str,
    cancel_id: &'static str,
    back_id: &'static str,
    can_download: bool,
    is_playlist: bool,
    is_rtl: bool,
    palette: &ThemePalette,
    strings: &'static Strings,
    cx: &mut Context<BearDlApp>,
) -> AnyElement {
    rtl::row_dir(is_rtl, div().w_full().flex().items_center().gap_2())
        .child(
            widgets::primary_button(
                download_id,
                strings.start_download,
                palette,
                can_download,
                cx.listener(move |this, _, _, cx| {
                    let valid = is_playlist || this.add_download.validate_single_timeframe();
                    if valid
                        && let Some((reqs, m3u)) = this
                            .add_download
                            .build_submit_requests(&this.settings, &this.keyring_view.entries)
                    {
                        this.submit_download_requests(reqs, m3u, cx);
                        this.close_add_download_modal(cx);
                    } else if !is_playlist {
                        cx.notify();
                    }
                }),
            )
            .flex_1(),
        )
        .child(widgets::secondary_button(
            cancel_id,
            strings.action_cancel,
            palette,
            true,
            cx.listener(|this, _, _, cx| this.close_add_download_modal(cx)),
        ))
        .child(render_back_button(
            back_id,
            is_rtl,
            palette,
            strings,
            cx.listener(move |this, _, window, cx| {
                this.close_dropdown(cx);
                if is_playlist {
                    this.add_download.playlist = None;
                } else {
                    this.add_download.discovered = None;
                }
                this.add_download.discovery_error = None;
                this.add_download.stage = AddStage::UrlInput;
                this.add_download.active_field = AddInputField::Url;
                window.focus(&this.add_download.url_focus);
                cx.notify();
            }),
        ))
        .into_any_element()
}

fn render_single_advanced_tab(
    info: &MediaInfo,
    app: &BearDlApp,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let state = &app.add_download;
    let viewport = window.viewport_size();
    let tf_err_msg = strings.timeframe_invalid_error;

    let mut time_row = rtl::row_dir(is_rtl, div().w_full().flex().items_start().gap_3())
        .child(div().flex_1().min_w(px(0.)).child(render_text_input_box(
            "add-single-start-time",
            AddInputField::StartTime,
            Some(strings.start_time_label),
            &state.start_time,
            strings.time_placeholder,
            true,
            false,
            state.timeframe_error,
            state,
            is_rtl,
            palette,
            window,
            cx,
        )))
        .child(div().flex_1().min_w(px(0.)).child(render_text_input_box(
            "add-single-end-time",
            AddInputField::EndTime,
            Some(strings.end_time_label),
            &state.end_time,
            strings.time_placeholder,
            true,
            false,
            state.timeframe_error,
            state,
            is_rtl,
            palette,
            window,
            cx,
        )));

    if let Some(duration) = info.duration_secs {
        time_row = time_row.child(
            rtl::align_start(is_rtl, div().flex().flex_col().gap_1().flex_shrink_0())
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette.muted)
                        .child(strings.total_duration_label),
                )
                .child(
                    div()
                        .min_h(px(34.))
                        .px_2p5()
                        .rounded(px(8.))
                        .bg(palette.surface_alt)
                        .border_1()
                        .border_color(palette.border)
                        .flex()
                        .items_center()
                        .text_xs()
                        .child(rtl::ltr_chip(format_duration(duration), palette.muted)),
                ),
        );
    }

    append_common_advanced_controls(
        rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_2()),
        "add-single-split-chapters",
        "add-single-export-desc",
        "add-single-exclude-hist",
        app,
        viewport,
        is_rtl,
        palette,
        strings,
        cx,
    )
    .child(time_row)
    .when(state.timeframe_error, |col| {
        col.child(
            rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(palette.error))
                .child(tf_err_msg),
        )
    })
}

fn render_single_config_stage(
    info: &MediaInfo,
    app: &BearDlApp,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> (AnyElement, AnyElement) {
    let state = &app.add_download;
    let tab_bar = [
        (SingleConfigTab::General, "add-single-tab-general", widgets::icons::VIDEO, strings.tab_general, true),
        (SingleConfigTab::Subtitles, "add-single-tab-subtitles", widgets::icons::CAPTION, strings.tab_subtitles, false),
        (SingleConfigTab::Advanced, "add-single-tab-advanced", widgets::icons::CODE, strings.tab_advanced, false),
    ]
    .into_iter()
    .fold(
        rtl::row_dir(
            is_rtl,
            div()
                .w_full()
                .px_1()
                .pt_1()
                .rounded(px(8.))
                .bg(palette.surface_alt)
                .border_1()
                .border_color(palette.border)
                .flex()
                .items_center()
                .gap_1(),
        ),
        |row, (tab, id, icon, label, sync_meta)| {
            row.child(tab_pill(
                id,
                icon,
                label,
                state.single_tab == tab,
                is_rtl,
                &palette,
                cx.listener(move |this, _, _, cx| {
                    this.close_dropdown(cx);
                    this.add_download.single_tab = tab;
                    if sync_meta {
                        sync_thumbnail_and_credentials(this, cx);
                    }
                    cx.notify();
                }),
            ))
        },
    );

    let body = match state.single_tab {
        SingleConfigTab::General => {
            render_single_general_tab(info, app, is_rtl, palette, strings, window, cx)
                .into_any_element()
        }
        SingleConfigTab::Subtitles => render_subtitles_tab(
            &info.subtitles,
            false,
            state,
            is_rtl,
            palette,
            strings,
            window,
            cx,
        )
        .into_any_element(),
        SingleConfigTab::Advanced => {
            render_single_advanced_tab(info, app, is_rtl, palette, strings, window, cx)
                .into_any_element()
        }
    };

    let footer = render_config_footer(
        "add-single-download-btn",
        "add-single-cancel-btn",
        "add-single-back-btn",
        !state.timeframe_error,
        false,
        is_rtl,
        &palette,
        strings,
        cx,
    );

    let content = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_3()
        .child(tab_bar)
        .child(body);

    (content.into_any_element(), footer)
}

fn render_playlist_general_tab(
    pl: &PlaylistInfo,
    app: &BearDlApp,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let state = &app.add_download;
    let settings = &app.settings;
    let viewport = window.viewport_size();
    let lang = if is_rtl {
        Language::Arabic
    } else {
        Language::English
    };
    let save_folder = state.effective_save_folder(settings);
    let total_secs: u64 = pl.items.iter().filter_map(|m| m.duration_secs).sum();

    let mut col = rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_2p5())
        .child(render_media_header(
            &pl.title,
            &pl.url,
            Some(items_count_label(lang, pl.items.len())),
            (total_secs > 0).then_some(total_secs),
            pl.thumbnail_url.as_deref(),
            state.thumbnail_image.as_ref(),
            widgets::icons::MORE,
            is_rtl,
            palette,
            cx,
        ))
        .child(render_save_folder_row(
            "add-pl-folder",
            &save_folder,
            is_rtl,
            palette,
            strings,
            cx,
        ))
        .child(render_file_type_selector(
            state.file_type,
            app.open_dropdown,
            viewport,
            is_rtl,
            palette,
            strings,
            cx,
        ));

    if !state.file_type.is_audio() {
        let res_options: [(Option<u32>, bool, SharedString); 8] = [
            (None, false, strings.quality_best.into()),
            (Some(2160), false, "2160p".into()),
            (Some(1440), false, "1440p".into()),
            (Some(1080), false, "1080p".into()),
            (Some(720), false, "720p".into()),
            (Some(480), false, "480p".into()),
            (Some(360), false, "360p".into()),
            (None, true, strings.quality_worst.into()),
        ];
        let res_idx = res_options
            .iter()
            .position(|(height, is_worst, _)| {
                if *is_worst {
                    state.playlist_worst_resolution
                } else {
                    !state.playlist_worst_resolution && state.playlist_resolution_height == *height
                }
            })
            .unwrap_or(0);
        let res_selected = res_options[res_idx].2.clone();
        let res_items: Vec<widgets::ComboItem> = res_options
            .into_iter()
            .map(|(height, is_worst, lbl)| {
                widgets::ComboItem::new(
                    lbl,
                    cx.listener(move |this, _, _, cx| {
                        this.add_download.playlist_resolution_height = height;
                        this.add_download.playlist_worst_resolution = is_worst;
                        this.close_dropdown(cx);
                        cx.notify();
                    }),
                )
            })
            .collect();
        col = col.child(add_combo_card(
            "add-pl-resolution",
            widgets::icons::VIDEO,
            strings.suggested_video_resolution,
            res_selected,
            res_items,
            res_idx,
            app.open_dropdown,
            190.0,
            viewport,
            is_rtl,
            &palette,
            cx,
        ));
    }

    let abr_options: [(Option<u32>, bool, SharedString); 7] = [
        (None, false, strings.quality_best.into()),
        (Some(320), false, "320k".into()),
        (Some(256), false, "256k".into()),
        (Some(192), false, "192k".into()),
        (Some(128), false, "128k".into()),
        (Some(96), false, "96k".into()),
        (None, true, strings.quality_worst.into()),
    ];
    let abr_idx = abr_options
        .iter()
        .position(|(kbps, is_worst, _)| {
            if *is_worst {
                state.playlist_worst_audio
            } else {
                !state.playlist_worst_audio && state.playlist_audio_bitrate_kbps == *kbps
            }
        })
        .unwrap_or(0);
    let abr_selected = abr_options[abr_idx].2.clone();
    let abr_items: Vec<widgets::ComboItem> = abr_options
        .into_iter()
        .map(|(kbps, is_worst, lbl)| {
            widgets::ComboItem::new(
                lbl,
                cx.listener(move |this, _, _, cx| {
                    this.add_download.playlist_audio_bitrate_kbps = kbps;
                    this.add_download.playlist_worst_audio = is_worst;
                    this.close_dropdown(cx);
                    cx.notify();
                }),
            )
        })
        .collect();

    col.child(add_combo_card(
        "add-pl-audio-bitrate",
        widgets::icons::AUDIO,
        strings.suggested_audio_bitrate,
        abr_selected,
        abr_items,
        abr_idx,
        app.open_dropdown,
        190.0,
        viewport,
        is_rtl,
        &palette,
        cx,
    ))
}

fn render_playlist_items_tab(
    pl: &PlaylistInfo,
    state: &AddDownloadState,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let selected_duration: u64 = pl
        .items
        .iter()
        .enumerate()
        .filter(|(ix, _)| state.selected_playlist_items.get(*ix).copied().unwrap_or(true))
        .filter_map(|(_, item)| item.duration_secs)
        .sum();

    let trim_label = strings.playlist_trim_label;

    let mut list = div().w_full().flex().flex_col().gap_1p5();
    for (ix, item) in pl.items.iter().enumerate() {
        let checked = state.selected_playlist_items.get(ix).copied().unwrap_or(true);
        let filename = state
            .playlist_filenames
            .get(ix)
            .map(String::as_str)
            .unwrap_or(item.title.as_str());
        let start = state
            .playlist_start_times
            .get(ix)
            .map(String::as_str)
            .unwrap_or("");
        let end = state
            .playlist_end_times
            .get(ix)
            .map(String::as_str)
            .unwrap_or("");
        let has_tf_text = !start.trim().is_empty() || !end.trim().is_empty();
        let tf_invalid = state.item_timeframe_invalid(ix);
        let tf_expanded = state.expanded_playlist_item_timeframe == Some(ix);

        let mut row_card = div()
            .w_full()
            .p_2()
            .rounded(px(8.))
            .bg(if checked {
                palette.card_bg
            } else {
                palette.surface_alt
            })
            .border_1()
            .border_color(if tf_invalid {
                palette.error
            } else if checked {
                palette.border
            } else {
                palette.border
            })
            .flex()
            .flex_col()
            .gap_2()
            .child(
                rtl::row_dir(is_rtl, div().w_full().flex().items_center().gap_2())
                    .child(
                        div()
                            .id(("add-pl-item-check", ix))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(slot) = this.add_download.selected_playlist_items.get_mut(ix)
                                {
                                    *slot = !*slot;
                                }
                                cx.notify();
                            }))
                            .child(render_checkbox_indicator(checked, &palette)),
                    )
                    .child(
                        div()
                            .px_1p5()
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(palette.surface_alt)
                            .text_xs()
                            .child(rtl::ltr_chip(format!("#{}", ix + 1), palette.muted)),
                    )
                    .child(div().flex_1().min_w(px(0.)).child(render_text_input_box(
                        ("add-pl-item-name", ix),
                        AddInputField::PlaylistItemFilename(ix),
                        None,
                        filename,
                        strings.file_name_placeholder,
                        false,
                        false,
                        false,
                        state,
                        is_rtl,
                        palette,
                        window,
                        cx,
                    )))
                    .child(widgets::icon_button_glyph(
                        ("add-pl-item-revert", ix),
                        widgets::icons::UNDO,
                        15.0,
                        &palette,
                        true,
                        cx.listener(move |this, _, _, cx| {
                            if let (Some(slot), Some(orig)) = (
                                this.add_download.playlist_filenames.get_mut(ix),
                                this.add_download.playlist_original_filenames.get(ix),
                            ) {
                                *slot = orig.clone();
                            }
                            cx.notify();
                        }),
                    ))
                    .child(widgets::chip_button(
                        ("add-pl-item-trim", ix),
                        trim_label,
                        tf_expanded || has_tf_text,
                        &palette,
                        cx.listener(move |this, _, _, cx| {
                            this.add_download.expanded_playlist_item_timeframe =
                                if this.add_download.expanded_playlist_item_timeframe == Some(ix) {
                                    None
                                } else {
                                    Some(ix)
                                };
                            cx.notify();
                        }),
                    )),
            );

        if tf_expanded {
            let mut tf_row = rtl::row_dir(is_rtl, div().w_full().flex().items_center().gap_2())
                .child(div().flex_1().min_w(px(0.)).child(render_text_input_box(
                    ("add-pl-item-start", ix),
                    AddInputField::PlaylistItemStart(ix),
                    Some(strings.start_time_label),
                    start,
                    strings.time_placeholder,
                    true,
                    false,
                    tf_invalid,
                    state,
                    is_rtl,
                    palette,
                    window,
                    cx,
                )))
                .child(div().flex_1().min_w(px(0.)).child(render_text_input_box(
                    ("add-pl-item-end", ix),
                    AddInputField::PlaylistItemEnd(ix),
                    Some(strings.end_time_label),
                    end,
                    strings.time_placeholder,
                    true,
                    false,
                    tf_invalid,
                    state,
                    is_rtl,
                    palette,
                    window,
                    cx,
                )));
            if let Some(d) = item.duration_secs {
                tf_row = tf_row.child(
                    div()
                        .pt_4()
                        .text_xs()
                        .child(rtl::ltr_chip(format_duration(d), palette.muted)),
                );
            }
            row_card = row_card.child(tf_row);
        }

        list = list.child(row_card);
    }

    rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_2p5())
        .child(
            rtl::row_dir(
                is_rtl,
                div()
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2(),
            )
            .child(
                rtl::row_dir(is_rtl, div().flex().items_center().gap_2())
                    .child(widgets::secondary_button(
                        "add-pl-select-all",
                        strings.action_select_all,
                        &palette,
                        true,
                        cx.listener(|this, _, _, cx| {
                            this.add_download.selected_playlist_items.fill(true);
                            cx.notify();
                        }),
                    ))
                    .child(widgets::secondary_button(
                        "add-pl-deselect-all",
                        strings.action_deselect_all,
                        &palette,
                        true,
                        cx.listener(|this, _, _, cx| {
                            this.add_download.selected_playlist_items.fill(false);
                            cx.notify();
                        }),
                    )),
            )
            .child(
                rtl::row_dir(is_rtl, div().flex().items_center().gap_1p5())
                    .child(
                        div()
                            .text_xs()
                            .text_color(palette.muted)
                            .child(strings.total_duration_label),
                    )
                    .child(rtl::ltr_chip(
                        format_duration(selected_duration),
                        palette.text,
                    )),
            ),
        )
        .child(widgets::settings_toggle_row(
            "add-pl-reverse-order",
            strings.reverse_order,
            None,
            state.playlist_reverse_order,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                this.add_download.playlist_reverse_order =
                    !this.add_download.playlist_reverse_order;
                cx.notify();
            }),
        ))
        .child(widgets::settings_toggle_row(
            "add-pl-number-titles",
            strings.number_titles,
            None,
            state.playlist_number_titles,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                this.add_download.playlist_number_titles =
                    !this.add_download.playlist_number_titles;
                cx.notify();
            }),
        ))
        .child(
            div()
                .id("add-pl-items-scroll")
                .w_full()
                .max_h(px(230.))
                .overflow_y_scroll()
                .child(list),
        )
}

fn render_playlist_advanced_tab(
    app: &BearDlApp,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let col = rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_2()).child(
        add_toggle_card(
            "add-pl-export-m3u",
            widgets::icons::DOCUMENT,
            strings.export_m3u,
            None,
            app.add_download.playlist_export_m3u,
            is_rtl,
            &palette,
            cx,
            |s| s.playlist_export_m3u = !s.playlist_export_m3u,
        ),
    );
    append_common_advanced_controls(
        col,
        "add-pl-split-chapters",
        "add-pl-export-desc",
        "add-pl-exclude-hist",
        app,
        window.viewport_size(),
        is_rtl,
        palette,
        strings,
        cx,
    )
}

fn render_playlist_config_stage(
    pl: &PlaylistInfo,
    app: &BearDlApp,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> (Option<AnyElement>, AnyElement, AnyElement) {
    let state = &app.add_download;
    let lang = if is_rtl { Language::Arabic } else { Language::English };
    let selected_count = pl
        .items
        .iter()
        .enumerate()
        .filter(|(ix, _)| state.selected_playlist_items.get(*ix).copied().unwrap_or(true))
        .count();
    let can_download = selected_count > 0 && !state.has_invalid_playlist_timeframe();

    let count_badge = Some(
        widgets::status_pill(
            items_count_label(lang, selected_count),
            palette.pill_neutral_fg,
            palette.pill_neutral_bg,
        )
        .into_any_element(),
    );

    let tab_bar = [
        (PlaylistConfigTab::General, "add-pl-tab-general", widgets::icons::VIDEO, strings.tab_general, true),
        (PlaylistConfigTab::Items, "add-pl-tab-items", widgets::icons::MORE, strings.tab_items, false),
        (PlaylistConfigTab::Subtitles, "add-pl-tab-subtitles", widgets::icons::CAPTION, strings.tab_subtitles, false),
        (PlaylistConfigTab::Advanced, "add-pl-tab-advanced", widgets::icons::CODE, strings.tab_advanced, false),
    ]
    .into_iter()
    .fold(
        rtl::row_dir(
            is_rtl,
            div()
                .w_full()
                .px_1()
                .pt_1()
                .rounded(px(8.))
                .bg(palette.surface_alt)
                .border_1()
                .border_color(palette.border)
                .flex()
                .items_center()
                .gap_1(),
        ),
        |row, (tab, id, icon, label, sync_meta)| {
            row.child(tab_pill(
                id,
                icon,
                label,
                state.playlist_tab == tab,
                is_rtl,
                &palette,
                cx.listener(move |this, _, _, cx| {
                    this.close_dropdown(cx);
                    this.add_download.playlist_tab = tab;
                    if sync_meta {
                        sync_thumbnail_and_credentials(this, cx);
                    }
                    cx.notify();
                }),
            ))
        },
    );

    let body = match state.playlist_tab {
        PlaylistConfigTab::General => {
            render_playlist_general_tab(pl, app, is_rtl, palette, strings, window, cx)
                .into_any_element()
        }
        PlaylistConfigTab::Items => {
            render_playlist_items_tab(pl, state, is_rtl, palette, strings, window, cx)
                .into_any_element()
        }
        PlaylistConfigTab::Subtitles => render_subtitles_tab(
            &pl.subtitles,
            true,
            state,
            is_rtl,
            palette,
            strings,
            window,
            cx,
        )
        .into_any_element(),
        PlaylistConfigTab::Advanced => {
            render_playlist_advanced_tab(app, is_rtl, palette, strings, window, cx)
                .into_any_element()
        }
    };

    let footer = render_config_footer(
        "add-pl-download-btn",
        "add-pl-cancel-btn",
        "add-pl-back-btn",
        can_download,
        true,
        is_rtl,
        &palette,
        strings,
        cx,
    );

    let content = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_3()
        .child(tab_bar)
        .child(body);

    (count_badge, content.into_any_element(), footer)
}

pub fn render_add_download_dialog_card(
    app: &BearDlApp,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> gpui::Stateful<gpui::Div> {
    let state = &app.add_download;
    let stage = effective_stage(state);
    let (width_px, header_extra, body, footer) = match stage {
        AddStage::UrlInput => {
            let (body, footer) = render_url_input_stage(app, is_rtl, palette, strings, window, cx);
            (460.0, None, body, footer)
        }
        AddStage::Discovering => {
            let (body, footer) = render_discovering_stage(state, is_rtl, palette, strings, cx);
            (460.0, None, body, footer)
        }
        AddStage::SingleConfig => {
            if let Some(info) = &state.discovered {
                let (body, footer) =
                    render_single_config_stage(info, app, is_rtl, palette, strings, window, cx);
                (520.0, None, body, footer)
            } else {
                let (body, footer) =
                    render_url_input_stage(app, is_rtl, palette, strings, window, cx);
                (460.0, None, body, footer)
            }
        }
        AddStage::PlaylistConfig => {
            if let Some(pl) = &state.playlist {
                let (extra, body, footer) =
                    render_playlist_config_stage(pl, app, is_rtl, palette, strings, window, cx);
                (520.0, extra, body, footer)
            } else {
                let (body, footer) =
                    render_url_input_stage(app, is_rtl, palette, strings, window, cx);
                (460.0, None, body, footer)
            }
        }
    };

    div()
        .id("add-download-modal-root")
        .track_focus(&state.input_focus)
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            handle_secondary_key_down(this, event, window, cx);
        }))
        .child(widgets::winui_dialog_shell(
            width_px,
            640.0,
            strings.modal_add_download_title,
            header_extra,
            "add-download-modal-close",
            is_rtl,
            &palette,
            cx.listener(|this, _, _, cx| {
                this.close_add_download_modal(cx);
            }),
            body,
            Some(footer),
        ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use beardl_core::models::{FormatOption, Language, PostProcessor, PostProcessorArgument, PpExecutable};
    use gpui::Modifiers;

    fn run_with_test_state<F>(f: F)
    where
        F: FnOnce(AddDownloadState) + 'static,
    {
        gpui::Application::headless().run(move |cx| {
            let state = AddDownloadState::with_focus_handles(cx.focus_handle(), cx.focus_handle());
            f(state);
            cx.quit();
        });
    }

    fn sample_format(
        format_id: &str,
        height: Option<u32>,
        ext: &str,
        is_video: bool,
        is_audio: bool,
        fps: Option<f32>,
    ) -> FormatOption {
        FormatOption {
            format_id: format_id.to_string(),
            ext: ext.to_string(),
            resolution: height.map(|h| format!("{h}p")),
            width: height.map(|h| h * 16 / 9),
            height,
            fps,
            vcodec: if is_video {
                Some("avc1".to_string())
            } else {
                None
            },
            acodec: if is_audio {
                Some("mp4a".to_string())
            } else {
                None
            },
            language: None,
            format_note: None,
            language_preference: None,
            filesize_bytes: None,
            tbr_kbps: if is_audio && !is_video {
                Some(128.0)
            } else {
                None
            },
            is_video,
            is_audio,
        }
    }

    fn sample_media_info(formats: Vec<FormatOption>, has_audio_formats: bool) -> MediaInfo {
        MediaInfo {
            id: "abc123".to_string(),
            url: "https://example.com/watch?v=abc123".to_string(),
            title: "Sample Video".to_string(),
            uploader: Some("Channel".to_string()),
            duration_secs: Some(125),
            thumbnail_url: Some("https://example.com/thumb.jpg".to_string()),
            formats,
            has_video_formats: true,
            has_audio_formats,
            subtitles: vec![
                SubtitleLanguage {
                    code: "ar".to_string(),
                    name: "Arabic".to_string(),
                    is_auto_generated: false,
                },
                SubtitleLanguage {
                    code: "en".to_string(),
                    name: "English (auto-generated)".to_string(),
                    is_auto_generated: true,
                },
            ],
            suggested_save_folder: None,
        }
    }

    #[test]
    fn format_duration_handles_seconds_minutes_and_hours() {
        assert_eq!(format_duration(0), "00:00");
        assert_eq!(format_duration(42), "00:42");
        assert_eq!(format_duration(125), "02:05");
        assert_eq!(format_duration(3665), "01:01:05");
    }

    #[test]
    fn build_quality_choices_deduplicates_caps_and_preserves_audio_flags() {
        let strings = Strings::for_lang(Language::English);
        let formats = vec![
            sample_format("137-60", Some(1080), "mp4", true, false, Some(60.0)),
            sample_format("137-30", Some(1080), "mp4", true, true, Some(30.0)),
            sample_format("248", Some(1080), "webm", true, false, Some(30.0)),
            sample_format("22", Some(720), "mp4", true, true, Some(30.0)),
            sample_format("135", Some(480), "mp4", true, false, Some(30.0)),
            sample_format("134", Some(360), "mp4", true, false, Some(30.0)),
            sample_format("133", Some(240), "mp4", true, false, Some(30.0)),
            sample_format("160", Some(144), "mp4", true, false, Some(30.0)),
            sample_format("140", None, "m4a", false, true, None),
        ];

        let info = sample_media_info(formats, true);
        let choices = build_quality_choices(&info, strings);

        assert_eq!(choices.len(), 9);
        assert_eq!(choices[0].preset, QualityPreset::BestVideo);
        assert_eq!(choices[0].label, strings.best_video_quality);

        assert_eq!(
            choices[1].preset,
            QualityPreset::VideoFormat {
                format_id: "137-60".to_string(),
                has_audio: false,
                label: "1080p | H.264 | 60 FPS (137-60)".to_string(),
            }
        );
        assert_eq!(
            choices[2].preset,
            QualityPreset::VideoFormat {
                format_id: "248".to_string(),
                has_audio: false,
                label: "1080p | H.264 | 30 FPS (248)".to_string(),
            }
        );
        assert_eq!(
            choices[3].preset,
            QualityPreset::VideoFormat {
                format_id: "22".to_string(),
                has_audio: true,
                label: "720p | H.264 | 30 FPS (22)".to_string(),
            }
        );
        assert_eq!(
            choices[6].preset,
            QualityPreset::VideoFormat {
                format_id: "133".to_string(),
                has_audio: false,
                label: "240p | H.264 | 30 FPS (133)".to_string(),
            }
        );

        assert_eq!(
            choices[7],
            QualityChoice {
                label: "Audio only (MP3)".to_string(),
                preset: QualityPreset::AudioOnly {
                    format_id: None,
                    ext: "mp3".to_string(),
                },
            }
        );
        assert_eq!(
            choices[8],
            QualityChoice {
                label: "Audio only (M4A)".to_string(),
                preset: QualityPreset::AudioOnly {
                    format_id: None,
                    ext: "m4a".to_string(),
                },
            }
        );
    }

    #[test]
    fn build_quality_choices_always_includes_audio_even_without_audio_formats() {
        let strings = Strings::for_lang(Language::Arabic);
        let formats = vec![sample_format("22", Some(720), "mp4", true, true, Some(30.0))];
        let info = sample_media_info(formats, false);

        let choices = build_quality_choices(&info, strings);
        assert_eq!(choices.len(), 4);
        assert_eq!(choices[0].preset, QualityPreset::BestVideo);
        assert_eq!(
            choices[2],
            QualityChoice {
                label: "صوت فقط (MP3)".to_string(),
                preset: QualityPreset::AudioOnly {
                    format_id: None,
                    ext: "mp3".to_string(),
                },
            }
        );
        assert_eq!(
            choices[3],
            QualityChoice {
                label: "صوت فقط (M4A)".to_string(),
                preset: QualityPreset::AudioOnly {
                    format_id: None,
                    ext: "m4a".to_string(),
                },
            }
        );
    }

    #[test]
    fn url_keystroke_handler_handles_typing_backspace_escape_and_enter() {
        let mut url = String::new();
        let mut err = Some(CoreError::InvalidUrl("bad".to_string()));

        let k_a = Keystroke {
            modifiers: Modifiers::none(),
            key: "a".to_string(),
            key_char: Some("a".to_string()),
        };
        assert_eq!(
            apply_url_keystroke(&mut url, &mut err, false, &k_a, None),
            UrlKeyOutcome::Changed
        );
        assert_eq!(url, "a");

        let alt_gr = Modifiers {
            control: true,
            alt: true,
            ..Modifiers::none()
        };
        let k_at = Keystroke {
            modifiers: alt_gr,
            key: "@".to_string(),
            key_char: Some("@".to_string()),
        };
        assert_eq!(
            apply_url_keystroke(&mut url, &mut err, false, &k_at, None),
            UrlKeyOutcome::Changed
        );
        assert_eq!(url, "a@");

        let k_space = Keystroke {
            modifiers: Modifiers::none(),
            key: "space".to_string(),
            key_char: Some(" ".to_string()),
        };
        assert_eq!(
            apply_url_keystroke(&mut url, &mut err, false, &k_space, None),
            UrlKeyOutcome::Changed
        );
        assert_eq!(url, "a@ ");

        let k_back = Keystroke {
            modifiers: Modifiers::none(),
            key: "backspace".to_string(),
            key_char: Some("\x08".to_string()),
        };
        assert_eq!(
            apply_url_keystroke(&mut url, &mut err, false, &k_back, None),
            UrlKeyOutcome::Changed
        );
        assert_eq!(url, "a@");

        let k_enter = Keystroke {
            modifiers: Modifiers::none(),
            key: "enter".to_string(),
            key_char: Some("\r".to_string()),
        };
        assert_eq!(
            apply_url_keystroke(&mut url, &mut err, false, &k_enter, None),
            UrlKeyOutcome::Submit
        );
        assert_eq!(
            apply_url_keystroke(&mut url, &mut err, true, &k_enter, None),
            UrlKeyOutcome::Ignored
        );

        let k_esc = Keystroke {
            modifiers: Modifiers::none(),
            key: "escape".to_string(),
            key_char: Some("\x1b".to_string()),
        };
        assert_eq!(
            apply_url_keystroke(&mut url, &mut err, false, &k_esc, None),
            UrlKeyOutcome::Changed
        );
        assert!(url.is_empty());
        assert!(err.is_none());
    }

    #[test]
    fn export_description_always_resets_to_false_on_open_and_discovery() {
        run_with_test_state(|mut state| {
            let mut settings = AppSettings::default();
            settings.previous_download.save_folder = Some(PathBuf::from("C:/CustomDownloads"));
            settings.previous_download.file_type = MediaFileType::Mkv;
            settings.previous_download.split_chapters = true;
            settings.previous_download.exclude_from_history = true;

            assert!(!state.export_description);
            state.export_description = true;
            state.start_time = "00:00:10".to_string();
            state.end_time = "00:00:30".to_string();

            state.reset_for_open(&settings, Some("https://example.com/v".to_string()));
            assert!(!state.export_description);
            assert_eq!(state.stage, AddStage::UrlInput);
            assert_eq!(state.save_folder, PathBuf::from("C:/CustomDownloads"));
            assert_eq!(state.file_type, MediaFileType::Mkv);
            assert!(state.split_chapters);
            assert!(state.exclude_from_history);
            assert!(state.start_time.is_empty());
            assert!(state.end_time.is_empty());

            state.export_description = true;
            let info = sample_media_info(vec![], true);
            let strings = Strings::for_lang(Language::English);
            state.apply_discovery_result(DiscoveryResult::Single(Box::new(info)), &settings, strings);
            assert!(!state.export_description);
            assert_eq!(state.stage, AddStage::SingleConfig);

            state.export_description = true;
            let pl = PlaylistInfo {
                title: "Playlist".to_string(),
                url: "https://example.com/list".to_string(),
                thumbnail_url: None,
                items: vec![sample_media_info(vec![], true)],
                subtitles: Vec::new(),
                failed_urls: Vec::new(),
            };
            state.apply_discovery_result(DiscoveryResult::Playlist(pl), &settings, strings);
            assert!(!state.export_description);
            assert_eq!(state.stage, AddStage::PlaylistConfig);
        });
    }

    #[test]
    fn apply_discovery_result_populates_single_and_playlist_states() {
        run_with_test_state(|mut state| {
            let settings = AppSettings::default();
            let strings = Strings::for_lang(Language::English);

            let single = sample_media_info(
                vec![
                    sample_format("137", Some(1080), "mp4", true, false, Some(60.0)),
                    sample_format("140", None, "m4a", false, true, None),
                ],
                true,
            );
            state.apply_discovery_result(
                DiscoveryResult::Single(Box::new(single.clone())),
                &settings,
                strings,
            );

            assert_eq!(state.stage, AddStage::SingleConfig);
            assert_eq!(state.single_tab, SingleConfigTab::General);
            assert!(state.discovered.is_some());
            assert!(state.playlist.is_none());
            assert_eq!(state.custom_filename, "Sample Video");
            assert_eq!(state.original_filename, "Sample Video");
            assert!(state.video_choices.len() >= 2);
            assert!(state.audio_choices.len() >= 2);
            assert!(!state.quality_choices.is_empty());

            let pl = PlaylistInfo {
                title: "My Playlist".to_string(),
                url: "https://example.com/playlist".to_string(),
                thumbnail_url: None,
                items: vec![
                    MediaInfo {
                        id: "1".to_string(),
                        url: "https://example.com/watch?v=1".to_string(),
                        title: "Track One".to_string(),
                        duration_secs: Some(90),
                        ..Default::default()
                    },
                    MediaInfo {
                        id: "2".to_string(),
                        url: "https://example.com/playlist".to_string(),
                        title: "Track Two".to_string(),
                        duration_secs: Some(120),
                        ..Default::default()
                    },
                ],
                subtitles: Vec::new(),
                failed_urls: Vec::new(),
            };
            state.apply_discovery_result(DiscoveryResult::Playlist(pl), &settings, strings);

            assert_eq!(state.stage, AddStage::PlaylistConfig);
            assert_eq!(state.playlist_tab, PlaylistConfigTab::General);
            assert!(state.discovered.is_none());
            assert!(state.playlist.is_some());
            assert_eq!(state.selected_playlist_items, vec![true, true]);
            assert_eq!(state.playlist_filenames, vec!["Track One", "Track Two"]);
            assert_eq!(
                state.playlist_original_filenames,
                vec!["Track One", "Track Two"]
            );
            assert_eq!(state.playlist_start_times, vec!["", ""]);
            assert_eq!(state.playlist_end_times, vec!["", ""]);
        });
    }

    #[test]
    fn download_immediately_toggles_are_mutually_exclusive() {
        run_with_test_state(|mut state| {
            assert!(!state.download_immediately_video);
            assert!(!state.download_immediately_audio);

            state.toggle_download_immediately_video();
            assert!(state.download_immediately_video);
            assert!(!state.download_immediately_audio);

            state.toggle_download_immediately_audio();
            assert!(!state.download_immediately_video);
            assert!(state.download_immediately_audio);

            state.toggle_download_immediately_audio();
            assert!(!state.download_immediately_video);
            assert!(!state.download_immediately_audio);

            // reset_for_open also enforces mutual exclusivity
            let mut settings = AppSettings::default();
            settings.previous_download.download_immediately_as_video = true;
            settings.previous_download.download_immediately_as_audio = true;
            state.reset_for_open(&settings, None);
            assert!(state.download_immediately_video);
            assert!(!state.download_immediately_audio);
        });
    }

    #[test]
    fn playlist_reverse_order_numbering_m3u_and_timeframe_in_build_submit_requests() {
        run_with_test_state(|mut state| {
            let mut settings = AppSettings::default();
            settings.download_dir = PathBuf::from("C:/Downloads");
            settings.post_processor_arguments.push(PostProcessorArgument {
                name: "FastCopy".to_string(),
                post_processor: PostProcessor::Merger,
                executable: PpExecutable::FFmpeg,
                args: "-c copy".to_string(),
            });
            let strings = Strings::for_lang(Language::English);

            let pl = PlaylistInfo {
                title: "Course".to_string(),
                url: "https://example.com/pl".to_string(),
                thumbnail_url: None,
                items: vec![
                    MediaInfo {
                        id: "1".to_string(),
                        url: "https://example.com/v1".to_string(),
                        title: "Intro".to_string(),
                        duration_secs: Some(100),
                        subtitles: vec![SubtitleLanguage {
                            code: "ar".to_string(),
                            name: "Arabic".to_string(),
                            is_auto_generated: false,
                        }],
                        ..Default::default()
                    },
                    MediaInfo {
                        id: "2".to_string(),
                        url: "https://example.com/pl".to_string(),
                        title: "Middle".to_string(),
                        duration_secs: Some(200),
                        ..Default::default()
                    },
                    MediaInfo {
                        id: "3".to_string(),
                        url: "https://example.com/v3".to_string(),
                        title: "Outro".to_string(),
                        duration_secs: Some(150),
                        ..Default::default()
                    },
                ],
                subtitles: vec![SubtitleLanguage {
                    code: "ar".to_string(),
                    name: "Arabic".to_string(),
                    is_auto_generated: false,
                }],
                failed_urls: Vec::new(),
            };

            state.apply_discovery_result(DiscoveryResult::Playlist(pl), &settings, strings);
            // Deselect item 1 ("Middle")
            state.selected_playlist_items[1] = false;
            state.playlist_reverse_order = true;
            state.playlist_number_titles = true;
            state.playlist_export_m3u = true;
            state.playlist_resolution_height = Some(1080);
            state.playlist_audio_bitrate_kbps = Some(192);
            state.selected_subtitles = vec!["ar".to_string()];
            state.selected_pp_arg_name = Some("FastCopy".to_string());
            state.playlist_start_times[2] = "00:00:10".to_string();
            state.playlist_end_times[2] = "00:01:00".to_string();

            let (reqs, m3u) = state.build_submit_requests(&settings, &[]).unwrap();
            assert_eq!(reqs.len(), 2);
            // Reversed order: Outro first (orig pos 3), Intro second (orig pos 1)
            assert_eq!(reqs[0].url, "https://example.com/v3");
            assert_eq!(reqs[0].playlist_position, Some(3));
            assert!(!reqs[0].requires_playlist_items);
            assert_eq!(reqs[0].custom_filename.as_deref(), Some("01 - Outro"));
            assert_eq!(reqs[0].title, "01 - Outro");
            assert_eq!(
                reqs[0].time_frame,
                TimeFrame::parse("00:00:10", "00:01:00", Some(150))
            );
            assert_eq!(reqs[0].post_processor_arg.as_ref().unwrap().name, "FastCopy");
            assert!(!reqs[0].export_description);

            assert_eq!(reqs[1].url, "https://example.com/v1");
            assert_eq!(reqs[1].playlist_position, Some(1));
            assert_eq!(reqs[1].custom_filename.as_deref(), Some("02 - Intro"));
            assert_eq!(reqs[1].subtitle_languages.len(), 1);
            assert_eq!(
                reqs[1].quality,
                QualityPreset::SuggestedVideoResolution {
                    height: Some(1080),
                    worst: false,
                    audio_bitrate_kbps: Some(192),
                    worst_audio: false,
                }
            );

            let (m3u_dir, m3u_title, m3u_reqs) = m3u.unwrap();
            assert_eq!(m3u_dir, PathBuf::from("C:/Downloads"));
            assert_eq!(m3u_title, "Course");
            assert_eq!(m3u_reqs.len(), 2);
        });
    }

    #[test]
    fn timeframe_validation_detects_malformed_and_out_of_duration_inputs() {
        run_with_test_state(|mut state| {
            let settings = AppSettings::default();
            let strings = Strings::for_lang(Language::English);
            let info = sample_media_info(vec![], true); // duration_secs = Some(125)
            state.apply_discovery_result(DiscoveryResult::Single(Box::new(info)), &settings, strings);

            // Empty -> valid, time_frame = None
            assert!(state.validate_single_timeframe());
            assert!(!state.timeframe_error);
            let (reqs, _) = state.build_submit_requests(&settings, &[]).unwrap();
            assert_eq!(reqs[0].time_frame, None);

            // Out of duration (> 125s) -> invalid
            state.start_time = "00:00:10".to_string();
            state.end_time = "00:03:00".to_string();
            assert!(!state.validate_single_timeframe());
            assert!(state.timeframe_error);
            assert!(state.build_submit_requests(&settings, &[]).is_none());

            // End <= start -> invalid
            state.start_time = "00:01:00".to_string();
            state.end_time = "00:00:30".to_string();
            assert!(!state.validate_single_timeframe());
            assert!(state.timeframe_error);

            // Valid range within 125s
            state.start_time = "00:00:10".to_string();
            state.end_time = "00:01:40".to_string();
            assert!(state.validate_single_timeframe());
            assert!(!state.timeframe_error);
            let (reqs, _) = state.build_submit_requests(&settings, &[]).unwrap();
            assert_eq!(
                reqs[0].time_frame,
                TimeFrame::parse("00:00:10", "00:01:40", Some(125))
            );
        });
    }

    #[test]
    fn subtitle_search_and_selection_filters_and_updates_selection() {
        run_with_test_state(|mut state| {
            let subs = vec![
                SubtitleLanguage {
                    code: "ar".to_string(),
                    name: "Arabic".to_string(),
                    is_auto_generated: false,
                },
                SubtitleLanguage {
                    code: "en".to_string(),
                    name: "English".to_string(),
                    is_auto_generated: true,
                },
                SubtitleLanguage {
                    code: "fr".to_string(),
                    name: "French".to_string(),
                    is_auto_generated: false,
                },
            ];

            state.subtitle_search = "arab".to_string();
            let filtered = filter_subtitles(&subs, &state.subtitle_search);
            assert_eq!(filtered.len(), 1);
            assert_eq!(filtered[0].code, "ar");

            state.select_all_subtitles(&subs);
            assert_eq!(state.selected_subtitles, vec!["ar"]);

            state.subtitle_search = "engl".to_string();
            state.select_all_subtitles(&subs);
            assert_eq!(state.selected_subtitles, vec!["ar", "en"]);

            state.deselect_all_subtitles(&subs);
            assert_eq!(state.selected_subtitles, vec!["ar"]);

            state.toggle_subtitle("fr");
            assert_eq!(state.selected_subtitles, vec!["ar", "fr"]);
            state.toggle_subtitle("ar");
            assert_eq!(state.selected_subtitles, vec!["fr"]);

            // Verify subtitle propagation in single-item build_submit_requests
            let settings = AppSettings::default();
            let strings = Strings::for_lang(Language::English);
            let mut info = sample_media_info(vec![], true);
            info.subtitles = subs;
            state.apply_discovery_result(DiscoveryResult::Single(Box::new(info)), &settings, strings);
            state.selected_subtitles = vec!["ar".to_string(), "fr".to_string()];
            let (reqs, m3u) = state.build_submit_requests(&settings, &[]).unwrap();
            assert!(m3u.is_none());
            assert_eq!(reqs.len(), 1);
            let codes: Vec<&str> = reqs[0]
                .subtitle_languages
                .iter()
                .map(|s| s.code.as_str())
                .collect();
            assert_eq!(codes, vec!["ar", "fr"]);
        });
    }

    #[test]
    fn credential_resolution_supports_keyring_and_manual_inputs() {
        run_with_test_state(|mut state| {
            let keyring = vec![CredentialEntry {
                id: "cred-1".to_string(),
                name: "Site Account".to_string(),
                url: "https://example.com".to_string(),
                username: "saved_user".to_string(),
                password: "saved_pass".to_string(),
            }];

            state.use_authentication = false;
            state.manual_username = "manual_u".to_string();
            state.manual_password = "manual_p".to_string();
            assert_eq!(state.resolve_credential(&keyring), None);

            state.use_authentication = true;
            assert_eq!(
                state.resolve_credential(&keyring),
                Some(CredentialPair {
                    username: "manual_u".to_string(),
                    password: "manual_p".to_string(),
                })
            );

            state.selected_credential_id = Some("cred-1".to_string());
            assert_eq!(
                state.resolve_credential(&keyring),
                Some(CredentialPair {
                    username: "saved_user".to_string(),
                    password: "saved_pass".to_string(),
                })
            );
        });
    }

    #[test]
    fn resolved_single_quality_uses_video_with_audio_and_never_audio_only_for_video_types() {
        run_with_test_state(|mut state| {
            let settings = AppSettings::default();
            let strings = Strings::for_lang(Language::English);
            let info = sample_media_info(
                vec![
                    sample_format("137", Some(1080), "mp4", true, false, Some(30.0)),
                    sample_format("140", None, "m4a", false, true, None),
                ],
                true,
            );
            state.apply_discovery_result(DiscoveryResult::Single(Box::new(info)), &settings, strings);
            state.file_type = MediaFileType::Mp4;
            state.selected_video_ix = 0; // BestVideo

            // Specific audio stream -> VideoWithAudio, NEVER AudioOnly
            let specific_ix = state
                .audio_choices
                .iter()
                .position(|c| {
                    matches!(
                        &c.preset,
                        QualityPreset::AudioOnly {
                            format_id: Some(id),
                            ..
                        } if id == "140"
                    )
                })
                .unwrap();
            state.selected_audio_ix = specific_ix;
            let (reqs, _) = state.build_submit_requests(&settings, &[]).unwrap();
            assert_eq!(
                reqs[0].quality,
                QualityPreset::VideoWithAudio {
                    video_format_id: None,
                    audio_format_id: Some("140".to_string()),
                    worst_video: false,
                    worst_audio: false,
                    has_muxed_audio: false,
                    label: String::new(),
                }
            );

            // WorstAudio -> VideoWithAudio { worst_audio: true }
            let worst_ix = state
                .audio_choices
                .iter()
                .position(|c| {
                    matches!(
                        &c.preset,
                        QualityPreset::SuggestedVideoResolution {
                            worst_audio: true,
                            ..
                        }
                    )
                })
                .unwrap();
            state.selected_audio_ix = worst_ix;
            let (reqs_worst, _) = state.build_submit_requests(&settings, &[]).unwrap();
            assert_eq!(
                reqs_worst[0].quality,
                QualityPreset::VideoWithAudio {
                    video_format_id: None,
                    audio_format_id: None,
                    worst_video: false,
                    worst_audio: true,
                    has_muxed_audio: false,
                    label: String::new(),
                }
            );
        });
    }

    #[test]
    fn batch_suggested_save_folder_propagates_to_single_and_playlist_requests() {
        run_with_test_state(|mut state| {
            let mut settings = AppSettings::default();
            settings.download_dir = PathBuf::from("C:/DefaultDownloads");
            let strings = Strings::for_lang(Language::English);

            let mut single = sample_media_info(vec![], true);
            single.suggested_save_folder = Some(PathBuf::from("D:/BatchSingle"));
            state.apply_discovery_result(
                DiscoveryResult::Single(Box::new(single)),
                &settings,
                strings,
            );
            assert_eq!(state.save_folder, PathBuf::from("D:/BatchSingle"));
            let (single_reqs, _) = state.build_submit_requests(&settings, &[]).unwrap();
            assert_eq!(single_reqs[0].save_dir, PathBuf::from("D:/BatchSingle"));
            assert_eq!(
                single_reqs[0].suggested_save_folder.as_deref(),
                Some(PathBuf::from("D:/BatchSingle").as_path())
            );

            let mut item1 = sample_media_info(vec![], true);
            item1.url = "https://example.com/1".to_string();
            item1.suggested_save_folder = Some(PathBuf::from("E:/Item1Dir"));
            let mut item2 = sample_media_info(vec![], true);
            item2.url = "https://example.com/2".to_string();
            item2.suggested_save_folder = None;

            let pl = PlaylistInfo {
                title: "Batch".to_string(),
                url: "C:/batch.txt".to_string(),
                thumbnail_url: None,
                items: vec![item1, item2],
                subtitles: Vec::new(),
                failed_urls: Vec::new(),
            };
            state.reset_for_open(&settings, None);
            state.apply_discovery_result(DiscoveryResult::Playlist(pl), &settings, strings);
            let (pl_reqs, _) = state.build_submit_requests(&settings, &[]).unwrap();
            assert_eq!(pl_reqs[0].save_dir, PathBuf::from("E:/Item1Dir"));
            assert_eq!(
                pl_reqs[0].suggested_save_folder.as_deref(),
                Some(PathBuf::from("E:/Item1Dir").as_path())
            );
            assert_eq!(pl_reqs[1].save_dir, PathBuf::from("C:/DefaultDownloads"));
            assert_eq!(pl_reqs[1].suggested_save_folder, None);
        });
    }

    #[test]
    fn playlist_worst_resolution_and_worst_audio_flow_into_suggested_preset() {
        run_with_test_state(|mut state| {
            let settings = AppSettings::default();
            let strings = Strings::for_lang(Language::English);
            let pl = PlaylistInfo {
                title: "Playlist".to_string(),
                url: "https://example.com/pl".to_string(),
                thumbnail_url: None,
                items: vec![sample_media_info(vec![], true)],
                subtitles: Vec::new(),
                failed_urls: Vec::new(),
            };
            state.apply_discovery_result(DiscoveryResult::Playlist(pl), &settings, strings);
            state.file_type = MediaFileType::Mp4;
            state.playlist_resolution_height = Some(1080);
            state.playlist_worst_resolution = true;
            state.playlist_audio_bitrate_kbps = Some(320);
            state.playlist_worst_audio = true;

            let (reqs, _) = state.build_submit_requests(&settings, &[]).unwrap();
            assert_eq!(
                reqs[0].quality,
                QualityPreset::SuggestedVideoResolution {
                    height: None,
                    worst: true,
                    audio_bitrate_kbps: None,
                    worst_audio: true,
                }
            );
        });
    }

    #[test]
    fn sync_auto_credential_selects_clears_and_respects_user_override() {
        run_with_test_state(|mut state| {
            let entries = vec![
                CredentialEntry {
                    id: "cred-blank".to_string(),
                    name: "Blank".to_string(),
                    url: "".to_string(),
                    username: "blank_u".to_string(),
                    password: "blank_p".to_string(),
                },
                CredentialEntry {
                    id: "cred-vimeo".to_string(),
                    name: "Vimeo".to_string(),
                    url: "https://vimeo.com".to_string(),
                    username: "vimeo_u".to_string(),
                    password: "vimeo_p".to_string(),
                },
                CredentialEntry {
                    id: "cred-other".to_string(),
                    name: "Other".to_string(),
                    url: "https://other.org".to_string(),
                    username: "other_u".to_string(),
                    password: "other_p".to_string(),
                },
            ];
            state.available_credentials = entries;

            // 1. Auto-selects matching credential when auto_use is true
            state.url_input = "https://www.vimeo.com/12345".to_string();
            state.sync_auto_credential(true);
            assert!(state.use_authentication);
            assert_eq!(state.selected_credential_id.as_deref(), Some("cred-vimeo"));

            // 2. Auto-clears when URL changes to a non-matching site
            state.url_input = "https://unrelated.net/video".to_string();
            state.sync_auto_credential(true);
            assert!(!state.use_authentication);
            assert_eq!(state.selected_credential_id, None);

            // 3. Respects manual user override (both turning auth OFF and picking another credential)
            state.url_input = "https://vimeo.com/999".to_string();
            state.sync_auto_credential(true);
            assert!(state.use_authentication);
            assert_eq!(state.selected_credential_id.as_deref(), Some("cred-vimeo"));

            // User manually turns auth OFF
            state.auth_user_override = true;
            state.use_authentication = false;
            state.sync_auto_credential(true);
            assert!(!state.use_authentication);

            // User manually picks a different credential
            state.use_authentication = true;
            state.selected_credential_id = Some("cred-other".to_string());
            state.url_input = "https://unrelated.net/video".to_string();
            state.sync_auto_credential(true);
            assert!(state.use_authentication);
            assert_eq!(state.selected_credential_id.as_deref(), Some("cred-other"));

            // Disabled setting does not auto-select
            state.auth_user_override = false;
            state.use_authentication = false;
            state.selected_credential_id = None;
            state.url_input = "https://vimeo.com/123".to_string();
            state.sync_auto_credential(false);
            assert!(!state.use_authentication);
            assert_eq!(state.selected_credential_id, None);
        });
    }

    #[test]
    fn build_submit_requests_resolves_per_entry_credentials_for_mixed_batch() {
        run_with_test_state(|mut state| {
            let settings = AppSettings::default();
            let strings = Strings::for_lang(Language::English);
            let entries = vec![
                CredentialEntry {
                    id: "c1".to_string(),
                    name: "Site A".to_string(),
                    url: "https://site-a.com".to_string(),
                    username: "user_a".to_string(),
                    password: "pass_a".to_string(),
                },
                CredentialEntry {
                    id: "c2".to_string(),
                    name: "Site B".to_string(),
                    url: "https://site-b.org".to_string(),
                    username: "user_b".to_string(),
                    password: "pass_b".to_string(),
                },
            ];
            let mut item1 = sample_media_info(vec![], true);
            item1.url = "https://sub.site-a.com/watch/1".to_string();
            let mut item2 = sample_media_info(vec![], true);
            item2.url = "https://www.site-b.org/video/2".to_string();
            let mut item3 = sample_media_info(vec![], true);
            item3.url = "https://notsite-a.com/video/3".to_string();

            let pl = PlaylistInfo {
                title: "Mixed Batch".to_string(),
                url: "C:/batch.txt".to_string(),
                thumbnail_url: None,
                items: vec![item1, item2, item3],
                subtitles: Vec::new(),
                failed_urls: Vec::new(),
            };
            state.apply_discovery_result(DiscoveryResult::Playlist(pl), &settings, strings);

            let (reqs, _) = state.build_submit_requests(&settings, &entries).unwrap();
            assert_eq!(reqs.len(), 3);
            assert_eq!(
                reqs[0].credential.as_ref().map(|c| c.username.as_str()),
                Some("user_a")
            );
            assert_eq!(
                reqs[1].credential.as_ref().map(|c| c.username.as_str()),
                Some("user_b")
            );
            assert!(reqs[2].credential.is_none());
        });
    }
}
