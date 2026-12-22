use crate::batch::BatchFileEntry;
use crate::error::CoreError;
use crate::models::{
    AppSettings, AudioCodec, CredentialPair, DiscoveryResult, DownloadProgress, DownloadRequest,
    FormatOption, FrameRate, Language, MediaFileType, MediaInfo, PlaylistInfo, PostProcessor,
    PpExecutable, QualityPreset, SubtitleFormat, SubtitleLanguage, VideoCodec,
};
use crate::process::{
    configure_background_command, resolve_bundled_plugin_dirs, resolve_executable,
    split_command_line,
};
use crate::url_extract::extract_http_url;
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use tokio::process::Command;
use tokio::sync::Semaphore;

pub const PROGRESS_PREFIX: &str = "[BearDL:Progress]";
pub const YIELD_PROGRESS_PREFIX: &str = "[BearDL] Progress";
pub const FINAL_PATH_PREFIX: &str = "[BearDL:AfterMove]";
pub const FILE_PRINT_PREFIX: &str = "__BEARDL_FILE__";
pub const MAX_PLAYLIST_DEPTH: usize = 16;

const MAX_CONCURRENT_TAB_DISCOVERIES: usize = 4;

const CDN_EXTENSIONS: &[&str] = &[
    ".mp4", ".webm", ".mkv", ".m4v", ".m3u8", ".mpd", ".f4m", ".ism", ".ts", ".mp3", ".m4a",
    ".aac", ".ogg", ".opus", ".flac", ".wav",
];

fn is_direct_cdn_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let path_part = lower.split(['?', '#']).next().unwrap_or(&lower);
    CDN_EXTENSIONS.iter().any(|ext| path_part.ends_with(ext))
        || lower.contains(".m3u8")
        || lower.contains(".mpd")
        || lower.contains(".f4m")
        || lower.contains(".ism")
}

fn non_empty_str<'a>(val: Option<&'a Value>) -> Option<&'a str> {
    val.and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "NA" && *s != "none")
}

fn parse_u64(val: Option<&Value>) -> Option<u64> {
    val.and_then(|v| {
        v.as_u64()
            .or_else(|| v.as_f64().filter(|f| *f >= 0.0).map(|f| f as u64))
    })
}

fn parse_f32(val: Option<&Value>) -> Option<f32> {
    val.and_then(|v| v.as_f64().map(|f| f as f32))
}

fn is_http_url(raw: &str) -> bool {
    url::Url::parse(raw.trim())
        .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some())
}

fn normalize_url_for_cycle(raw: &str) -> String {
    if let Ok(mut parsed) = url::Url::parse(raw.trim()) {
        parsed.set_fragment(None);
        return parsed.to_string();
    }
    raw.trim().to_string()
}

