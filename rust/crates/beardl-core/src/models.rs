use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Language {
    #[default]
    Arabic,
    English,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum HistoryLength {
    Never,
    OneDay,
    #[default]
    OneWeek,
    OneMonth,
    ThreeMonths,
    SixMonths,
    OneYear,
    Forever,
}

impl HistoryLength {
    pub fn days(self) -> Option<i64> {
        match self {
            Self::Never => Some(0),
            Self::OneDay => Some(1),
            Self::OneWeek => Some(7),
            Self::OneMonth => Some(30),
            Self::ThreeMonths => Some(90),
            Self::SixMonths => Some(180),
            Self::OneYear => Some(365),
            Self::Forever => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum MediaFileType {
    #[default]
    Video,
    Mp4,
    Webm,
    Mkv,
    Mov,
    Avi,
    Audio,
    Mp3,
    M4a,
    Opus,
    Flac,
    Wav,
    Ogg,
}

impl MediaFileType {
    pub const ALL: [MediaFileType; 13] = [
        Self::Video,
        Self::Mp4,
        Self::Webm,
        Self::Mkv,
        Self::Mov,
        Self::Avi,
        Self::Audio,
        Self::Mp3,
        Self::M4a,
        Self::Opus,
        Self::Flac,
        Self::Wav,
        Self::Ogg,
    ];

    pub fn dot_extension(self) -> &'static str {
        match self {
            Self::Video | Self::Audio => "",
            Self::Mp4 => ".mp4",
            Self::Webm => ".webm",
            Self::Mkv => ".mkv",
            Self::Mov => ".mov",
            Self::Avi => ".avi",
            Self::Mp3 => ".mp3",
            Self::M4a => ".m4a",
            Self::Opus => ".opus",
            Self::Flac => ".flac",
            Self::Wav => ".wav",
            Self::Ogg => ".ogg",
        }
    }

    pub fn ext_no_dot(self) -> &'static str {
        match self {
            Self::Video | Self::Audio => "",
            Self::Mp4 => "mp4",
            Self::Webm => "webm",
            Self::Mkv => "mkv",
            Self::Mov => "mov",
            Self::Avi => "avi",
            Self::Mp3 => "mp3",
            Self::M4a => "m4a",
            Self::Opus => "opus",
            Self::Flac => "flac",
            Self::Wav => "wav",
            Self::Ogg => "ogg",
        }
    }

    pub fn is_generic(self) -> bool {
        matches!(self, Self::Video | Self::Audio)
    }

    pub fn is_audio(self) -> bool {
        matches!(
            self,
            Self::Audio | Self::Mp3 | Self::M4a | Self::Opus | Self::Flac | Self::Wav | Self::Ogg
        )
    }

    pub fn is_video(self) -> bool {
        matches!(
            self,
            Self::Video | Self::Mp4 | Self::Webm | Self::Mkv | Self::Mov | Self::Avi
        )
    }

    pub fn supports_thumbnails(self) -> bool {
        matches!(
            self,
            Self::Mp4
                | Self::Mkv
                | Self::Mov
                | Self::Mp3
                | Self::M4a
                | Self::Opus
                | Self::Flac
                | Self::Ogg
        )
    }

    pub fn should_recode(self) -> bool {
        matches!(self, Self::Webm | Self::Mov | Self::Avi)
    }

    pub fn supports_subtitle_format(self, format: SubtitleFormat) -> bool {
        match format {
            SubtitleFormat::Any | SubtitleFormat::Vtt => self.is_video() && self != Self::Avi,
            SubtitleFormat::Srt => self.is_video() && !matches!(self, Self::Webm | Self::Avi),
            SubtitleFormat::Ass => self != Self::Mkv,
            SubtitleFormat::Lrc => self.is_audio(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum VideoCodec {
    #[default]
    Any,
    Vp9,
    Av01,
    H264,
    H265,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum AudioCodec {
    #[default]
    Any,
    Flac,
    Wav,
    Opus,
    Aac,
    Mp4a,
    Mp3,
    Vorbis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum FrameRate {
    #[default]
    Any,
    Fps24,
    Fps30,
    Fps60,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum SubtitleFormat {
    #[default]
    Any,
    Vtt,
    Srt,
    Ass,
    Lrc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Browser {
    #[default]
    None,
    Brave,
    Chrome,
    Chromium,
    Edge,
    Firefox,
    Opera,
    Vivaldi,
    Whale,
}

impl Browser {
    pub fn as_ytdlp_arg(self) -> Option<&'static str> {
        match self {
            Self::None => Option::None,
            Self::Brave => Some("brave"),
            Self::Chrome => Some("chrome"),
            Self::Chromium => Some("chromium"),
            Self::Edge => Some("edge"),
            Self::Firefox => Some("firefox"),
            Self::Opera => Some("opera"),
            Self::Vivaldi => Some("vivaldi"),
            Self::Whale => Some("whale"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum PostProcessor {
    #[default]
    None,
    Merger,
    ModifyChapters,
    SplitChapters,
    ExtractAudio,
    VideoRemuxer,
    VideoConverter,
    Metadata,
    EmbedSubtitle,
    EmbedThumbnail,
    SubtitlesConverter,
    ThumbnailsConverter,
    FixupStretched,
    FixupM4a,
    FixupM3u8,
    FixupTimestamp,
    FixupDuration,
}

impl PostProcessor {
    fn as_ytdlp_str(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Merger => "Merger",
            Self::ModifyChapters => "ModifyChapters",
            Self::SplitChapters => "SplitChapters",
            Self::ExtractAudio => "ExtractAudio",
            Self::VideoRemuxer => "VideoRemuxer",
            Self::VideoConverter => "VideoConverter",
            Self::Metadata => "Metadata",
            Self::EmbedSubtitle => "EmbedSubtitle",
            Self::EmbedThumbnail => "EmbedThumbnail",
            Self::SubtitlesConverter => "SubtitlesConverter",
            Self::ThumbnailsConverter => "ThumbnailsConverter",
            Self::FixupStretched => "FixupStretched",
            Self::FixupM4a => "FixupM4a",
            Self::FixupM3u8 => "FixupM3u8",
            Self::FixupTimestamp => "FixupTimestamp",
            Self::FixupDuration => "FixupDuration",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum PpExecutable {
    #[default]
    None,
    AtomicParsley,
    FFmpeg,
    FFprobe,
}

impl PpExecutable {
    fn as_ytdlp_str(self) -> &'static str {
        match self {
            Self::None => "",
            Self::AtomicParsley => "AtomicParsley",
            Self::FFmpeg => "ffmpeg",
            Self::FFprobe => "ffprobe",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostProcessorArgument {
    pub name: String,
    pub post_processor: PostProcessor,
    pub executable: PpExecutable,
    pub args: String,
}

impl PostProcessorArgument {
    pub fn to_ytdlp_arg(&self) -> String {
        let pp = self.post_processor.as_ytdlp_str();
        let exe = self.executable.as_ytdlp_str();
        match (self.post_processor, self.executable) {
            (PostProcessor::None, PpExecutable::None) => self.args.clone(),
            (PostProcessor::None, _) => format!("{exe}:{}", self.args),
            (_, PpExecutable::None) => format!("{pp}:{}", self.args),
            _ => format!("{pp}+{exe}:{}", self.args),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubtitleLanguage {
    pub code: String,
    pub name: String,
    pub is_auto_generated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TimeFrame {
    pub start_secs: u64,
    pub end_secs: u64,
}

impl TimeFrame {
    pub fn parse(start: &str, end: &str, duration_secs: Option<u64>) -> Option<Self> {
        let start_secs = parse_time_component(start)?;
        let end_secs = parse_time_component(end)?;
        if end_secs <= start_secs {
            return None;
        }
        if let Some(d) = duration_secs
            && (d == 0 || end_secs > d)
        {
            return None;
        }
        Some(Self {
            start_secs,
            end_secs,
        })
    }

    pub fn start_hms(&self) -> String {
        format_hms(self.start_secs)
    }

    pub fn end_hms(&self) -> String {
        format_hms(self.end_secs)
    }

    pub fn duration_secs(&self) -> u64 {
        self.end_secs.saturating_sub(self.start_secs)
    }

    pub fn duration_hms(&self) -> String {
        format_hms(self.duration_secs())
    }
}

fn parse_digits(part: &str) -> Option<u64> {
    if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

fn parse_time_component(raw: &str) -> Option<u64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<&str> = trimmed.split(':').collect();
    match parts.as_slice() {
        [mm, ss] => {
            let m = parse_digits(mm)?;
            let s = parse_digits(ss)?;
            if s >= 60 {
                return None;
            }
            m.checked_mul(60)?.checked_add(s)
        }
        [hh, mm, ss] => {
            let h = parse_digits(hh)?;
            let m = parse_digits(mm)?;
            let s = parse_digits(ss)?;
            if m >= 60 || s >= 60 {
                return None;
            }
            h.checked_mul(3600)?
                .checked_add(m.checked_mul(60)?)?
                .checked_add(s)
        }
        _ => None,
    }
}

fn format_hms(total_secs: u64) -> String {
    let hours = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    format!("{hours:02}:{mins:02}:{secs:02}")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CredentialPair {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PreviousDownloadOptions {
    pub save_folder: Option<PathBuf>,
    pub file_type: MediaFileType,
    pub split_chapters: bool,
    pub exclude_from_history: bool,
    pub number_titles: bool,
    pub reverse_download_order: bool,
    pub export_m3u: bool,
    pub download_immediately_as_video: bool,
    pub download_immediately_as_audio: bool,
}

impl Default for PreviousDownloadOptions {
    fn default() -> Self {
        Self {
            save_folder: None,
            file_type: MediaFileType::Mp4,
            split_chapters: false,
            exclude_from_history: false,
            number_titles: false,
            reverse_download_order: false,
            export_m3u: false,
            download_immediately_as_video: false,
            download_immediately_as_audio: false,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_false() -> bool {
    false
}

fn default_history_length() -> HistoryLength {
    HistoryLength::OneWeek
}

fn default_download_dir() -> PathBuf {
    dirs::download_dir().unwrap_or_else(|| PathBuf::from("."))
}

fn default_max_concurrent() -> usize {
    3
}

fn default_limit_characters() -> bool {
    cfg!(windows)
}

fn default_speed_limit_kib() -> u32 {
    1024
}

fn default_aria_max_connections() -> u32 {
    16
}

fn default_aria_min_split_size() -> u32 {
    20
}

fn default_postprocessing_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .max(1)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    // UI
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default = "default_false")]
    pub prevent_suspend: bool,
    #[serde(default = "default_false")]
    pub allow_preview_updates: bool,
    #[serde(default = "default_history_length")]
    pub history_length: HistoryLength,
    #[serde(default = "default_true")]
    pub history_sort_newest: bool,

    // Downloads
    #[serde(default = "default_download_dir")]
    pub download_dir: PathBuf,
    #[serde(default = "default_false")]
    pub fast_download: bool,
    #[serde(default = "default_false")]
    pub simplified_mode: bool,
    #[serde(default = "default_true")]
    pub warn_before_duplicate_download: bool,
    #[serde(default = "default_true")]
    pub auto_use_keyring_credentials: bool,
    #[serde(default = "default_max_concurrent")]
    pub max_concurrent_downloads: usize,
    #[serde(default = "default_true")]
    pub overwrite_existing_files: bool,
    #[serde(default = "default_limit_characters")]
    pub limit_characters: bool,
    #[serde(default = "default_true")]
    pub include_media_id_in_title: bool,
    #[serde(default = "default_true")]
    pub include_auto_generated_subtitles: bool,
    #[serde(default = "default_true")]
    pub include_super_resolutions: bool,
    #[serde(default)]
    pub preferred_audio_language: String,
    #[serde(default = "default_true")]
    pub keep_original_audio_with_preferred: bool,
    #[serde(default)]
    pub preferred_subtitle_language: String,
    #[serde(default)]
    pub preferred_video_codec: VideoCodec,
    #[serde(default)]
    pub preferred_audio_codec: AudioCodec,
    #[serde(default)]
    pub preferred_subtitle_format: SubtitleFormat,
    #[serde(default)]
    pub preferred_frame_rate: FrameRate,

    // Downloader
    #[serde(default = "default_true")]
    pub use_part_files: bool,
    #[serde(default = "default_false")]
    pub youtube_sponsor_block: bool,
    #[serde(default = "default_false")]
    pub limit_speed: bool,
    #[serde(default = "default_speed_limit_kib")]
    pub speed_limit_kib: u32,
    #[serde(default)]
    pub proxy_url: String,
    #[serde(default)]
    pub cookies_path: Option<PathBuf>,
    #[serde(default)]
    pub cookies_browser: Browser,
    #[serde(default = "default_false")]
    pub use_aria: bool,
    #[serde(default = "default_aria_max_connections")]
    pub aria_max_connections_per_server: u32,
    #[serde(default = "default_aria_min_split_size")]
    pub aria_min_split_size_mib: u32,
    #[serde(default)]
    pub ytdlp_discovery_args: String,
    #[serde(default)]
    pub ytdlp_download_args: String,
    #[serde(default)]
    pub ytdlp_path: Option<PathBuf>,
    #[serde(default)]
    pub ffmpeg_path: Option<PathBuf>,
    #[serde(default)]
    pub deno_path: Option<PathBuf>,
    #[serde(default)]
    pub aria2c_path: Option<PathBuf>,

    // Converter
    #[serde(default = "default_false")]
    pub translate_metadata_and_chapters: bool,
    #[serde(default = "default_true")]
    pub embed_metadata: bool,
    #[serde(default = "default_false")]
    pub remove_source_data: bool,
    #[serde(default = "default_false")]
    pub embed_thumbnails: bool,
    #[serde(default = "default_false")]
    pub crop_audio_thumbnails: bool,
    #[serde(default = "default_false")]
    pub embed_chapters: bool,
    #[serde(default = "default_true")]
    pub embed_subtitles: bool,
    #[serde(default = "default_postprocessing_threads")]
    pub postprocessing_threads: usize,
    #[serde(default)]
    pub post_processor_arguments: Vec<PostProcessorArgument>,

    #[serde(default = "default_true")]
    pub show_disclaimer_on_startup: bool,
    #[serde(default)]
    pub window_width: Option<u32>,
    #[serde(default)]
    pub window_height: Option<u32>,
    #[serde(default)]
    pub window_maximized: bool,

    // Memory
    #[serde(default)]
    pub previous_download: PreviousDownloadOptions,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: Language::Arabic,
            theme: ThemeMode::System,
            prevent_suspend: false,
            allow_preview_updates: false,
            history_length: HistoryLength::OneWeek,
            history_sort_newest: true,

            download_dir: default_download_dir(),
            fast_download: false,
            simplified_mode: false,
            warn_before_duplicate_download: true,
            auto_use_keyring_credentials: true,
            max_concurrent_downloads: default_max_concurrent(),
            overwrite_existing_files: true,
            limit_characters: default_limit_characters(),
            include_media_id_in_title: true,
            include_auto_generated_subtitles: true,
            include_super_resolutions: true,
            preferred_audio_language: String::new(),
            keep_original_audio_with_preferred: true,
            preferred_subtitle_language: String::new(),
            preferred_video_codec: VideoCodec::Any,
            preferred_audio_codec: AudioCodec::Any,
            preferred_subtitle_format: SubtitleFormat::Any,
            preferred_frame_rate: FrameRate::Any,

            use_part_files: true,
            youtube_sponsor_block: false,
            limit_speed: false,
            speed_limit_kib: default_speed_limit_kib(),
            proxy_url: String::new(),
            cookies_path: None,
            cookies_browser: Browser::None,
            use_aria: false,
            aria_max_connections_per_server: default_aria_max_connections(),
            aria_min_split_size_mib: default_aria_min_split_size(),
            ytdlp_discovery_args: String::new(),
            ytdlp_download_args: String::new(),
            ytdlp_path: None,
            ffmpeg_path: None,
            deno_path: None,
            aria2c_path: None,

            translate_metadata_and_chapters: false,
            embed_metadata: true,
            remove_source_data: false,
            embed_thumbnails: false,
            crop_audio_thumbnails: false,
            embed_chapters: false,
            embed_subtitles: true,
            postprocessing_threads: default_postprocessing_threads(),
            post_processor_arguments: Vec::new(),

            show_disclaimer_on_startup: true,
            window_width: None,
            window_height: None,
            window_maximized: false,

            previous_download: PreviousDownloadOptions::default(),
        }
    }
}

fn clear_empty_path(opt: &mut Option<PathBuf>) {
    if opt.as_ref().is_some_and(|p| p.as_os_str().is_empty()) {
        *opt = None;
    }
}

impl AppSettings {
    pub fn normalized(mut self) -> Self {
        if self.download_dir.as_os_str().is_empty() {
            self.download_dir = default_download_dir();
        }
        self.max_concurrent_downloads = self.max_concurrent_downloads.clamp(1, 10);
        self.speed_limit_kib = self.speed_limit_kib.clamp(512, 10240);
        self.aria_max_connections_per_server = self.aria_max_connections_per_server.clamp(1, 16);
        self.aria_min_split_size_mib = self.aria_min_split_size_mib.clamp(1, 1024);
        let max_threads = default_postprocessing_threads();
        self.postprocessing_threads = self.postprocessing_threads.clamp(1, max_threads);

        clear_empty_path(&mut self.ytdlp_path);
        clear_empty_path(&mut self.ffmpeg_path);
        clear_empty_path(&mut self.deno_path);
        clear_empty_path(&mut self.aria2c_path);
        clear_empty_path(&mut self.cookies_path);
        clear_empty_path(&mut self.previous_download.save_folder);

        self.proxy_url = self.proxy_url.trim().to_string();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum QualityPreset {
    #[default]
    BestVideo,
    VideoFormat {
        format_id: String,
        has_audio: bool,
        label: String,
    },
    AudioOnly {
        format_id: Option<String>,
        ext: String,
    },
    SuggestedVideoResolution {
        height: Option<u32>,
        worst: bool,
        audio_bitrate_kbps: Option<u32>,
        worst_audio: bool,
    },
    VideoWithAudio {
        video_format_id: Option<String>,
        audio_format_id: Option<String>,
        worst_video: bool,
        worst_audio: bool,
        has_muxed_audio: bool,
        label: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormatOption {
    pub format_id: String,
    pub ext: String,
    pub resolution: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f32>,
    pub vcodec: Option<String>,
    pub acodec: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub format_note: Option<String>,
    #[serde(default)]
    pub language_preference: Option<i32>,
    pub filesize_bytes: Option<u64>,
    pub tbr_kbps: Option<f32>,
    pub is_video: bool,
    pub is_audio: bool,
}

impl FormatOption {
    pub fn is_muxed(&self) -> bool {
        self.is_video && self.is_audio
    }

    pub fn display_label(&self) -> String {
        let format_size = |bytes: u64| -> String {
            const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
            const MIB: f64 = 1024.0 * 1024.0;
            if bytes as f64 >= GIB {
                format!("{:.2} GiB", bytes as f64 / GIB)
            } else if bytes as f64 >= MIB {
                format!("{:.2} MiB", bytes as f64 / MIB)
            } else if bytes >= 1024 {
                format!("{:.2} KiB", bytes as f64 / 1024.0)
            } else {
                format!("{bytes} B")
            }
        };

        let codec_label = |raw: &str| -> Option<&'static str> {
            let lower = raw.to_ascii_lowercase();
            if lower.contains("av01") {
                Some("AV1")
            } else if lower.contains("vp09") || lower.contains("vp9") {
                Some("VP9")
            } else if lower.contains("hevc")
                || lower.contains("h265")
                || lower.contains("hev1")
                || lower.contains("dvh1")
            {
                Some("H.265")
            } else if lower.contains("avc1") || lower.contains("h264") {
                Some("H.264")
            } else if lower.contains("flac") || lower.contains("alac") {
                Some("FLAC")
            } else if lower.contains("wav") || lower.contains("pcm") || lower.contains("aiff") {
                Some("WAV")
            } else if lower.contains("opus") {
                Some("OPUS")
            } else if lower.contains("vorbis") {
                Some("Vorbis")
            } else if lower.contains("aac") {
                Some("AAC")
            } else if lower.contains("mp4a") {
                Some("MP4A")
            } else if lower.contains("mp3") {
                Some("MP3")
            } else {
                None
            }
        };

        let lang_label = |f: &FormatOption| -> Option<String> {
            let lang = f.language.as_deref().map(str::trim).filter(|s| !s.is_empty())?;
            let note_lower = f
                .format_note
                .as_deref()
                .map(|n| n.to_ascii_lowercase())
                .unwrap_or_default();
            if note_lower.contains("original") {
                Some(format!("{lang} (original)"))
            } else if note_lower.contains("dubbed") {
                Some(format!("{lang} (dubbed)"))
            } else {
                Some(lang.to_string())
            }
        };

        let mut parts = Vec::new();
        if self.is_audio && !self.is_video {
            if let Some(tbr) = self.tbr_kbps
                && tbr > 0.0
            {
                parts.push(format!("{:.0}k", tbr));
            }
            if let Some(lang) = lang_label(self) {
                parts.push(lang);
            }
            if let Some(c) = self.acodec.as_deref().and_then(codec_label) {
                parts.push(c.to_string());
            } else if !self.ext.is_empty() {
                parts.push(self.ext.to_uppercase());
            }
        } else {
            let res = self
                .resolution
                .clone()
                .or_else(|| self.height.map(|h| format!("{h}p")));
            if let Some(r) = res {
                parts.push(r);
            }
            if self.is_audio
                && let Some(lang) = lang_label(self)
            {
                parts.push(lang);
            }
            if let Some(c) = self.vcodec.as_deref().and_then(codec_label) {
                parts.push(c.to_string());
            } else if !self.ext.is_empty() {
                parts.push(self.ext.to_uppercase());
            }
            if let Some(fps) = self.fps
                && fps > 0.0
            {
                let rounded = fps.round() as u32;
                if matches!(rounded, 24 | 30 | 60) {
                    parts.push(format!("{rounded} FPS"));
                } else if fps > 30.5 {
                    parts.push(format!("{rounded} FPS"));
                }
            }
        }

        if let Some(bytes) = self.filesize_bytes
            && bytes > 0
        {
            parts.push(format_size(bytes));
        }

        if parts.is_empty() {
            self.format_id.clone()
        } else {
            format!("{} ({})", parts.join(" | "), self.format_id)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct MediaInfo {
    pub id: String,
    pub url: String,
    pub title: String,
    pub uploader: Option<String>,
    pub duration_secs: Option<u64>,
    pub thumbnail_url: Option<String>,
    pub formats: Vec<FormatOption>,
    pub has_video_formats: bool,
    pub has_audio_formats: bool,
    #[serde(default)]
    pub subtitles: Vec<SubtitleLanguage>,
    #[serde(default)]
    pub suggested_save_folder: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct PlaylistInfo {
    pub title: String,
    pub url: String,
    pub thumbnail_url: Option<String>,
    pub items: Vec<MediaInfo>,
    #[serde(default)]
    pub subtitles: Vec<SubtitleLanguage>,
    #[serde(default)]
    pub failed_urls: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DiscoveryResult {
    Single(Box<MediaInfo>),
    Playlist(PlaylistInfo),
}

impl DiscoveryResult {
    pub fn title(&self) -> &str {
        match self {
            Self::Single(media) => &media.title,
            Self::Playlist(playlist) => &playlist.title,
        }
    }

    pub fn url(&self) -> &str {
        match self {
            Self::Single(media) => &media.url,
            Self::Playlist(playlist) => &playlist.url,
        }
    }

    pub fn thumbnail_url(&self) -> Option<&str> {
        match self {
            Self::Single(media) => media.thumbnail_url.as_deref(),
            Self::Playlist(playlist) => playlist.thumbnail_url.as_deref(),
        }
    }

    pub fn items(&self) -> &[MediaInfo] {
        match self {
            Self::Single(media) => std::slice::from_ref(media.as_ref()),
            Self::Playlist(playlist) => &playlist.items,
        }
    }

    pub fn subtitles(&self) -> &[SubtitleLanguage] {
        match self {
            Self::Single(media) => &media.subtitles,
            Self::Playlist(playlist) => &playlist.subtitles,
        }
    }

    pub fn is_playlist(&self) -> bool {
        matches!(self, Self::Playlist(_))
    }

    pub fn failed_urls(&self) -> &[String] {
        match self {
            Self::Single(_) => &[],
            Self::Playlist(playlist) => &playlist.failed_urls,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DownloadId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadRequest {
    pub url: String,
    pub title: String,
    pub save_dir: PathBuf,
    pub quality: QualityPreset,
    pub file_type: MediaFileType,
    pub custom_filename: Option<String>,
    pub playlist_position: Option<usize>,
    pub requires_playlist_items: bool,
    pub subtitle_languages: Vec<SubtitleLanguage>,
    pub split_chapters: bool,
    pub export_description: bool,
    pub exclude_from_history: bool,
    pub time_frame: Option<TimeFrame>,
    #[serde(skip)]
    pub credential: Option<CredentialPair>,
    pub post_processor_arg: Option<PostProcessorArgument>,
    pub thumbnail_url: Option<String>,
    pub duration_secs: Option<u64>,
    pub suggested_save_folder: Option<PathBuf>,
    pub suggested_filename: Option<String>,
    pub use_best_quality: bool,
    #[serde(default)]
    pub secondary_audio_format_id: Option<String>,
    #[serde(default)]
    pub use_audio_multistreams: bool,
}

impl Default for DownloadRequest {
    fn default() -> Self {
        Self {
            url: String::new(),
            title: String::new(),
            save_dir: default_download_dir(),
            quality: QualityPreset::BestVideo,
            file_type: MediaFileType::Video,
            custom_filename: None,
            playlist_position: None,
            requires_playlist_items: false,
            subtitle_languages: Vec::new(),
            split_chapters: false,
            export_description: false,
            exclude_from_history: false,
            time_frame: None,
            credential: None,
            post_processor_arg: None,
            thumbnail_url: None,
            duration_secs: None,
            suggested_save_folder: None,
            suggested_filename: None,
            use_best_quality: false,
            secondary_audio_format_id: None,
            use_audio_multistreams: false,
        }
    }
}

impl DownloadRequest {
    pub fn basic(
        url: impl Into<String>,
        title: impl Into<String>,
        save_dir: impl Into<PathBuf>,
        quality: QualityPreset,
    ) -> Self {
        let file_type = match &quality {
            QualityPreset::AudioOnly { ext, .. } => match ext.to_ascii_lowercase().as_str() {
                "mp3" => MediaFileType::Mp3,
                "m4a" => MediaFileType::M4a,
                "opus" => MediaFileType::Opus,
                "flac" => MediaFileType::Flac,
                "wav" => MediaFileType::Wav,
                "ogg" => MediaFileType::Ogg,
                _ => MediaFileType::Audio,
            },
            _ => MediaFileType::Video,
        };
        Self {
            url: url.into(),
            title: title.into(),
            save_dir: save_dir.into(),
            quality,
            file_type,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DownloadFailureReason {
    ToolMissing { tool: String, path: String },
    StartFailed(String),
    ProcessExited { code: Option<i32>, detail: String },
    IoError(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DownloadStatus {
    Queued,
    Running,
    Paused,
    PostProcessing,
    Completed { output_path: Option<PathBuf> },
    Cancelled,
    Failed {
        reason: DownloadFailureReason,
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct DownloadProgress {
    pub percent: f32,
    pub speed_text: Option<String>,
    pub eta_text: Option<String>,
    pub downloaded_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DownloadEvent {
    Added {
        id: DownloadId,
        request: DownloadRequest,
    },
    StatusChanged {
        id: DownloadId,
        status: DownloadStatus,
    },
    Progress {
        id: DownloadId,
        progress: DownloadProgress,
    },
    Removed {
        id: DownloadId,
    },
    LogUpdated {
        id: DownloadId,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_length_days_mapping() {
        assert_eq!(HistoryLength::Never.days(), Some(0));
        assert_eq!(HistoryLength::OneDay.days(), Some(1));
        assert_eq!(HistoryLength::OneWeek.days(), Some(7));
        assert_eq!(HistoryLength::OneMonth.days(), Some(30));
        assert_eq!(HistoryLength::ThreeMonths.days(), Some(90));
        assert_eq!(HistoryLength::SixMonths.days(), Some(180));
        assert_eq!(HistoryLength::OneYear.days(), Some(365));
        assert_eq!(HistoryLength::Forever.days(), None);
    }

    #[test]
    fn media_file_type_helpers() {
        assert_eq!(MediaFileType::ALL.len(), 13);
        assert!(MediaFileType::Video.is_generic());
        assert!(MediaFileType::Audio.is_generic());
        assert!(!MediaFileType::Mp4.is_generic());
        assert_eq!(MediaFileType::Video.dot_extension(), "");
        assert_eq!(MediaFileType::Audio.ext_no_dot(), "");
        assert_eq!(MediaFileType::Mp4.dot_extension(), ".mp4");
        assert_eq!(MediaFileType::Opus.ext_no_dot(), "opus");

        assert!(MediaFileType::Mp4.is_video());
        assert!(!MediaFileType::Mp4.is_audio());
        assert!(MediaFileType::Flac.is_audio());
        assert!(!MediaFileType::Flac.is_video());

        assert!(MediaFileType::Mp4.supports_thumbnails());
        assert!(!MediaFileType::Webm.supports_thumbnails());
        assert!(!MediaFileType::Wav.supports_thumbnails());

        assert!(MediaFileType::Webm.should_recode());
        assert!(MediaFileType::Mov.should_recode());
        assert!(MediaFileType::Avi.should_recode());
        assert!(!MediaFileType::Mp4.should_recode());

        assert!(MediaFileType::Mp4.supports_subtitle_format(SubtitleFormat::Any));
        assert!(!MediaFileType::Avi.supports_subtitle_format(SubtitleFormat::Vtt));
        assert!(!MediaFileType::Webm.supports_subtitle_format(SubtitleFormat::Srt));
        assert!(MediaFileType::Mp4.supports_subtitle_format(SubtitleFormat::Srt));
        assert!(!MediaFileType::Mkv.supports_subtitle_format(SubtitleFormat::Ass));
        assert!(MediaFileType::Mp4.supports_subtitle_format(SubtitleFormat::Ass));
        assert!(MediaFileType::Mp3.supports_subtitle_format(SubtitleFormat::Lrc));
        assert!(!MediaFileType::Mp4.supports_subtitle_format(SubtitleFormat::Lrc));
    }

    #[test]
    fn browser_ytdlp_args() {
        assert_eq!(Browser::None.as_ytdlp_arg(), None);
        assert_eq!(Browser::Brave.as_ytdlp_arg(), Some("brave"));
        assert_eq!(Browser::Chrome.as_ytdlp_arg(), Some("chrome"));
        assert_eq!(Browser::Chromium.as_ytdlp_arg(), Some("chromium"));
        assert_eq!(Browser::Edge.as_ytdlp_arg(), Some("edge"));
        assert_eq!(Browser::Firefox.as_ytdlp_arg(), Some("firefox"));
        assert_eq!(Browser::Opera.as_ytdlp_arg(), Some("opera"));
        assert_eq!(Browser::Vivaldi.as_ytdlp_arg(), Some("vivaldi"));
        assert_eq!(Browser::Whale.as_ytdlp_arg(), Some("whale"));
    }

    #[test]
    fn post_processor_argument_formats_all_variants() {
        let bare = PostProcessorArgument {
            name: "bare".into(),
            post_processor: PostProcessor::None,
            executable: PpExecutable::None,
            args: "-c:v copy".into(),
        };
        assert_eq!(bare.to_ytdlp_arg(), "-c:v copy");

        let pp_only = PostProcessorArgument {
            name: "pp".into(),
            post_processor: PostProcessor::Merger,
            executable: PpExecutable::None,
            args: "-movflags +faststart".into(),
        };
        assert_eq!(pp_only.to_ytdlp_arg(), "Merger:-movflags +faststart");

        let exe_only = PostProcessorArgument {
            name: "exe".into(),
            post_processor: PostProcessor::None,
            executable: PpExecutable::FFmpeg,
            args: "-threads 4".into(),
        };
        assert_eq!(exe_only.to_ytdlp_arg(), "ffmpeg:-threads 4");

        let both = PostProcessorArgument {
            name: "both".into(),
            post_processor: PostProcessor::EmbedThumbnail,
            executable: PpExecutable::AtomicParsley,
            args: "--overWrite".into(),
        };
        assert_eq!(
            both.to_ytdlp_arg(),
            "EmbedThumbnail+AtomicParsley:--overWrite"
        );
    }

    #[test]
    fn time_frame_parsing_and_formatting() {
        let tf = TimeFrame::parse("00:01:30", "00:03:05", Some(200)).unwrap();
        assert_eq!(tf.start_secs, 90);
        assert_eq!(tf.end_secs, 185);
        assert_eq!(tf.duration_secs(), 95);
        assert_eq!(tf.start_hms(), "00:01:30");
        assert_eq!(tf.end_hms(), "00:03:05");
        assert_eq!(tf.duration_hms(), "00:01:35");

        let mmss = TimeFrame::parse("01:15", "02:30", None).unwrap();
        assert_eq!(mmss.start_secs, 75);
        assert_eq!(mmss.end_secs, 150);
        assert_eq!(mmss.start_hms(), "00:01:15");
        assert_eq!(mmss.end_hms(), "00:02:30");

        // Invalid ordering, duration bounds, and malformed values
        assert_eq!(TimeFrame::parse("00:02:00", "00:02:00", None), None);
        assert_eq!(TimeFrame::parse("00:03:00", "00:02:00", None), None);
        assert_eq!(TimeFrame::parse("00:00:10", "00:01:00", Some(50)), None);
        assert_eq!(TimeFrame::parse("00:00:10", "00:01:00", Some(0)), None);
        assert_eq!(TimeFrame::parse("00:75", "02:00", None), None);
        assert_eq!(TimeFrame::parse("+01:30", "02:00", None), None);
        assert_eq!(TimeFrame::parse("00:+10", "02:00", None), None);
        assert_eq!(TimeFrame::parse("", "02:00", None), None);
    }

    #[test]
    fn empty_download_dir_normalizes_to_default() {
        let settings = AppSettings {
            download_dir: PathBuf::new(),
            ..AppSettings::default()
        }
        .normalized();
        assert_eq!(settings.download_dir, default_download_dir());
    }

    #[test]
    fn previous_download_options_excludes_export_description_and_defaults_to_mp4() {
        let opts = PreviousDownloadOptions::default();
        assert_eq!(opts.file_type, MediaFileType::Mp4);
        let serialized = serde_json::to_string(&opts).unwrap();
        assert!(!serialized.contains("export_description"));
    }

    #[test]
    fn format_display_label_shows_language_codec_fps_and_size() {
        let audio = FormatOption {
            format_id: "140-en".to_string(),
            ext: "m4a".to_string(),
            resolution: None,
            width: None,
            height: None,
            fps: None,
            vcodec: None,
            acodec: Some("mp4a.40.2".to_string()),
            language: Some("en".to_string()),
            format_note: Some("English original".to_string()),
            language_preference: Some(10),
            filesize_bytes: Some(2 * 1024 * 1024),
            tbr_kbps: Some(128.0),
            is_video: false,
            is_audio: true,
        };
        assert_eq!(
            audio.display_label(),
            "128k | en (original) | MP4A | 2.00 MiB (140-en)"
        );

        let video = FormatOption {
            format_id: "399".to_string(),
            ext: "mp4".to_string(),
            resolution: Some("1080p".to_string()),
            width: Some(1920),
            height: Some(1080),
            fps: Some(60.0),
            vcodec: Some("av01.0.08M.08".to_string()),
            acodec: None,
            language: None,
            format_note: None,
            language_preference: None,
            filesize_bytes: Some(50 * 1024 * 1024),
            tbr_kbps: Some(2500.0),
            is_video: true,
            is_audio: false,
        };
        assert_eq!(
            video.display_label(),
            "1080p | AV1 | 60 FPS | 50.00 MiB (399)"
        );
    }
}