/// Sanitizes a title or filename component for safe filesystem output.
pub fn sanitize_filename(name: &str, limit_windows_chars: bool) -> String {
    let include_win = limit_windows_chars || cfg!(windows);
    name.chars()
        .map(|c| {
            if c == '/' || c.is_control() {
                '_'
            } else if include_win && matches!(c, '<' | '>' | ':' | '"' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect()
}

fn extract_thumbnail_url(node: &Value) -> Option<String> {
    non_empty_str(node.get("thumbnail"))
        .map(str::to_string)
        .or_else(|| {
            node.get("thumbnails")
                .and_then(|v| v.as_array())
                .and_then(|arr| {
                    arr.iter()
                        .rev()
                        .find_map(|item| non_empty_str(item.get("url")).map(str::to_string))
                })
        })
}

fn extract_subtitle_map(
    map_val: Option<&Value>,
    is_auto_generated: bool,
    seen: &mut HashSet<(String, bool)>,
    out: &mut Vec<SubtitleLanguage>,
) {
    let Some(obj) = map_val.and_then(|v| v.as_object()) else {
        return;
    };
    for (code, tracks) in obj {
        let trimmed_code = code.trim();
        if trimmed_code.is_empty() || trimmed_code == "live_chat" {
            continue;
        }
        if !seen.insert((trimmed_code.to_string(), is_auto_generated)) {
            continue;
        }
        let name = tracks
            .as_array()
            .and_then(|arr| {
                arr.iter()
                    .find_map(|item| non_empty_str(item.get("name")).map(str::to_string))
            })
            .unwrap_or_else(|| trimmed_code.to_string());
        out.push(SubtitleLanguage {
            code: trimmed_code.to_string(),
            name,
            is_auto_generated,
        });
    }
}

fn extract_subtitles(node: &Value, include_auto: bool) -> Vec<SubtitleLanguage> {
    let mut seen = HashSet::new();
    let mut subtitles = Vec::new();
    extract_subtitle_map(node.get("subtitles"), false, &mut seen, &mut subtitles);
    if include_auto {
        extract_subtitle_map(
            node.get("automatic_captions"),
            true,
            &mut seen,
            &mut subtitles,
        );
    }
    subtitles.sort_by(|a, b| {
        a.is_auto_generated
            .cmp(&b.is_auto_generated)
            .then_with(|| a.code.cmp(&b.code))
    });
    subtitles
}

fn parse_formats(node: &Value, include_super_resolutions: bool) -> Vec<FormatOption> {
    let mut formats = Vec::new();
    let mut seen_ids = HashSet::new();

    if let Some(raw_formats) = node.get("formats").and_then(|v| v.as_array()) {
        for item in raw_formats {
            let Some(format_id) = item
                .get("format_id")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };

            let ext = item
                .get("ext")
                .and_then(|v| v.as_str())
                .unwrap_or("mp4")
                .to_string();
            let note = non_empty_str(item.get("format_note"));
            if note.is_some_and(|n| n.eq_ignore_ascii_case("storyboard"))
                || ext.eq_ignore_ascii_case("mhtml")
            {
                continue;
            }

            let height = parse_u64(item.get("height")).map(|v| v as u32);
            if !include_super_resolutions
                && (format_id.to_ascii_lowercase().ends_with("-sr")
                    || height.is_some_and(|h| h > 2160))
            {
                continue;
            }

            if !seen_ids.insert(format_id.to_string()) {
                continue;
            }

            let vcodec_raw = non_empty_str(item.get("vcodec"));
            let acodec_raw = non_empty_str(item.get("acodec"));
            let width = parse_u64(item.get("width")).map(|v| v as u32);
            let fps = parse_f32(item.get("fps"));
            let res_raw = non_empty_str(item.get("resolution")).map(str::to_string);

            let is_audio_only_res = res_raw
                .as_deref()
                .is_some_and(|r| r.eq_ignore_ascii_case("audio only"));

            let is_video = if item
                .get("vcodec")
                .and_then(|v| v.as_str())
                .is_some_and(|s| s.trim() == "none")
            {
                false
            } else if vcodec_raw.is_some() {
                true
            } else {
                !is_audio_only_res && (height.is_some() || width.is_some())
            };

            let is_audio = if item
                .get("acodec")
                .and_then(|v| v.as_str())
                .is_some_and(|s| s.trim() == "none")
            {
                false
            } else if acodec_raw.is_some() {
                true
            } else {
                !is_video || is_audio_only_res
            };

            if !is_video && !is_audio {
                continue;
            }

            let resolution = res_raw
                .filter(|r| !r.eq_ignore_ascii_case("audio only"))
                .or_else(|| height.map(|h| format!("{h}p")));

            let filesize_bytes =
                parse_u64(item.get("filesize")).or_else(|| parse_u64(item.get("filesize_approx")));
            let tbr_kbps = parse_f32(item.get("tbr")).or_else(|| parse_f32(item.get("abr")));
            let language = non_empty_str(item.get("language")).map(str::to_string);
            let format_note = note.map(str::to_string);
            let language_preference = item
                .get("language_preference")
                .and_then(|v| v.as_i64())
                .map(|v| v as i32);

            formats.push(FormatOption {
                format_id: format_id.to_string(),
                ext,
                resolution,
                width,
                height,
                fps,
                vcodec: vcodec_raw.filter(|s| *s != "none").map(str::to_string),
                acodec: acodec_raw.filter(|s| *s != "none").map(str::to_string),
                language,
                format_note,
                language_preference,
                filesize_bytes,
                tbr_kbps,
                is_video,
                is_audio,
            });
        }
    }

    formats.sort_by(|a, b| {
        b.is_video
            .cmp(&a.is_video)
            .then_with(|| b.height.unwrap_or(0).cmp(&a.height.unwrap_or(0)))
            .then_with(|| {
                b.fps
                    .unwrap_or(0.0)
                    .partial_cmp(&a.fps.unwrap_or(0.0))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                b.tbr_kbps
                    .unwrap_or(0.0)
                    .partial_cmp(&a.tbr_kbps.unwrap_or(0.0))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });

    formats
}

fn resolve_entry_url(node: &Value, fallback_url: &str, in_playlist: bool) -> String {
    if in_playlist {
        non_empty_str(node.get("url"))
            .filter(|u| is_http_url(u) && !is_direct_cdn_url(u))
            .or_else(|| non_empty_str(node.get("webpage_url")).filter(|u| is_http_url(u)))
            .or_else(|| non_empty_str(node.get("original_url")).filter(|u| is_http_url(u)))
            .or_else(|| (!fallback_url.is_empty()).then_some(fallback_url))
            .or_else(|| non_empty_str(node.get("url")))
            .unwrap_or(fallback_url)
            .to_string()
    } else {
        non_empty_str(node.get("webpage_url"))
            .filter(|u| is_http_url(u))
            .or_else(|| non_empty_str(node.get("original_url")).filter(|u| is_http_url(u)))
            .or_else(|| {
                non_empty_str(node.get("url")).filter(|u| is_http_url(u) && !is_direct_cdn_url(u))
            })
            .unwrap_or(fallback_url)
            .to_string()
    }
}

fn resolve_container_url(node: &Value) -> Option<String> {
    for prop in ["webpage_url", "original_url", "url"] {
        if let Some(candidate) = non_empty_str(node.get(prop))
            && is_http_url(candidate)
            && !is_direct_cdn_url(candidate)
        {
            return Some(candidate.to_string());
        }
    }
    None
}

fn parse_media_node(
    node: &Value,
    root: Option<&Value>,
    fallback_url: &str,
    in_playlist: bool,
    settings: &AppSettings,
) -> MediaInfo {
    let url = resolve_entry_url(node, fallback_url, in_playlist);

    let id = non_empty_str(node.get("id"))
        .or_else(|| root.and_then(|r| non_empty_str(r.get("id"))))
        .unwrap_or("unknown")
        .to_string();

    let mut title = non_empty_str(node.get("title"))
        .or_else(|| non_empty_str(node.get("fulltitle")))
        .or_else(|| root.and_then(|r| non_empty_str(r.get("title"))))
        .unwrap_or(&id)
        .to_string();

    if settings.include_media_id_in_title
        && let Some(display_id) = non_empty_str(node.get("display_id"))
        && title != display_id
        && !title.contains(&format!("[{display_id}]"))
    {
        title.push_str(&format!(" [{display_id}]"));
    }

    title = sanitize_filename(&title, settings.limit_characters);

    let uploader = non_empty_str(node.get("uploader"))
        .or_else(|| non_empty_str(node.get("channel")))
        .map(str::to_string);

    let duration_secs = parse_u64(node.get("duration"));
    let thumbnail_url = extract_thumbnail_url(node);
    let formats = parse_formats(node, settings.include_super_resolutions);
    let has_video_formats = formats.iter().any(|f| f.is_video);
    let has_audio_formats = formats.iter().any(|f| f.is_audio);
    let subtitles = extract_subtitles(node, settings.include_auto_generated_subtitles);

    MediaInfo {
        id,
        url,
        title,
        uploader,
        duration_secs,
        thumbnail_url,
        formats,
        has_video_formats,
        has_audio_formats,
        subtitles,
        suggested_save_folder: None,
    }
}

fn is_youtube_tab_entry(entry: &Value) -> Option<String> {
    let ie_key = non_empty_str(entry.get("ie_key"))?;
    if !ie_key.eq_ignore_ascii_case("YoutubeTab") {
        return None;
    }
    if entry.get("entries").and_then(|v| v.as_array()).is_some()
        || entry.get("formats").and_then(|v| v.as_array()).is_some()
    {
        return None;
    }
    let url = non_empty_str(entry.get("url"))?;
    if is_http_url(url) {
        Some(url.to_string())
    } else {
        None
    }
}

/// Extracts any unexpanded `YoutubeTab` URLs from a parsed `yt-dlp` JSON payload,
/// respecting max depth `16` and cycle detection.
pub fn detect_nested_tab_urls(root: &Value) -> Vec<String> {
    fn walk(
        entries: &[Value],
        depth: usize,
        visited: &mut HashSet<String>,
        out_tabs: &mut Vec<String>,
        seen_tabs: &mut HashSet<String>,
    ) {
        if depth >= MAX_PLAYLIST_DEPTH {
            return;
        }
        for entry in entries {
            if !entry.is_object() {
                continue;
            }
            if let Some(tab_url) = is_youtube_tab_entry(entry) {
                let norm = normalize_url_for_cycle(&tab_url);
                if seen_tabs.insert(norm) {
                    out_tabs.push(tab_url);
                }
                continue;
            }
            if let Some(nested) = entry.get("entries").and_then(|v| v.as_array()) {
                if let Some(container_url) = resolve_container_url(entry) {
                    let norm = normalize_url_for_cycle(&container_url);
                    if !visited.insert(norm) {
                        continue;
                    }
                }
                walk(nested, depth + 1, visited, out_tabs, seen_tabs);
            }
        }
    }

    let mut out_tabs = Vec::new();
    let mut visited = HashSet::new();
    let mut seen_tabs = HashSet::new();
    if let Some(container_url) = resolve_container_url(root) {
        visited.insert(normalize_url_for_cycle(&container_url));
    }
    if let Some(entries) = root.get("entries").and_then(|v| v.as_array()) {
        walk(entries, 0, &mut visited, &mut out_tabs, &mut seen_tabs);
    }
    out_tabs
}

fn flatten_entries(
    entries: &[Value],
    root: &Value,
    parent_url: &str,
    settings: &AppSettings,
    depth: usize,
    visited_containers: &mut HashSet<String>,
    items: &mut Vec<MediaInfo>,
) -> Result<(), CoreError> {
    if depth >= MAX_PLAYLIST_DEPTH {
        return Err(CoreError::ParseError(format!(
            "Playlist exceeds maximum recursion depth of {MAX_PLAYLIST_DEPTH}"
        )));
    }

    for entry in entries {
        if !entry.is_object() {
            continue;
        }
        if is_youtube_tab_entry(entry).is_some() {
            continue;
        }
        if let Some(nested_val) = entry.get("entries") {
            let Some(nested_entries) = nested_val.as_array() else {
                return Err(CoreError::ParseError(
                    "Invalid nested playlist entries in yt-dlp output".into(),
                ));
            };
            if nested_entries.is_empty() {
                continue;
            }
            let next_parent = resolve_container_url(entry);
            let mut inserted_url = None;
            if let Some(ref url_str) = next_parent {
                let norm = normalize_url_for_cycle(url_str);
                if !visited_containers.insert(norm.clone()) {
                    return Err(CoreError::ParseError(format!(
                        "Playlist contains a cycle at '{url_str}'"
                    )));
                }
                inserted_url = Some(norm);
            }
            flatten_entries(
                nested_entries,
                root,
                next_parent.as_deref().unwrap_or(parent_url),
                settings,
                depth + 1,
                visited_containers,
                items,
            )?;
            if let Some(norm) = inserted_url {
                visited_containers.remove(&norm);
            }
            continue;
        }

        items.push(parse_media_node(
            entry,
            Some(root),
            parent_url,
            true,
            settings,
        ));
    }

    Ok(())
}

fn merge_subtitles(items: &[MediaInfo], extra: Vec<SubtitleLanguage>) -> Vec<SubtitleLanguage> {
    let mut seen = HashSet::new();
    let mut merged = Vec::new();
    for sub in extra.into_iter().chain(items.iter().flat_map(|m| m.subtitles.iter().cloned())) {
        if seen.insert((sub.code.clone(), sub.is_auto_generated)) {
            merged.push(sub);
        }
    }
    merged.sort_by(|a, b| {
        a.is_auto_generated
            .cmp(&b.is_auto_generated)
            .then_with(|| a.code.cmp(&b.code))
    });
    merged
}

fn parse_discovery_root(
    raw_output: &str,
    fallback_url: &str,
    settings: &AppSettings,
) -> Result<(DiscoveryResult, Vec<String>), CoreError> {
    let json_start = raw_output
        .find('{')
        .ok_or_else(|| CoreError::ParseError("No JSON object found in yt-dlp output".into()))?;
    let root: Value = serde_json::from_str(&raw_output[json_start..])
        .map_err(|e| CoreError::ParseError(format!("Invalid yt-dlp JSON: {e}")))?;

    if !root.is_object() {
        return Err(CoreError::ParseError(
            "Expected JSON object from yt-dlp".into(),
        ));
    }

    let tab_urls = detect_nested_tab_urls(&root);

    if let Some(entries_val) = root.get("entries")
        && !entries_val.is_null()
    {
        let Some(entries) = entries_val.as_array() else {
            return Err(CoreError::ParseError(
                "Playlist 'entries' field is not an array".into(),
            ));
        };

        let container_url = resolve_container_url(&root).unwrap_or_else(|| fallback_url.to_string());
        let mut visited_containers = HashSet::new();
        if !fallback_url.is_empty() {
            visited_containers.insert(normalize_url_for_cycle(fallback_url));
        }
        visited_containers.insert(normalize_url_for_cycle(&container_url));

        let mut items = Vec::new();
        flatten_entries(
            entries,
            &root,
            &container_url,
            settings,
            0,
            &mut visited_containers,
            &mut items,
        )?;

        let explicit_playlist =
            non_empty_str(root.get("_type")).is_some_and(|t| t == "playlist");
        if items.len() == 1 && !explicit_playlist && tab_urls.is_empty() {
            return Ok((DiscoveryResult::Single(Box::new(items.remove(0))), tab_urls));
        }

        let root_title = non_empty_str(root.get("title"))
            .or_else(|| non_empty_str(root.get("fulltitle")))
            .or_else(|| non_empty_str(root.get("id")))
            .unwrap_or("Playlist")
            .to_string();
        let root_title = sanitize_filename(&root_title, settings.limit_characters);
        let root_thumb = extract_thumbnail_url(&root)
            .or_else(|| items.iter().find_map(|m| m.thumbnail_url.clone()));
        let root_subs = extract_subtitles(&root, settings.include_auto_generated_subtitles);
        let subtitles = merge_subtitles(&items, root_subs);

        return Ok((
            DiscoveryResult::Playlist(PlaylistInfo {
                title: root_title,
                url: container_url,
                thumbnail_url: root_thumb,
                items,
                subtitles,
                failed_urls: Vec::new(),
            }),
            tab_urls,
        ));
    }

    let single = parse_media_node(&root, None, fallback_url, false, settings);
    Ok((DiscoveryResult::Single(Box::new(single)), tab_urls))
}

/// Parses raw `yt-dlp --dump-single-json` output (skipping leading warnings if present).
pub fn parse_discovery_json(
    raw_output: &str,
    fallback_url: &str,
    settings: &AppSettings,
) -> Result<DiscoveryResult, CoreError> {
    parse_discovery_root(raw_output, fallback_url, settings).map(|(result, _)| result)
}

/// Builds `yt-dlp` discovery arguments matching BearDL's full configuration.
pub fn build_discovery_args(
    url: &str,
    settings: &AppSettings,
    credential: Option<&CredentialPair>,
    ffmpeg_path: Option<&Path>,
    deno_path: Option<&Path>,
    plugin_dirs: &[PathBuf],
) -> Vec<String> {
    let mut args = vec![
        "--ignore-config".to_string(),
        "--dump-single-json".to_string(),
        "--skip-download".to_string(),
        "--ignore-errors".to_string(),
        "--no-warnings".to_string(),
        "--no-colors".to_string(),
    ];

    if let Some(ffmpeg) = ffmpeg_path {
        args.push("--ffmpeg-location".to_string());
        args.push(ffmpeg.to_string_lossy().into_owned());
    }

    let deno_loc = deno_path
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "deno".to_string());
    args.push("--js-runtimes".to_string());
    args.push(format!("deno:{deno_loc}"));

    args.push("--paths".to_string());
    args.push(format!("temp:{}", std::env::temp_dir().display()));

    for plugin_dir in plugin_dirs {
        args.push("--plugin-dir".to_string());
        args.push(plugin_dir.to_string_lossy().into_owned());
    }

    if settings.limit_characters {
        args.push("--windows-filenames".to_string());
    }

    let proxy = settings.proxy_url.trim();
    if !proxy.is_empty() {
        args.push("--proxy".to_string());
        args.push(proxy.to_string());
    }

    if let Some(cred) = credential {
        if !cred.username.is_empty() && !cred.password.is_empty() {
            args.push("--username".to_string());
            args.push(cred.username.clone());
            args.push("--password".to_string());
            args.push(cred.password.clone());
        } else if !cred.password.is_empty() {
            args.push("--video-password".to_string());
            args.push(cred.password.clone());
        }
    }

    if let Some(browser) = settings.cookies_browser.as_ytdlp_arg() {
        args.push("--cookies-from-browser".to_string());
        args.push(browser.to_string());
    } else if let Some(cookies_path) = &settings.cookies_path
        && !cookies_path.as_os_str().is_empty()
    {
        args.push("--cookies".to_string());
        args.push(cookies_path.to_string_lossy().into_owned());
    }

    args.extend(split_command_line(&settings.ytdlp_discovery_args));
    args.push("--".to_string());
    args.push(url.to_string());
    args
}

async fn run_ytdlp_discovery(
    ytdlp_bin: &Path,
    url: &str,
    settings: &AppSettings,
    credential: Option<&CredentialPair>,
    ffmpeg_path: Option<&Path>,
    deno_path: Option<&Path>,
    plugin_dirs: &[PathBuf],
) -> Result<(DiscoveryResult, Vec<String>), CoreError> {
    let args = build_discovery_args(
        url,
        settings,
        credential,
        ffmpeg_path,
        deno_path,
        plugin_dirs,
    );

    let mut cmd = Command::new(ytdlp_bin);
    cmd.args(&args)
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    configure_background_command(&mut cmd);

    let output = cmd.output().await?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if !output.status.success() && !stdout.contains('{') {
        return Err(CoreError::DiscoveryFailed {
            exit_code: output.status.code(),
            stderr: stderr.trim().to_string(),
        });
    }

    if !stdout.contains('{') {
        return Err(CoreError::DiscoveryFailed {
            exit_code: output.status.code(),
            stderr: if stderr.trim().is_empty() {
                stdout.trim().to_string()
            } else {
                stderr.trim().to_string()
            },
        });
    }

    parse_discovery_root(&stdout, url, settings)
}

struct AbortHandlesOnDrop<T>(Vec<(String, tokio::task::JoinHandle<T>)>);

impl<T> Drop for AbortHandlesOnDrop<T> {
    fn drop(&mut self) {
        for (_, handle) in &self.0 {
            handle.abort();
        }
    }
}

fn discover_recursive<'a>(
    ytdlp_bin: &'a Path,
    url: String,
    settings: &'a AppSettings,
    credential: Option<&'a CredentialPair>,
    ffmpeg_path: Option<&'a Path>,
    deno_path: Option<&'a Path>,
    plugin_dirs: &'a [PathBuf],
    depth: usize,
    mut ancestors: HashSet<String>,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<DiscoveryResult, CoreError>> + Send + 'a>>
{
    Box::pin(async move {
        let norm_url = normalize_url_for_cycle(&url);
        if depth >= MAX_PLAYLIST_DEPTH || !ancestors.insert(norm_url) {
            return Err(CoreError::ParseError(
                "The playlist contains a cycle or exceeds the nesting limit.".into(),
            ));
        }

        let (parsed, tab_urls) = run_ytdlp_discovery(
            ytdlp_bin,
            &url,
            settings,
            credential,
            ffmpeg_path,
            deno_path,
            plugin_dirs,
        )
        .await?;

        if tab_urls.is_empty() {
            return Ok(parsed);
        }

        let semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT_TAB_DISCOVERIES));
        let mut handles = AbortHandlesOnDrop(Vec::with_capacity(tab_urls.len()));

        for tab_url in tab_urls {
            let permit = semaphore.clone().acquire_owned().await.map_err(|_| {
                CoreError::Cancelled
            })?;
            let branch_ancestors = ancestors.clone();
            let ytdlp_owned = ytdlp_bin.to_path_buf();
            let settings_owned = settings.clone();
            let cred_owned = credential.cloned();
            let ffmpeg_owned = ffmpeg_path.map(Path::to_path_buf);
            let deno_owned = deno_path.map(Path::to_path_buf);
            let plugins_owned = plugin_dirs.to_vec();
            let tab_url_for_handle = tab_url.clone();

            let handle = tokio::spawn(async move {
                let _permit = permit;
                discover_recursive(
                    &ytdlp_owned,
                    tab_url,
                    &settings_owned,
                    cred_owned.as_ref(),
                    ffmpeg_owned.as_deref(),
                    deno_owned.as_deref(),
                    &plugins_owned,
                    depth + 1,
                    branch_ancestors,
                )
                .await
            });
            handles.0.push((tab_url_for_handle, handle));
        }

        let mut items = match &parsed {
            DiscoveryResult::Playlist(pl) => pl.items.clone(),
            DiscoveryResult::Single(m) => vec![(**m).clone()],
        };
        let mut extra_subs = parsed.subtitles().to_vec();
        let mut failed_urls = parsed.failed_urls().to_vec();
        let mut thumb = parsed.thumbnail_url().map(str::to_string);
        let mut first_tab_err: Option<CoreError> = None;

        for (tab_url, handle) in handles.0.drain(..) {
            match handle.await {
                Ok(Ok(tab_res)) => {
                    if thumb.is_none() {
                        thumb = tab_res.thumbnail_url().map(str::to_string);
                    }
                    extra_subs.extend(tab_res.subtitles().iter().cloned());
                    failed_urls.extend(tab_res.failed_urls().iter().cloned());
                    items.extend(tab_res.items().iter().cloned());
                }
                Ok(Err(err)) => {
                    if first_tab_err.is_none() {
                        first_tab_err = Some(err);
                    }
                    failed_urls.push(tab_url);
                }
                Err(join_err) => {
                    if first_tab_err.is_none() {
                        first_tab_err = Some(CoreError::ParseError(format!(
                            "Tab discovery task panicked: {join_err}"
                        )));
                    }
                    failed_urls.push(tab_url);
                }
            }
        }

        if items.is_empty()
            && let Some(err) = first_tab_err
        {
            return Err(err);
        }

        if thumb.is_none() {
            thumb = items.iter().find_map(|m| m.thumbnail_url.clone());
        }
        let subtitles = merge_subtitles(&items, extra_subs);

        Ok(DiscoveryResult::Playlist(PlaylistInfo {
            title: parsed.title().to_string(),
            url,
            thumbnail_url: thumb,
            items,
            subtitles,
            failed_urls,
        }))
    })
}

/// Discovers single media or nested playlists/tabs using full `AppSettings` and optional credentials.
pub async fn discover_media_with_settings(
    ytdlp_bin: &Path,
    raw_input: &str,
    settings: &AppSettings,
    credential: Option<&CredentialPair>,
) -> Result<DiscoveryResult, CoreError> {
    let url = extract_http_url(raw_input)
        .ok_or_else(|| CoreError::InvalidUrl(raw_input.trim().to_string()))?;

    if !ytdlp_bin.is_file() {
        return Err(CoreError::ExecutableNotFound {
            tool: "yt-dlp".into(),
            path: ytdlp_bin.display().to_string(),
        });
    }

    let ffmpeg = resolve_executable(settings.ffmpeg_path.as_deref(), "ffmpeg");
    let deno = resolve_executable(settings.deno_path.as_deref(), "deno");
    let plugin_dirs = resolve_bundled_plugin_dirs();

    discover_recursive(
        ytdlp_bin,
        url,
        settings,
        credential,
        ffmpeg.as_deref(),
        deno.as_deref(),
        &plugin_dirs,
        0,
        HashSet::new(),
    )
    .await
}

/// Backward-compatible wrapper returning a single `MediaInfo` (or the first item of a playlist).
pub async fn discover_media(ytdlp_bin: &Path, raw_input: &str) -> Result<MediaInfo, CoreError> {
    let settings = AppSettings::default();
    match discover_media_with_settings(ytdlp_bin, raw_input, &settings, None).await? {
        DiscoveryResult::Single(media) => Ok(*media),
        DiscoveryResult::Playlist(pl) => pl.items.into_iter().next().ok_or_else(|| {
            CoreError::ParseError("Playlist returned no downloadable media items".into())
        }),
    }
}

/// Discovers all entries in a batch file concurrently (bounded to 4 concurrent `yt-dlp` invocations).
pub async fn discover_batch_entries(
    ytdlp_bin: &Path,
    title: &str,
    source_url: &str,
    entries: &[BatchFileEntry],
    settings: &AppSettings,
    credential: Option<&CredentialPair>,
) -> Result<DiscoveryResult, CoreError> {
    discover_batch_entries_with_keyring(
        ytdlp_bin,
        title,
        source_url,
        entries,
        settings,
        credential,
        &[],
    )
    .await
}

/// Discovers all entries in a batch file concurrently, resolving per-entry keyring credentials
/// when no explicit credential is provided and `settings.auto_use_keyring_credentials` is enabled.
pub async fn discover_batch_entries_with_keyring(
    ytdlp_bin: &Path,
    title: &str,
    source_url: &str,
    entries: &[BatchFileEntry],
    settings: &AppSettings,
    credential: Option<&CredentialPair>,
    keyring_entries: &[crate::keyring::CredentialEntry],
) -> Result<DiscoveryResult, CoreError> {
    if entries.is_empty() {
        return Err(CoreError::ParseError(
            "Batch file contains no valid URLs".into(),
        ));
    }

    if !ytdlp_bin.is_file() {
        return Err(CoreError::ExecutableNotFound {
            tool: "yt-dlp".into(),
            path: ytdlp_bin.display().to_string(),
        });
    }

    let ffmpeg = resolve_executable(settings.ffmpeg_path.as_deref(), "ffmpeg");
    let deno = resolve_executable(settings.deno_path.as_deref(), "deno");
    let plugin_dirs = resolve_bundled_plugin_dirs();
    let semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT_TAB_DISCOVERIES));

    let mut handles = Vec::with_capacity(entries.len());
    for (idx, entry) in entries.iter().enumerate() {
        let permit = semaphore
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| CoreError::Cancelled)?;
        let ytdlp_owned = ytdlp_bin.to_path_buf();
        let url_owned = entry.url.clone();
        let suggested_name = entry.suggested_filename.clone();
        let suggested_folder = entry.suggested_save_folder.clone();
        let settings_owned = settings.clone();
        let cred_owned = credential.cloned().or_else(|| {
            if settings.auto_use_keyring_credentials {
                crate::keyring::find_matching_credential(keyring_entries, &url_owned)
                    .map(crate::keyring::CredentialEntry::to_pair)
            } else {
                None
            }
        });
        let ffmpeg_owned = ffmpeg.clone();
        let deno_owned = deno.clone();
        let plugins_owned = plugin_dirs.clone();

        handles.push(tokio::spawn(async move {
            let _permit = permit;
            let res = discover_recursive(
                &ytdlp_owned,
                url_owned.clone(),
                &settings_owned,
                cred_owned.as_ref(),
                ffmpeg_owned.as_deref(),
                deno_owned.as_deref(),
                &plugins_owned,
                0,
                HashSet::new(),
            )
            .await;
            (idx, url_owned, suggested_name, suggested_folder, res)
        }));
    }

    let mut ordered_results: Vec<
        Option<(Option<String>, Option<PathBuf>, Result<DiscoveryResult, CoreError>)>,
    > = (0..entries.len()).map(|_| None).collect();
    let mut ordered_urls = vec![String::new(); entries.len()];

    for handle in handles {
        let (idx, url_owned, suggested_name, suggested_folder, res) = handle
            .await
            .map_err(|e| CoreError::ParseError(format!("Batch discovery task panicked: {e}")))?;
        ordered_urls[idx] = url_owned;
        ordered_results[idx] = Some((suggested_name, suggested_folder, res));
    }

    let mut items = Vec::new();
    let mut extra_subs = Vec::new();
    let mut failed_urls = Vec::new();
    let mut thumb = None;

    for (idx, slot) in ordered_results.into_iter().enumerate() {
        let Some((suggested_name, suggested_folder, res)) = slot else {
            continue;
        };
        match res {
            Ok(DiscoveryResult::Single(mut media)) => {
                if let Some(name) = suggested_name
                    && !name.trim().is_empty()
                {
                    media.title = sanitize_filename(name.trim(), settings.limit_characters);
                }
                if suggested_folder.is_some() {
                    media.suggested_save_folder = suggested_folder;
                }
                if thumb.is_none() {
                    thumb = media.thumbnail_url.clone();
                }
                extra_subs.extend(media.subtitles.iter().cloned());
                items.push(*media);
            }
            Ok(DiscoveryResult::Playlist(pl)) => {
                if thumb.is_none() {
                    thumb = pl.thumbnail_url.clone();
                }
                extra_subs.extend(pl.subtitles);
                failed_urls.extend(pl.failed_urls);
                for mut item in pl.items {
                    if suggested_folder.is_some() {
                        item.suggested_save_folder = suggested_folder.clone();
                    }
                    items.push(item);
                }
            }
            Err(_) => {
                failed_urls.push(ordered_urls[idx].clone());
            }
        }
    }

    if thumb.is_none() {
        thumb = items.iter().find_map(|m| m.thumbnail_url.clone());
    }
    let subtitles = merge_subtitles(&items, extra_subs);

    Ok(DiscoveryResult::Playlist(PlaylistInfo {
        title: title.to_string(),
        url: source_url.to_string(),
        thumbnail_url: thumb,
        items,
        subtitles,
        failed_urls,
    }))
}

fn has_srt_fix_plugin(plugin_dirs: &[PathBuf]) -> bool {
    plugin_dirs.iter().any(|dir| {
        dir.join("yt_dlp_plugins")
            .join("postprocessor")
            .join("srt_fix.py")
            .is_file()
            || dir.file_name().is_some_and(|n| n == "srt_fix")
    })
}

fn has_partial_download_files(save_dir: &Path, output_stem: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(save_dir) else {
        return false;
    };
    let partial_suffixes = [".part", ".vtt", ".srt", ".ass", ".lrc"];
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if !name_str.starts_with(output_stem) {
            continue;
        }
        let rest = &name_str[output_stem.len()..];
        if partial_suffixes.iter().any(|suf| rest.contains(suf)) {
            return true;
        }
    }
    false
}

/// Builds the full `yt-dlp` argument vector for downloading a media request with `AppSettings`.
pub fn build_download_args(
    request: &DownloadRequest,
    settings: &AppSettings,
    ffmpeg_path: Option<&Path>,
    deno_path: Option<&Path>,
    aria2c_path: Option<&Path>,
    plugin_dirs: &[PathBuf],
) -> Vec<String> {
    let save_dir = request
        .suggested_save_folder
        .as_deref()
        .unwrap_or(&request.save_dir);
    let raw_name = request
        .custom_filename
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            request
                .suggested_filename
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or(&request.title);
    let sanitized = sanitize_filename(raw_name, settings.limit_characters);
    let output_stem = if sanitized.trim().is_empty() {
        "%(title)s".to_string()
    } else {
        sanitized
    };

    let mut args = vec![
        "--ignore-config".to_string(),
        "--no-warnings".to_string(),
        "--no-colors".to_string(),
        "--progress".to_string(),
        "--newline".to_string(),
        "--progress-template".to_string(),
        format!(
            "download:{YIELD_PROGRESS_PREFIX};%(progress.status)s;%(progress.downloaded_bytes)s;%(progress.total_bytes)s;%(progress.total_bytes_estimate)s;%(progress.speed)s;%(progress.eta)s"
        ),
        "--progress-delta".to_string(),
        ".75".to_string(),
        "-t".to_string(),
        "sleep".to_string(),
        "--no-mtime".to_string(),
        "--no-embed-info-json".to_string(),
    ];

    if let Some(ffmpeg) = ffmpeg_path {
        args.push("--ffmpeg-location".to_string());
        args.push(ffmpeg.to_string_lossy().into_owned());
    }

    let deno_loc = deno_path
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "deno".to_string());
    args.push("--js-runtimes".to_string());
    args.push(format!("deno:{deno_loc}"));

    let save_dir_str = save_dir.to_string_lossy().into_owned();
    args.push("--paths".to_string());
    args.push(save_dir_str.clone());
    args.push("--paths".to_string());
    args.push(format!("temp:{save_dir_str}"));
    args.push("--output".to_string());
    args.push(format!("{output_stem}.%(ext)s"));
    args.push("--output".to_string());
    args.push(format!("chapter:%(section_number)03d - {output_stem}.%(ext)s"));
    args.push("--print".to_string());
    args.push(format!("after_move:{FILE_PRINT_PREFIX}%(filepath)j"));

    if request.requires_playlist_items
        && let Some(pos) = request.playlist_position
    {
        args.push("--playlist-items".to_string());
        args.push(pos.to_string());
    } else if !request.requires_playlist_items {
        args.push("--no-playlist".to_string());
    }

    for plugin_dir in plugin_dirs {
        args.push("--plugin-dir".to_string());
        args.push(plugin_dir.to_string_lossy().into_owned());
    }
    if has_srt_fix_plugin(plugin_dirs) && settings.preferred_subtitle_format == SubtitleFormat::Srt
    {
        args.push("--use-postprocessor".to_string());
        args.push("srt_fix".to_string());
    }

    if settings.overwrite_existing_files && !has_partial_download_files(save_dir, &output_stem) {
        args.push("--force-overwrites".to_string());
    } else {
        args.push("--no-force-overwrites".to_string());
    }

    if settings.limit_characters {
        args.push("--windows-filenames".to_string());
    }

    let mut format_sort = Vec::new();
    if !request.use_best_quality {
        if settings.preferred_video_codec != VideoCodec::Any {
            let v = match settings.preferred_video_codec {
                VideoCodec::Vp9 => "vp9",
                VideoCodec::Av01 => "av01",
                VideoCodec::H264 => "h264",
                VideoCodec::H265 => "h265",
                VideoCodec::Any => "",
            };
            if !v.is_empty() {
                format_sort.push(format!("+vcodec:{v},res"));
            }
        }
        if settings.preferred_audio_codec != AudioCodec::Any {
            let a = match settings.preferred_audio_codec {
                AudioCodec::Flac => "flac",
                AudioCodec::Wav => "wav",
                AudioCodec::Opus => "opus",
                AudioCodec::Vorbis => "vorbis",
                AudioCodec::Aac => "aac",
                AudioCodec::Mp4a => "mp4a",
                AudioCodec::Mp3 => "mp3",
                AudioCodec::Any => "",
            };
            if !a.is_empty() {
                format_sort.push(format!("+acodec:{a},quality"));
            }
        }
        if settings.preferred_frame_rate != FrameRate::Any {
            let f = match settings.preferred_frame_rate {
                FrameRate::Fps24 => "24",
                FrameRate::Fps30 => "30",
                FrameRate::Fps60 => "60",
                FrameRate::Any => "",
            };
            if !f.is_empty() {
                format_sort.push(format!("+fps:{f}"));
            }
        }
    }
    if request.file_type.should_recode() && settings.preferred_video_codec == VideoCodec::Any {
        format_sort.push(if request.file_type == MediaFileType::Webm {
            "+vcodec:vp9".to_string()
        } else {
            "+vcodec:h264".to_string()
        });
    }
    if !format_sort.is_empty() {
        args.push("--format-sort".to_string());
        args.push(format_sort.join(","));
    }

    if !settings.use_part_files {
        args.push("--no-part".to_string());
    }

    if settings.youtube_sponsor_block {
        args.push("--sponsorblock-remove".to_string());
        args.push("default".to_string());
    }

    if settings.limit_speed {
        args.push("--limit-rate".to_string());
        args.push(format!("{}K", settings.speed_limit_kib));
    }

    let proxy = settings.proxy_url.trim();
    if !proxy.is_empty() {
        args.push("--proxy".to_string());
        args.push(proxy.to_string());
    }

    if let Some(browser) = settings.cookies_browser.as_ytdlp_arg() {
        args.push("--cookies-from-browser".to_string());
        args.push(browser.to_string());
    } else if let Some(cookies_path) = &settings.cookies_path
        && !cookies_path.as_os_str().is_empty()
    {
        args.push("--cookies".to_string());
        args.push(cookies_path.to_string_lossy().into_owned());
    }

    if settings.translate_metadata_and_chapters {
        let lang = match settings.language {
            Language::Arabic => "ar",
            Language::English => "en",
        };
        args.push("--extractor-args".to_string());
        args.push(format!("youtube:lang={lang}"));
    }

    if settings.embed_metadata {
        args.push("--embed-metadata".to_string());
        let mut metadata_ffmpeg_args = Vec::new();
        if let Some(pos) = request.playlist_position {
            metadata_ffmpeg_args.push(format!("-metadata track={pos}"));
        }
        if settings.remove_source_data {
            metadata_ffmpeg_args.push(
                "-metadata comment= -metadata description= -metadata synopsis= -metadata purl= -metadata encoded_by= -metadata encoder= -metadata url="
                    .to_string(),
            );
        }
        if !metadata_ffmpeg_args.is_empty() {
            args.push("--postprocessor-args".to_string());
            args.push(format!("Metadata+ffmpeg:{}", metadata_ffmpeg_args.join(" ")));
        }
    }

    if settings.embed_thumbnails && request.file_type.supports_thumbnails() {
        args.push("--embed-thumbnail".to_string());
        args.push("--convert-thumbnails".to_string());
        args.push("jpg".to_string());
        if settings.crop_audio_thumbnails && request.file_type.is_audio() {
            let ffmpeg_bin = ffmpeg_path
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| "ffmpeg".to_string());
            args.push("--exec".to_string());
            args.push(format!(
                "before_dl:\"{ffmpeg_bin}\" -i %(thumbnails.-1.filepath)q -vf crop=\"'if(gt(ih,iw),iw,ih)':'if(gt(iw,ih),ih,iw)'\" %(thumbnails.-1.filepath)q.tmp.jpg"
            ));
            if cfg!(windows) {
                args.push("--exec".to_string());
                args.push("before_dl:del %(thumbnails.-1.filepath)q".to_string());
                args.push("--exec".to_string());
                args.push(
                    "before_dl:move %(thumbnails.-1.filepath)q.tmp.jpg %(thumbnails.-1.filepath)q"
                        .to_string(),
                );
            } else {
                args.push("--exec".to_string());
                args.push("before_dl:rm %(thumbnails.-1.filepath)q".to_string());
                args.push("--exec".to_string());
                args.push(
                    "before_dl:mv %(thumbnails.-1.filepath)q.tmp.jpg %(thumbnails.-1.filepath)q"
                        .to_string(),
                );
            }
        }
    }

    if settings.embed_chapters {
        args.push("--embed-chapters".to_string());
    }

    if settings.use_aria {
        let aria_bin = aria2c_path
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "aria2c".to_string());
        args.push("--downloader".to_string());
        args.push(aria_bin);
        args.push("--downloader-args".to_string());
        let summary_interval = if cfg!(windows) { "0" } else { "1" };
        args.push(format!(
            "aria2c:--summary-interval={summary_interval} --enable-color=false -x {} -k {}M",
            settings.aria_max_connections_per_server, settings.aria_min_split_size_mib
        ));
        args.push("--concurrent-fragments".to_string());
        args.push("8".to_string());
    }

    if let Some(cred) = &request.credential {
        if !cred.username.is_empty() && !cred.password.is_empty() {
            args.push("--username".to_string());
            args.push(cred.username.clone());
            args.push("--password".to_string());
            args.push(cred.password.clone());
        } else if !cred.password.is_empty() {
            args.push("--video-password".to_string());
            args.push(cred.password.clone());
        }
    }

    let secondary_audio_id = request
        .secondary_audio_format_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let has_dual_audio = request.use_audio_multistreams
        && secondary_audio_id.is_some()
        && request.file_type.is_video();
    let effective_file_type = if has_dual_audio
        && request.file_type != MediaFileType::Mkv
        && request.file_type != MediaFileType::Webm
    {
        MediaFileType::Mkv
    } else {
        request.file_type
    };
    if effective_file_type.is_audio()
        || (matches!(request.quality, QualityPreset::AudioOnly { .. })
            && !effective_file_type.is_video())
    {
        args.push("--extract-audio".to_string());
        args.push("--audio-quality".to_string());
        args.push("0".to_string());
        if effective_file_type.is_audio() {
            if !effective_file_type.is_generic() {
                args.push("--audio-format".to_string());
                args.push(if effective_file_type == MediaFileType::Ogg {
                    "vorbis".to_string()
                } else {
                    effective_file_type.ext_no_dot().to_string()
                });
            }
        } else if let QualityPreset::AudioOnly { ext, .. } = &request.quality {
            let trimmed_ext = ext.trim().to_ascii_lowercase();
            if !trimmed_ext.is_empty() {
                args.push("--audio-format".to_string());
                args.push(if trimmed_ext == "ogg" {
                    "vorbis".to_string()
                } else {
                    trimmed_ext
                });
            }
        }
    } else if effective_file_type.is_video() && !effective_file_type.is_generic() {
        args.push("--remux-video".to_string());
        args.push(effective_file_type.ext_no_dot().to_string());
        if effective_file_type.should_recode() {
            args.push("--recode-video".to_string());
            args.push(effective_file_type.ext_no_dot().to_string());
        }
    }

    let is_youtube = url::Url::parse(&request.url)
        .ok()
        .and_then(|u| {
            u.host_str()
                .map(|h| h.to_ascii_lowercase().contains("youtube"))
        })
        .unwrap_or(false);
    let avoid_opus = !request.use_best_quality
        && cfg!(windows)
        && is_youtube
        && settings.preferred_audio_codec == AudioCodec::Any
        && effective_file_type != MediaFileType::Webm;
    let prefer_original_fallback = settings.preferred_audio_language.trim().is_empty();
    let best_audio_fallback = if prefer_original_fallback {
        crate::media_language::build_original_bestaudio_fallback_selector(avoid_opus).to_string()
    } else if avoid_opus {
        "(bestaudio[acodec!=opus]/bestaudio)".to_string()
    } else {
        "bestaudio".to_string()
    };
    if has_dual_audio {
        args.push("--audio-multistreams".to_string());
        args.push("--postprocessor-args".to_string());
        args.push("Merger+ffmpeg:-disposition:a:0 default -disposition:a:1 0".to_string());
    }

    let format_selector = match &request.quality {
        QualityPreset::BestVideo => {
            if effective_file_type.is_audio() {
                if best_audio_fallback.starts_with('(') && best_audio_fallback.ends_with(')') {
                    format!(
                        "{}/best)",
                        &best_audio_fallback[..best_audio_fallback.len() - 1]
                    )
                } else {
                    format!("{best_audio_fallback}/best")
                }
            } else if has_dual_audio {
                let sec = secondary_audio_id.unwrap_or_default();
                format!("bestvideo*+{best_audio_fallback}+{sec}/best")
            } else {
                format!("bestvideo*+{best_audio_fallback}/best")
            }
        }
        QualityPreset::VideoFormat {
            format_id,
            has_audio,
            ..
        } => {
            if effective_file_type.is_audio() {
                if *has_audio {
                    format_id.clone()
                } else if best_audio_fallback.starts_with('(') && best_audio_fallback.ends_with(')') {
                    format!(
                        "{}/best)",
                        &best_audio_fallback[..best_audio_fallback.len() - 1]
                    )
                } else {
                    format!("{best_audio_fallback}/best")
                }
            } else if *has_audio {
                format_id.clone()
            } else if has_dual_audio {
                let sec = secondary_audio_id.unwrap_or_default();
                format!("{format_id}+{best_audio_fallback}+{sec}/best")
            } else {
                format!("{format_id}+{best_audio_fallback}/best")
            }
        }
        QualityPreset::AudioOnly { format_id, .. } => match format_id.as_deref() {
            Some(id) if !id.trim().is_empty() => {
                if effective_file_type.is_video() {
                    if let Some(sec) = secondary_audio_id.filter(|_| has_dual_audio) {
                        format!("bestvideo*+{id}+{sec}/best")
                    } else {
                        format!("bestvideo*+{id}/best")
                    }
                } else {
                    id.to_string()
                }
            }
            _ => {
                if best_audio_fallback.starts_with('(') && best_audio_fallback.ends_with(')') {
                    format!(
                        "{}/best)",
                        &best_audio_fallback[..best_audio_fallback.len() - 1]
                    )
                } else {
                    format!("{best_audio_fallback}/best")
                }
            }
        },
        QualityPreset::SuggestedVideoResolution {
            height,
            worst,
            audio_bitrate_kbps,
            worst_audio,
        } => {
            let audio_sel = if *worst_audio {
                "worstaudio".to_string()
            } else if let Some(abr) = audio_bitrate_kbps {
                let no_opus = if avoid_opus { "[acodec!=opus]" } else { "" };
                format!(
                    "(bestaudio[abr={abr}]{no_opus}/bestaudio[abr<={abr}]{no_opus}/bestaudio)"
                )
            } else if has_dual_audio {
                let sec = secondary_audio_id.unwrap_or_default();
                format!("{best_audio_fallback}+{sec}")
            } else {
                best_audio_fallback.clone()
            };

            if effective_file_type.is_audio() {
                if *worst_audio {
                    "worstaudio/worst".to_string()
                } else if audio_sel.starts_with('(') && audio_sel.ends_with(')') {
                    format!("{}/best)", &audio_sel[..audio_sel.len() - 1])
                } else {
                    format!("{audio_sel}/best")
                }
            } else if *worst {
                format!("worstvideo*+{audio_sel}/worst")
            } else if let Some(h) = height {
                format!(
                    "bestvideo*[height={h}]+{audio_sel}/bestvideo*[width={h}]+{audio_sel}/bestvideo*[height<={h}]+{audio_sel}/bestvideo*[width<={h}]+{audio_sel}/bestvideo*+{audio_sel}/best"
                )
            } else {
                format!("bestvideo*+{audio_sel}/best")
            }
        }
        QualityPreset::VideoWithAudio {
            video_format_id,
            audio_format_id,
            worst_video,
            worst_audio,
            has_muxed_audio,
            ..
        } => {
            let v_id = video_format_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let a_id = audio_format_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());

            let v_sel = match v_id {
                Some(vid) => vid.to_string(),
                None if *worst_video => "worstvideo*".to_string(),
                None => "bestvideo*".to_string(),
            };

            let a_sel = match a_id {
                Some(aid) => {
                    if let Some(sec) = secondary_audio_id.filter(|s| has_dual_audio && *s != aid) {
                        format!("{aid}+{sec}")
                    } else {
                        aid.to_string()
                    }
                }
                None if *worst_audio => "worstaudio".to_string(),
                None if has_dual_audio => {
                    let sec = secondary_audio_id.unwrap_or_default();
                    format!("{best_audio_fallback}+{sec}")
                }
                None => best_audio_fallback.clone(),
            };

            if effective_file_type.is_audio() {
                if *has_muxed_audio && a_id.is_none() && !*worst_audio {
                    v_sel
                } else if a_sel.starts_with('(') && a_sel.ends_with(')') {
                    format!("{}/best)", &a_sel[..a_sel.len() - 1])
                } else {
                    format!("{a_sel}/best")
                }
            } else if *has_muxed_audio && v_id.is_some() && a_id.is_none() && !*worst_audio {
                v_sel
            } else if *worst_video || *worst_audio {
                format!("{v_sel}+{a_sel}/worst")
            } else {
                format!("{v_sel}+{a_sel}/best")
            }
        }
    };
    args.push("--format".to_string());
    args.push(format_selector);

    if !request.subtitle_languages.is_empty() {
        let mut langs: Vec<&str> = request
            .subtitle_languages
            .iter()
            .map(|l| l.code.as_str())
            .collect();
        langs.push("-live_chat");
        args.push("--sub-langs".to_string());
        args.push(langs.join(","));
        if is_youtube {
            args.push("--sleep-subtitles".to_string());
            args.push("30".to_string());
        }
        args.push("--write-subs".to_string());
        if settings.include_auto_generated_subtitles {
            args.push("--write-auto-subs".to_string());
        }
        let (sub_fmt, convert_fmt) = match settings.preferred_subtitle_format {
            SubtitleFormat::Srt => ("srt/best", "srt"),
            SubtitleFormat::Ass => ("ass/best", "ass"),
            SubtitleFormat::Lrc => ("lrc/best", "lrc"),
            SubtitleFormat::Any | SubtitleFormat::Vtt => ("vtt/best", "vtt"),
        };
        args.push("--sub-format".to_string());
        args.push(sub_fmt.to_string());
        args.push("--convert-subs".to_string());
        args.push(convert_fmt.to_string());
        if settings.embed_subtitles
            && effective_file_type.supports_subtitle_format(settings.preferred_subtitle_format)
        {
            args.push("--embed-subs".to_string());
            args.push("--compat-options".to_string());
            args.push("no-keep-subs".to_string());
        }
    }

    if request.split_chapters {
        args.push("--split-chapters".to_string());
        args.push("--postprocessor-args".to_string());
        let flac_suffix = if request.file_type == MediaFileType::Flac {
            " -c:a flac"
        } else {
            ""
        };
        args.push(format!(
            "SplitChapters:-map_metadata 0 -map_chapters -1{flac_suffix}"
        ));
    }

    // One-time export description guard: never write .description unless explicitly opted in.
    if request.export_description {
        args.push("--write-description".to_string());
    } else {
        args.push("--no-write-description".to_string());
    }

    if let Some(pp) = &request.post_processor_arg {
        args.push("--postprocessor-args".to_string());
        if pp.executable == PpExecutable::FFmpeg && pp.post_processor == PostProcessor::None {
            args.push(format!(
                "{} -threads {}",
                pp.to_ytdlp_arg(),
                settings.postprocessing_threads
            ));
        } else {
            args.push(pp.to_ytdlp_arg());
        }
    } else {
        args.push("--postprocessor-args".to_string());
        args.push(format!("ffmpeg:-threads {}", settings.postprocessing_threads));
    }

    if let Some(tf) = &request.time_frame {
        args.push("--postprocessor-args".to_string());
        args.push(format!(
            "Merger+ffmpeg_i:-ss {} -t {}",
            tf.start_hms(),
            tf.duration_hms()
        ));
    }

    args.extend(split_command_line(&settings.ytdlp_download_args));
    args.push("--".to_string());
    args.push(request.url.clone());
    args
}

fn clean_na_field(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("NA")
        || trimmed.eq_ignore_ascii_case("Unknown")
    {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn parse_optional_u64(raw: &str) -> Option<u64> {
    clean_na_field(raw)
        .and_then(|s| s.parse::<u64>().ok().or_else(|| s.parse::<f64>().ok().filter(|v| *v >= 0.0).map(|v| v as u64)))
}

fn parse_optional_f64(raw: &str) -> Option<f64> {
    clean_na_field(raw)
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0)
}

fn format_speed_bytes(bytes_per_sec: f64) -> String {
    const MIB: f64 = 1024.0 * 1024.0;
    const KIB: f64 = 1024.0;
    if bytes_per_sec >= MIB {
        format!("{:.2}MiB/s", bytes_per_sec / MIB)
    } else if bytes_per_sec >= KIB {
        format!("{:.1}KiB/s", bytes_per_sec / KIB)
    } else {
        format!("{:.0}B/s", bytes_per_sec)
    }
}

fn format_eta_secs(secs: u64) -> String {
    if secs >= 3600 {
        let h = secs / 3600;
        let m = (secs % 3600) / 60;
        let s = secs % 60;
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        let m = secs / 60;
        let s = secs % 60;
        format!("{m:02}:{s:02}")
    }
}

pub fn parse_progress_line(line: &str) -> Option<DownloadProgress> {
    let trimmed = line.trim();
    if let Some(payload) = trimmed
        .strip_prefix(YIELD_PROGRESS_PREFIX)
        .and_then(|s| s.strip_prefix(';'))
    {
        let parts: Vec<&str> = payload.split(';').collect();
        if parts.len() < 6 {
            return None;
        }
        let status = parts[0].trim();
        let downloaded_bytes = parse_optional_u64(parts[1]);
        let total_bytes = parse_optional_u64(parts[2]).or_else(|| parse_optional_u64(parts[3]));
        let percent = if status.eq_ignore_ascii_case("finished") {
            100.0
        } else if let (Some(dl), Some(total)) = (downloaded_bytes, total_bytes)
            && total > 0
        {
            ((dl as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
        } else {
            0.0
        };
        let speed_text = parse_optional_f64(parts[4]).map(format_speed_bytes);
        let eta_text = parse_optional_u64(parts[5]).map(format_eta_secs);

        return Some(DownloadProgress {
            percent,
            speed_text,
            eta_text,
            downloaded_bytes,
            total_bytes,
        });
    }

    let payload = trimmed.strip_prefix(PROGRESS_PREFIX)?.strip_prefix('|')?;
    let parts: Vec<&str> = payload.split('|').collect();
    if parts.len() < 6 {
        return None;
    }

    let percent = clean_na_field(parts[0])
        .and_then(|s| s.trim_end_matches('%').trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
        .clamp(0.0, 100.0);

    let speed_text = clean_na_field(parts[1]);
    let eta_text = clean_na_field(parts[2]);
    let downloaded_bytes = parse_optional_u64(parts[3]);
    let total_bytes = parse_optional_u64(parts[4]).or_else(|| parse_optional_u64(parts[5]));

    Some(DownloadProgress {
        percent,
        speed_text,
        eta_text,
        downloaded_bytes,
        total_bytes,
    })
}

pub fn parse_final_path_line(line: &str) -> Option<PathBuf> {
    let trimmed = line.trim();
    let path_str = trimmed
        .strip_prefix(FILE_PRINT_PREFIX)
        .or_else(|| trimmed.strip_prefix(FINAL_PATH_PREFIX))?
        .trim();
    if path_str.is_empty() {
        return None;
    }
    if path_str.starts_with('"')
        && let Ok(decoded) = serde_json::from_str::<String>(path_str)
    {
        let decoded = decoded.trim();
        if decoded.is_empty() {
            return None;
        }
        return Some(PathBuf::from(decoded));
    }
    Some(PathBuf::from(path_str))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Browser, PostProcessorArgument};

    #[test]
    fn parse_final_path_line_decodes_json_escaped_arabic_paths_and_plain_paths() {
        let json_line =
            r#"__BEARDL_FILE__"C:\\Users\\PC\\Downloads\\\u0627\u0633\u0647\u0644 \u0637\u0631\u064a\u0642.mp4""#;
        assert_eq!(
            parse_final_path_line(json_line),
            Some(PathBuf::from(r"C:\Users\PC\Downloads\اسهل طريق.mp4"))
        );

        let plain_line = "__BEARDL_FILE__C:\\Users\\PC\\Downloads\\video.mp4";
        assert_eq!(
            parse_final_path_line(plain_line),
            Some(PathBuf::from(r"C:\Users\PC\Downloads\video.mp4"))
        );
    }

    #[test]
    fn parses_discovery_with_leading_warnings_and_muxed_formats() {
        let raw = r#"WARNING: [tiktok] something non-json
{"id":"123","title":"مقطع تجريبي","webpage_url":"https://www.tiktok.com/@u/video/123","duration":42,"thumbnails":[{"url":"https://cdn.example/1.jpg"}],"formats":[{"format_id":"h264_720","ext":"mp4","width":720,"height":1280,"vcodec":"h264","acodec":"aac","filesize_approx":5242880},{"format_id":"h264_360","ext":"mp4","width":360,"height":640,"vcodec":"h264","acodec":"aac","tbr":400.0}]}"#;

        let res = parse_discovery_json(
            raw,
            "https://www.tiktok.com/@u/video/123",
            &AppSettings::default(),
        )
        .unwrap();
        let DiscoveryResult::Single(info) = res else {
            panic!("expected single media result");
        };
        assert_eq!(info.title, "مقطع تجريبي");
        assert_eq!(info.duration_secs, Some(42));
        assert_eq!(
            info.thumbnail_url.as_deref(),
            Some("https://cdn.example/1.jpg")
        );
        assert!(info.has_video_formats);
        assert!(info.has_audio_formats);
        assert_eq!(info.formats[0].format_id, "h264_720");
        assert!(info.formats[0].is_muxed());
    }

    #[test]
    fn parses_entries_and_avoids_cdn_stream_as_webpage_url() {
        let raw = r#"{"id":"post1","entries":[{"id":"clip1","fulltitle":"Clip One","url":"https://cdn.example/stream.mp4","formats":[{"format_id":"sd","ext":"mp4","height":480,"vcodec":"avc1","acodec":"none"}]}]}"#;
        let res = parse_discovery_json(raw, "https://x.com/user/status/1", &AppSettings::default())
            .unwrap();
        let info = &res.items()[0];
        assert_eq!(info.title, "Clip One");
        assert_eq!(info.url, "https://x.com/user/status/1");
        assert!(info.has_video_formats);
        assert!(!info.has_audio_formats);
    }

    #[test]
    fn extracts_subtitles_and_respects_auto_generated_and_super_resolutions() {
        let raw = r#"{
            "id": "vid1",
            "display_id": "vid1",
            "title": "Sample Video",
            "webpage_url": "https://example.com/watch?v=vid1",
            "formats": [
                {"format_id": "137", "ext": "mp4", "height": 1080, "vcodec": "avc1", "acodec": "none"},
                {"format_id": "721-sr", "ext": "mp4", "height": 4320, "vcodec": "vp9", "acodec": "none"},
                {"format_id": "sb0", "ext": "mhtml", "format_note": "storyboard", "vcodec": "none", "acodec": "none"}
            ],
            "subtitles": {
                "ar": [{"ext": "vtt", "name": "Arabic"}, {"ext": "srt", "name": "Arabic"}],
                "en": [{"ext": "vtt"}],
                "live_chat": [{"ext": "json"}]
            },
            "automatic_captions": {
                "fr": [{"ext": "vtt", "name": "French (auto)"}],
                "live_chat": [{"ext": "json"}]
            }
        }"#;

        let mut settings = AppSettings::default();
        settings.include_media_id_in_title = true;
        settings.include_auto_generated_subtitles = true;
        settings.include_super_resolutions = false;

        let res = parse_discovery_json(raw, "https://example.com/watch?v=vid1", &settings).unwrap();
        let info = &res.items()[0];
        assert_eq!(info.title, "Sample Video [vid1]");
        assert_eq!(info.formats.len(), 1);
        assert_eq!(info.formats[0].format_id, "137");
        assert_eq!(info.subtitles.len(), 3);
        assert_eq!(
            info.subtitles[0],
            SubtitleLanguage {
                code: "ar".into(),
                name: "Arabic".into(),
                is_auto_generated: false
            }
        );
        assert_eq!(
            info.subtitles[1],
            SubtitleLanguage {
                code: "en".into(),
                name: "en".into(),
                is_auto_generated: false
            }
        );
        assert_eq!(
            info.subtitles[2],
            SubtitleLanguage {
                code: "fr".into(),
                name: "French (auto)".into(),
                is_auto_generated: true
            }
        );

        // With auto-generated off and super-resolutions + no-id-in-title on:
        settings.include_media_id_in_title = false;
        settings.include_auto_generated_subtitles = false;
        settings.include_super_resolutions = true;
        let res2 =
            parse_discovery_json(raw, "https://example.com/watch?v=vid1", &settings).unwrap();
        let info2 = &res2.items()[0];
        assert_eq!(info2.title, "Sample Video");
        assert_eq!(info2.formats.len(), 2);
        assert_eq!(info2.subtitles.len(), 2);
    }

    #[test]
    fn flattens_nested_playlist_and_enforces_depth_and_cycle_guards() {
        let nested_ok = r#"{
            "_type": "playlist",
            "title": "My Playlist",
            "webpage_url": "https://example.com/pl",
            "entries": [
                null,
                {"id": "v1", "title": "First", "url": "https://example.com/v1"},
                {
                    "webpage_url": "https://example.com/sub",
                    "entries": [
                        {"id": "v2", "title": "Second", "url": "https://example.com/v2"}
                    ]
                }
            ]
        }"#;
        let res =
            parse_discovery_json(nested_ok, "https://example.com/pl", &AppSettings::default())
                .unwrap();
        assert!(res.is_playlist());
        assert_eq!(res.items().len(), 2);
        assert_eq!(res.items()[0].title, "First");
        assert_eq!(res.items()[1].title, "Second");

        // Cycle detection
        let cyclic = r#"{
            "_type": "playlist",
            "title": "Cycle",
            "webpage_url": "https://example.com/root",
            "entries": [
                {
                    "webpage_url": "https://example.com/root",
                    "entries": [{"id": "v1", "title": "Loop", "url": "https://example.com/v1"}]
                }
            ]
        }"#;
        assert!(
            parse_discovery_json(cyclic, "https://example.com/root", &AppSettings::default())
                .is_err()
        );

        // Max recursion depth 16 enforcement
        let mut deep_json = serde_json::json!({"id": "leaf", "title": "Leaf", "url": "https://example.com/leaf"});
        for i in 0..17 {
            deep_json = serde_json::json!({
                "webpage_url": format!("https://example.com/lvl/{i}"),
                "entries": [deep_json]
            });
        }
        let deep_str = serde_json::to_string(&deep_json).unwrap();
        assert!(
            parse_discovery_json(&deep_str, "https://example.com/top", &AppSettings::default())
                .is_err()
        );
    }

    #[test]
    fn detects_nested_youtube_tab_urls() {
        let raw: Value = serde_json::from_str(
            r#"{
                "webpage_url": "https://www.youtube.com/@chan",
                "entries": [
                    {"ie_key": "YoutubeTab", "url": "https://www.youtube.com/@chan/videos"},
                    {"ie_key": "YoutubeTab", "url": "https://www.youtube.com/@chan/shorts"},
                    {"ie_key": "Youtube", "url": "https://www.youtube.com/watch?v=abc"}
                ]
            }"#,
        )
        .unwrap();
        let tabs = detect_nested_tab_urls(&raw);
        assert_eq!(
            tabs,
            vec![
                "https://www.youtube.com/@chan/videos",
                "https://www.youtube.com/@chan/shorts"
            ]
        );
    }

    #[test]
    fn builds_discovery_args_with_all_options() {
        let mut settings = AppSettings::default();
        settings.limit_characters = true;
        settings.proxy_url = "http://127.0.0.1:8888".into();
        settings.cookies_browser = Browser::Firefox;
        settings.ytdlp_discovery_args = "--geo-bypass --user-agent \"Custom UA\"".into();
        let cred = CredentialPair {
            username: "alice".into(),
            password: "secret".into(),
        };
        let plugins = vec![PathBuf::from(r"C:\plugins\tiktok_fix")];
        let args = build_discovery_args(
            "https://example.com/watch?v=1",
            &settings,
            Some(&cred),
            Some(Path::new(r"C:\tools\ffmpeg.exe")),
            Some(Path::new(r"C:\tools\deno.exe")),
            &plugins,
        );

        assert!(args.contains(&"--dump-single-json".to_string()));
        assert!(args.contains(&"--ignore-errors".to_string()));
        assert!(args.contains(&"--windows-filenames".to_string()));
        assert!(args.contains(&"--proxy".to_string()));
        assert!(args.contains(&"http://127.0.0.1:8888".to_string()));
        assert!(args.contains(&"--cookies-from-browser".to_string()));
        assert!(args.contains(&"firefox".to_string()));
        assert!(args.contains(&"--username".to_string()));
        assert!(args.contains(&"alice".to_string()));
        assert!(args.contains(&"--password".to_string()));
        assert!(args.contains(&"secret".to_string()));
        assert!(args.contains(&"deno:C:\\tools\\deno.exe".to_string()));
        assert!(args.contains(&"--plugin-dir".to_string()));
        assert!(args.contains(&"--geo-bypass".to_string()));
        assert!(args.contains(&"Custom UA".to_string()));
        let dd = args.iter().position(|a| a == "--").unwrap();
        assert_eq!(args[dd + 1], "https://example.com/watch?v=1");
    }

    #[test]
    fn builds_download_args_with_full_options_and_export_description_guard() {
        let mut settings = AppSettings::default();
        settings.youtube_sponsor_block = true;
        settings.limit_speed = true;
        settings.speed_limit_kib = 2048;
        settings.proxy_url = "socks5://127.0.0.1:1080".into();
        settings.cookies_path = Some(PathBuf::from(r"C:\cookies.txt"));
        settings.use_aria = true;
        settings.aria_max_connections_per_server = 8;
        settings.aria_min_split_size_mib = 10;
        settings.preferred_video_codec = VideoCodec::H264;
        settings.preferred_audio_codec = AudioCodec::Aac;
        settings.preferred_frame_rate = FrameRate::Fps60;
        settings.preferred_subtitle_format = SubtitleFormat::Srt;
        settings.embed_subtitles = true;
        settings.embed_thumbnails = true;
        settings.embed_chapters = true;
        settings.postprocessing_threads = 4;
        settings.ytdlp_download_args = "--retries 5".into();

        let mut req = DownloadRequest::basic(
            "https://www.youtube.com/watch?v=abc",
            "My Video",
            PathBuf::from(r"C:\Downloads"),
            QualityPreset::SuggestedVideoResolution {
                height: Some(1080),
                worst: false,
                audio_bitrate_kbps: Some(192),
                worst_audio: false,
            },
        );
        req.file_type = MediaFileType::Mp4;
        req.custom_filename = Some("Custom:Name".into());
        req.playlist_position = Some(3);
        req.requires_playlist_items = true;
        req.subtitle_languages = vec![SubtitleLanguage {
            code: "ar".into(),
            name: "Arabic".into(),
            is_auto_generated: false,
        }];
        req.split_chapters = true;
        req.time_frame = crate::models::TimeFrame::parse("00:00:10", "00:01:00", Some(120));
        req.credential = Some(CredentialPair {
            username: String::new(),
            password: "vpass".into(),
        });
        req.post_processor_arg = Some(PostProcessorArgument {
            name: "fast".into(),
            post_processor: PostProcessor::None,
            executable: PpExecutable::FFmpeg,
            args: "-movflags +faststart".into(),
        });

        let plugins = vec![PathBuf::from(r"C:\plugins\srt_fix")];
        let args = build_download_args(
            &req,
            &settings,
            Some(Path::new(r"C:\tools\ffmpeg.exe")),
            Some(Path::new(r"C:\tools\deno.exe")),
            Some(Path::new(r"C:\tools\aria2c.exe")),
            &plugins,
        );

        // One-time description guard: false -> --no-write-description
        assert!(args.contains(&"--no-write-description".to_string()));
        assert!(!args.contains(&"--write-description".to_string()));

        assert!(args.contains(&"--sponsorblock-remove".to_string()));
        assert!(args.contains(&"--limit-rate".to_string()));
        assert!(args.contains(&"2048K".to_string()));
        assert!(args.contains(&"--proxy".to_string()));
        assert!(args.contains(&"--cookies".to_string()));
        assert!(args.contains(&"--downloader".to_string()));
        assert!(args.contains(&"C:\\tools\\aria2c.exe".to_string()));
        assert!(args.contains(&"--video-password".to_string()));
        assert!(args.contains(&"vpass".to_string()));
        assert!(args.contains(&"--remux-video".to_string()));
        assert!(args.contains(&"mp4".to_string()));
        assert!(args.contains(&"--playlist-items".to_string()));
        assert!(args.contains(&"3".to_string()));
        assert!(args.contains(&"--use-postprocessor".to_string()));
        assert!(args.contains(&"srt_fix".to_string()));
        assert!(args.contains(&"--sub-langs".to_string()));
        assert!(args.contains(&"ar,-live_chat".to_string()));
        assert!(args.contains(&"--sleep-subtitles".to_string()));
        assert!(args.contains(&"--embed-subs".to_string()));
        assert!(args.contains(&"--split-chapters".to_string()));
        assert!(args.contains(&"--embed-thumbnail".to_string()));
        assert!(args.contains(&"--embed-chapters".to_string()));
        assert!(args.contains(&"ffmpeg:-movflags +faststart -threads 4".to_string()));
        assert!(args.contains(&"Merger+ffmpeg_i:-ss 00:00:10 -t 00:00:50".to_string()));
        assert!(args.contains(&"--retries".to_string()));

        // Explicit opt-in enables --write-description and omits --no-write-description
        req.export_description = true;
        let args_with_desc = build_download_args(&req, &settings, None, None, None, &[]);
        assert!(args_with_desc.contains(&"--write-description".to_string()));
        assert!(!args_with_desc.contains(&"--no-write-description".to_string()));
    }

    #[test]
    fn builds_download_args_for_audio_ogg_webm_recode_and_avoid_opus() {
        let mut settings = AppSettings::default();
        settings.embed_thumbnails = true;
        settings.crop_audio_thumbnails = true;
        settings.preferred_audio_codec = AudioCodec::Any;

        // OGG maps to vorbis and crops audio thumbnails
        let mut ogg_req = DownloadRequest::basic(
            "https://www.youtube.com/watch?v=123",
            "Track",
            PathBuf::from(r"C:\Downloads"),
            QualityPreset::AudioOnly {
                format_id: None,
                ext: "ogg".into(),
            },
        );
        ogg_req.file_type = MediaFileType::Ogg;
        let ogg_args = build_download_args(
            &ogg_req,
            &settings,
            Some(Path::new(r"C:\tools\ffmpeg.exe")),
            None,
            None,
            &[],
        );
        assert!(ogg_args.contains(&"--extract-audio".to_string()));
        assert!(ogg_args.contains(&"--audio-format".to_string()));
        assert!(ogg_args.contains(&"vorbis".to_string()));
        assert!(ogg_args.contains(&"--no-write-description".to_string()));
        assert!(ogg_args.iter().any(|a| a.starts_with("before_dl:")));
        if cfg!(windows) {
            assert!(ogg_args.iter().any(|a| a.contains("acodec!=opus")));
        }

        // WEBM recodes and keeps opus allowed
        let mut webm_req = DownloadRequest::basic(
            "https://www.youtube.com/watch?v=123",
            "Clip",
            PathBuf::from(r"C:\Downloads"),
            QualityPreset::BestVideo,
        );
        webm_req.file_type = MediaFileType::Webm;
        let webm_args = build_download_args(&webm_req, &settings, None, None, None, &[]);
        assert!(webm_args.contains(&"--remux-video".to_string()));
        assert!(webm_args.contains(&"--recode-video".to_string()));
        assert!(webm_args.contains(&"webm".to_string()));
        assert!(webm_args.contains(&"+vcodec:vp9".to_string()));
        assert!(!webm_args.iter().any(|a| a.contains("acodec!=opus")));
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn discover_media_with_settings_resolves_nested_tabs_and_blocks_cycles() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("mock-ytdlp.cmd");
        let root_json = dir.path().join("root.json");
        let tab1_json = dir.path().join("tab1.json");
        let cycle_json = dir.path().join("cycle.json");

        std::fs::write(
            &root_json,
            r#"{"_type":"playlist","title":"Channel","webpage_url":"https://example.com/chan","entries":[{"ie_key":"YoutubeTab","url":"https://example.com/tab1"}]}"#,
        )
        .unwrap();
        std::fs::write(
            &tab1_json,
            r#"{"_type":"playlist","title":"Videos","webpage_url":"https://example.com/tab1","entries":[{"id":"v1","title":"Video One","url":"https://example.com/v1"}]}"#,
        )
        .unwrap();
        std::fs::write(
            &cycle_json,
            r#"{"_type":"playlist","title":"Loop","webpage_url":"https://example.com/loop","entries":[{"ie_key":"YoutubeTab","url":"https://example.com/loop"}]}"#,
        )
        .unwrap();

        let bat = format!(
            "@echo off\r\n\
             set \"LAST=\"\r\n\
             for %%A in (%*) do set \"LAST=%%~A\"\r\n\
             if \"%LAST%\"==\"https://example.com/chan\" type \"{}\"\r\n\
             if \"%LAST%\"==\"https://example.com/tab1\" type \"{}\"\r\n\
             if \"%LAST%\"==\"https://example.com/loop\" type \"{}\"\r\n",
            root_json.display(),
            tab1_json.display(),
            cycle_json.display()
        );
        std::fs::write(&script, bat).unwrap();

        let res = discover_media_with_settings(
            &script,
            "https://example.com/chan",
            &AppSettings::default(),
            None,
        )
        .await
        .unwrap();
        assert!(res.is_playlist());
        assert_eq!(res.items().len(), 1);
        assert_eq!(res.items()[0].title, "Video One");

        let cycle_err = discover_media_with_settings(
            &script,
            "https://example.com/loop",
            &AppSettings::default(),
            None,
        )
        .await;
        assert!(cycle_err.is_err());

        // Partial tab failure records failed tab URL while returning surviving items
        let partial_json = dir.path().join("partial.json");
        std::fs::write(
            &partial_json,
            r#"{"_type":"playlist","title":"Partial Channel","webpage_url":"https://example.com/partial","entries":[{"ie_key":"YoutubeTab","url":"https://example.com/tab1"},{"ie_key":"YoutubeTab","url":"https://example.com/bad-tab"}]}"#,
        )
        .unwrap();
        let bat_partial = format!(
            "@echo off\r\n\
             set \"LAST=\"\r\n\
             for %%A in (%*) do set \"LAST=%%~A\"\r\n\
             if \"%LAST%\"==\"https://example.com/partial\" type \"{}\" & exit /b 0\r\n\
             if \"%LAST%\"==\"https://example.com/tab1\" type \"{}\" & exit /b 0\r\n\
             if \"%LAST%\"==\"https://example.com/bad-tab\" echo tab error 1>&2 & exit /b 1\r\n",
            partial_json.display(),
            tab1_json.display(),
        );
        let partial_script = dir.path().join("mock-ytdlp-partial.cmd");
        std::fs::write(&partial_script, bat_partial).unwrap();

        let partial_res = discover_media_with_settings(
            &partial_script,
            "https://example.com/partial",
            &AppSettings::default(),
            None,
        )
        .await
        .unwrap();
        assert_eq!(partial_res.items().len(), 1);
        assert_eq!(partial_res.items()[0].title, "Video One");
        assert_eq!(
            partial_res.failed_urls(),
            &["https://example.com/bad-tab".to_string()]
        );
    }

    #[test]
    fn parses_progress_and_handles_na_fields() {
        let line = "[BearDL:Progress]| 65.4%| 14.2MiB/s|00:42|1024|NA|2048";
        let progress = parse_progress_line(line).unwrap();
        assert!((progress.percent - 65.4).abs() < 0.01);
        assert_eq!(progress.speed_text.as_deref(), Some("14.2MiB/s"));
        assert_eq!(progress.eta_text.as_deref(), Some("00:42"));
        assert_eq!(progress.downloaded_bytes, Some(1024));
        assert_eq!(progress.total_bytes, Some(2048));

        let yield_line = "[BearDL] Progress;downloading;1048576;2097152;NA;2097152.0;5";
        let y_prog = parse_progress_line(yield_line).unwrap();
        assert!((y_prog.percent - 50.0).abs() < 0.01);
        assert_eq!(y_prog.speed_text.as_deref(), Some("2.00MiB/s"));
        assert_eq!(y_prog.eta_text.as_deref(), Some("00:05"));

        let na_line = "[BearDL:Progress]|NA|NA|NA|NA|NA|NA";
        let na_progress = parse_progress_line(na_line).unwrap();
        assert_eq!(na_progress.percent, 0.0);
        assert_eq!(na_progress.speed_text, None);
    }

    #[test]
    fn parses_final_path_with_arabic_and_spaces() {
        let line = r#"[BearDL:AfterMove]C:\Users\Test\Downloads\مقطع تجريبي (1080p).mp4"#;
        assert_eq!(
            parse_final_path_line(line),
            Some(PathBuf::from(
                r#"C:\Users\Test\Downloads\مقطع تجريبي (1080p).mp4"#
            ))
        );
        let new_line = r#"__BEARDL_FILE__C:\Users\Test\Downloads\مقطع تجريبي (1080p).mp4"#;
        assert_eq!(
            parse_final_path_line(new_line),
            Some(PathBuf::from(
                r#"C:\Users\Test\Downloads\مقطع تجريبي (1080p).mp4"#
            ))
        );
    }

    #[test]
    fn video_with_audio_on_mp4_never_emits_extract_audio_and_builds_format() {
        let mut req = DownloadRequest::basic(
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "Video With Specific Audio",
            PathBuf::from(r"C:\Downloads"),
            QualityPreset::VideoWithAudio {
                video_format_id: None,
                audio_format_id: Some("140".to_string()),
                worst_video: false,
                worst_audio: false,
                has_muxed_audio: false,
                label: "Best Video + 140".to_string(),
            },
        );
        req.file_type = MediaFileType::Mp4;

        let settings = AppSettings::default();
        let args = build_download_args(&req, &settings, None, None, None, &[]);
        assert!(!args.contains(&"--extract-audio".to_string()));
        assert!(args.windows(2).any(|w| w == ["--remux-video", "mp4"]));
        assert!(args.windows(2).any(|w| w == ["--format", "bestvideo*+140/best"]));

        // Even legacy AudioOnly preset with an explicit video file_type must not emit --extract-audio
        req.quality = QualityPreset::AudioOnly {
            format_id: Some("140".to_string()),
            ext: "mp4".to_string(),
        };
        let guarded_args = build_download_args(&req, &settings, None, None, None, &[]);
        assert!(!guarded_args.contains(&"--extract-audio".to_string()));
        assert!(guarded_args.windows(2).any(|w| w == ["--remux-video", "mp4"]));
        assert!(guarded_args.windows(2).any(|w| w == ["--format", "bestvideo*+140/best"]));

        // Muxed video format without explicit audio override keeps single format ID
        req.quality = QualityPreset::VideoWithAudio {
            video_format_id: Some("22".to_string()),
            audio_format_id: None,
            worst_video: false,
            worst_audio: false,
            has_muxed_audio: true,
            label: "720p".to_string(),
        };
        let muxed_args = build_download_args(&req, &settings, None, None, None, &[]);
        assert!(muxed_args.windows(2).any(|w| w == ["--format", "22"]));
    }

    #[test]
    fn remove_source_data_emits_metadata_strip_when_embed_metadata_enabled() {
        let mut req = DownloadRequest::basic(
            "https://example.com/watch?v=1",
            "Track",
            PathBuf::from(r"C:\Downloads"),
            QualityPreset::BestVideo,
        );
        req.playlist_position = Some(2);

        let mut disabled = AppSettings::default();
        disabled.embed_metadata = true;
        disabled.remove_source_data = false;
        let args_disabled = build_download_args(&req, &disabled, None, None, None, &[]);
        assert!(!args_disabled.iter().any(|a| a.contains("-metadata comment=")));
        assert!(args_disabled.contains(&"Metadata+ffmpeg:-metadata track=2".to_string()));

        let mut enabled = AppSettings::default();
        enabled.embed_metadata = true;
        enabled.remove_source_data = true;
        let args_enabled = build_download_args(&req, &enabled, None, None, None, &[]);
        assert!(args_enabled.iter().any(|a| {
            a.starts_with("Metadata+ffmpeg:-metadata track=2 ")
                && a.contains("-metadata comment=")
                && a.contains("-metadata description=")
                && a.contains("-metadata synopsis=")
                && a.contains("-metadata purl=")
                && a.contains("-metadata encoded_by=")
                && a.contains("-metadata encoder=")
        }));

        // When embed_metadata is false, neither --embed-metadata nor stripping is emitted
        let mut no_embed = AppSettings::default();
        no_embed.embed_metadata = false;
        no_embed.remove_source_data = true;
        let args_no_embed = build_download_args(&req, &no_embed, None, None, None, &[]);
        assert!(!args_no_embed.contains(&"--embed-metadata".to_string()));
        assert!(!args_no_embed.iter().any(|a| a.contains("-metadata comment=")));
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn discover_batch_entries_preserves_suggested_save_folder_on_media_info() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("mock-ytdlp-batch.cmd");
        let item_json = dir.path().join("item.json");
        std::fs::write(
            &item_json,
            r#"{"id":"v1","title":"Original Title","webpage_url":"https://example.com/v1"}"#,
        )
        .unwrap();
        let bat = format!("@echo off\r\ntype \"{}\"\r\n", item_json.display());
        std::fs::write(&script, bat).unwrap();

        let custom_folder = dir.path().join("CustomSub");
        let entries = vec![BatchFileEntry {
            url: "https://example.com/v1".to_string(),
            suggested_filename: Some("Custom Name".to_string()),
            suggested_save_folder: Some(custom_folder.clone()),
        }];

        let res = discover_batch_entries(
            &script,
            "Batch",
            "batch.txt",
            &entries,
            &AppSettings::default(),
            None,
        )
        .await
        .unwrap();

        assert_eq!(res.items().len(), 1);
        assert_eq!(res.items()[0].title, "Custom Name");
        assert_eq!(res.items()[0].suggested_save_folder, Some(custom_folder));
    }
}
