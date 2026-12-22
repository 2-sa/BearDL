use beardl_core::batch::parse_batch_content;
use beardl_core::config::{default_config_path, default_data_dir, load_settings, save_settings};
use beardl_core::duplicates::DuplicateDownload;
use beardl_core::error::CoreError;
use beardl_core::history::{HistoricDownload, HistorySort, HistoryStore};
use beardl_core::keyring::{CredentialEntry, KeyringStore};
use beardl_core::media_language::{resolve_audio_plan, resolve_preferred_subtitles};
use beardl_core::models::{
    AppSettings, CredentialPair, DiscoveryResult, DownloadEvent, DownloadId, DownloadRequest,
    MediaFileType, QualityPreset,
};
#[cfg(test)]
use beardl_core::models::HistoryLength;
use beardl_core::process::resolve_all_tools;
#[cfg(test)]
use beardl_core::process::ResolvedTools;
use beardl_core::queue::DownloadManager;
use beardl_core::recovery::RecoveryStore;
use beardl_core::thumbnails::ThumbnailCache;
use beardl_core::updater::{UpdateInfo, check_github_updates};
use beardl_core::ytdlp::{
    discover_batch_entries_with_keyring, discover_media_with_settings,
};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Semaphore;

const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(120);
const BATCH_DISCOVERY_TIMEOUT: Duration = Duration::from_secs(180);

pub fn image_from_bytes(bytes: &[u8]) -> Option<Arc<gpui::Image>> {
    if bytes.is_empty() {
        return None;
    }

    let format = if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        gpui::ImageFormat::Png
    } else if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        gpui::ImageFormat::Jpeg
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        gpui::ImageFormat::Webp
    } else {
        return None;
    };

    Some(Arc::new(gpui::Image::from_bytes(format, bytes.to_vec())))
}

pub struct CoreBridge {
    rt: tokio::runtime::Runtime,
    manager: Arc<DownloadManager>,
    settings: Arc<Mutex<AppSettings>>,
    config_path: PathBuf,
    history: Option<Arc<HistoryStore>>,
    keyring: Option<Arc<KeyringStore>>,
    thumbnails: Arc<ThumbnailCache>,
    fast_download_sem: Arc<Semaphore>,
    event_rx: async_channel::Receiver<DownloadEvent>,
}

impl CoreBridge {
    pub fn new() -> Self {
        Self::with_paths(default_config_path(), default_data_dir())
    }

    pub fn with_paths(config_path: PathBuf, data_dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&data_dir);
        let settings = load_settings(&config_path);
        let tools = resolve_all_tools(&settings);

        let history = HistoryStore::open(data_dir.join("history.db"))
            .ok()
            .map(Arc::new);
        if let Some(ref h) = history {
            let _ = h.prune(settings.history_length);
        }
        let recovery = RecoveryStore::open(data_dir.join("recovery.db"))
            .ok()
            .map(Arc::new);
        let keyring = KeyringStore::open(data_dir.join("keyring.json"))
            .ok()
            .map(Arc::new);

        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .max_blocking_threads(4)
            .enable_all()
            .build()
            .expect("failed to build tokio runtime");

        let (manager, mut core_rx) =
            DownloadManager::with_settings_and_tools(settings.clone(), tools);
        let manager = manager.with_stores(history.clone(), recovery);

        let (event_tx, event_rx) = async_channel::unbounded();
        rt.spawn(async move {
            while let Some(ev) = core_rx.recv().await {
                if event_tx.send(ev).await.is_err() {
                    break;
                }
            }
        });

        Self {
            rt,
            manager,
            settings: Arc::new(Mutex::new(settings)),
            config_path,
            history,
            keyring,
            thumbnails: Arc::new(ThumbnailCache::new()),
            fast_download_sem: Arc::new(Semaphore::new(2)),
            event_rx,
        }
    }

    pub fn settings(&self) -> AppSettings {
        self.settings.lock().unwrap().clone()
    }

    #[cfg(test)]
    pub fn resolved_tools(&self) -> ResolvedTools {
        let settings = self.settings();
        resolve_all_tools(&settings)
    }

    #[cfg(test)]
    pub fn resolved_ytdlp(&self) -> Option<PathBuf> {
        self.resolved_tools().ytdlp
    }

    pub fn event_receiver(&self) -> async_channel::Receiver<DownloadEvent> {
        self.event_rx.clone()
    }

    pub fn discover(
        &self,
        raw_input: String,
        credential: Option<CredentialPair>,
    ) -> async_channel::Receiver<Result<DiscoveryResult, CoreError>> {
        let (tx, rx) = async_channel::bounded(1);
        let settings = self.settings();
        let tools = resolve_all_tools(&settings);

        self.rt.spawn(async move {
            let result = match tools.ytdlp {
                Some(bin) => match tokio::time::timeout(
                    DISCOVERY_TIMEOUT,
                    discover_media_with_settings(&bin, &raw_input, &settings, credential.as_ref()),
                )
                .await
                {
                    Ok(res) => res,
                    Err(_) => Err(CoreError::DiscoveryFailed {
                        exit_code: None,
                        stderr: "timed out after 120s".to_string(),
                    }),
                },
                None => Err(CoreError::ExecutableNotFound {
                    tool: "yt-dlp".to_string(),
                    path: String::new(),
                }),
            };
            let _ = tx.send(result).await;
        });

        rx
    }

    pub fn discover_batch(
        &self,
        path: PathBuf,
        credential: Option<CredentialPair>,
    ) -> async_channel::Receiver<Result<Vec<DiscoveryResult>, CoreError>> {
        let allow_auto_keyring = self.settings().auto_use_keyring_credentials;
        self.discover_batch_with_auto_keyring(path, credential, allow_auto_keyring)
    }

    pub fn discover_batch_with_auto_keyring(
        &self,
        path: PathBuf,
        credential: Option<CredentialPair>,
        allow_auto_keyring: bool,
    ) -> async_channel::Receiver<Result<Vec<DiscoveryResult>, CoreError>> {
        let (tx, rx) = async_channel::bounded(1);
        let settings = self.settings();
        let tools = resolve_all_tools(&settings);
        let keyring_entries =
            if credential.is_none() && allow_auto_keyring && settings.auto_use_keyring_credentials {
                self.keyring_list()
            } else {
                Vec::new()
            };

        self.rt.spawn(async move {
            let result = match tools.ytdlp {
                None => Err(CoreError::ExecutableNotFound {
                    tool: "yt-dlp".to_string(),
                    path: String::new(),
                }),
                Some(bin) => {
                    let read_res = tokio::task::spawn_blocking({
                        let path = path.clone();
                        move || std::fs::read_to_string(&path)
                    })
                    .await;

                    match read_res {
                        Ok(Ok(content)) => {
                            let entries = parse_batch_content(&content);
                            if entries.is_empty() {
                                Err(CoreError::ParseError(
                                    "Batch file contains no valid URLs".to_string(),
                                ))
                            } else {
                                let title = path
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .filter(|s| !s.is_empty())
                                    .unwrap_or("Batch")
                                    .to_string();
                                let source_url = path.to_string_lossy().into_owned();
                                match tokio::time::timeout(
                                    BATCH_DISCOVERY_TIMEOUT,
                                    discover_batch_entries_with_keyring(
                                        &bin,
                                        &title,
                                        &source_url,
                                        &entries,
                                        &settings,
                                        credential.as_ref(),
                                        &keyring_entries,
                                    ),
                                )
                                .await
                                {
                                    Ok(Ok(discovered)) => Ok(vec![discovered]),
                                    Ok(Err(err)) => Err(err),
                                    Err(_) => Err(CoreError::DiscoveryFailed {
                                        exit_code: None,
                                        stderr: "batch discovery timed out".to_string(),
                                    }),
                                }
                            }
                        }
                        Ok(Err(err)) => Err(CoreError::Io(err)),
                        Err(err) => Err(CoreError::ParseError(format!(
                            "Batch read task failed: {err}"
                        ))),
                    }
                }
            };
            let _ = tx.send(result).await;
        });

        rx
    }

    pub fn fast_download(
        &self,
        url: String,
        as_audio: Option<bool>,
        save_dir: PathBuf,
        credential: Option<CredentialPair>,
    ) -> async_channel::Receiver<Result<Vec<DownloadId>, CoreError>> {
        let (tx, rx) = async_channel::bounded(1);
        let settings = self.settings();
        let tools = resolve_all_tools(&settings);
        let manager = Arc::clone(&self.manager);
        let sem = Arc::clone(&self.fast_download_sem);
        let effective_cred = credential.or_else(|| {
            if settings.auto_use_keyring_credentials {
                self.keyring
                    .as_ref()
                    .and_then(|k| k.find_for_url(&url))
                    .map(|entry| entry.to_pair())
            } else {
                None
            }
        });

        self.rt.spawn(async move {
            let result = async {
                let _permit = sem.acquire_owned().await.map_err(|_| CoreError::Cancelled)?;
                let bin = tools.ytdlp.ok_or_else(|| CoreError::ExecutableNotFound {
                    tool: "yt-dlp".to_string(),
                    path: String::new(),
                })?;

                let discovered = tokio::time::timeout(
                    DISCOVERY_TIMEOUT,
                    discover_media_with_settings(&bin, &url, &settings, effective_cred.as_ref()),
                )
                .await
                .map_err(|_| CoreError::DiscoveryFailed {
                    exit_code: None,
                    stderr: "timed out after 120s".to_string(),
                })??;

                let requests = build_fast_download_requests(
                    &discovered,
                    as_audio,
                    &save_dir,
                    &settings,
                    effective_cred,
                )?;
                manager.enqueue_batch(requests).await
            }
            .await;

            let _ = tx.send(result).await;
        });

        rx
    }

    pub fn enqueue(&self, request: DownloadRequest) {
        let manager = Arc::clone(&self.manager);
        self.rt.spawn(async move {
            let _ = manager.enqueue(request).await;
        });
    }

    pub fn enqueue_batch(&self, requests: Vec<DownloadRequest>) {
        if requests.is_empty() {
            return;
        }
        let manager = Arc::clone(&self.manager);
        self.rt.spawn(async move {
            let _ = manager.enqueue_batch(requests).await;
        });
    }

    pub fn pause(&self, id: DownloadId) {
        let manager = Arc::clone(&self.manager);
        self.rt.spawn(async move {
            manager.pause(id).await;
        });
    }

    pub fn resume(&self, id: DownloadId) {
        let manager = Arc::clone(&self.manager);
        self.rt.spawn(async move {
            manager.resume(id).await;
        });
    }

    pub fn cancel(&self, id: DownloadId) {
        let manager = Arc::clone(&self.manager);
        self.rt.spawn(async move {
            manager.cancel(id).await;
        });
    }

    pub fn stop_all(&self) {
        let manager = Arc::clone(&self.manager);
        self.rt.spawn(async move {
            manager.stop_all().await;
        });
    }

    pub fn retry(&self, id: DownloadId) {
        let manager = Arc::clone(&self.manager);
        self.rt.spawn(async move {
            let _ = manager.retry(id).await;
        });
    }

    pub fn retry_all_failed(&self) {
        let manager = Arc::clone(&self.manager);
        self.rt.spawn(async move {
            let _ = manager.retry_all_failed().await;
        });
    }

    pub fn clear_queued(&self) {
        let manager = Arc::clone(&self.manager);
        self.rt.spawn(async move {
            let _ = manager.clear_queued().await;
        });
    }

    pub fn clear_completed(&self) {
        let manager = Arc::clone(&self.manager);
        self.rt.spawn(async move {
            let _ = manager.clear_completed().await;
        });
    }

    pub fn check_duplicates(&self, requests: &[DownloadRequest]) -> Vec<DuplicateDownload> {
        self.rt
            .block_on(self.manager.check_duplicates(requests))
            .unwrap_or_default()
    }

    pub fn pending_recovery_count(&self) -> usize {
        self.rt.block_on(self.manager.pending_recovery_count())
    }

    pub fn recover_all(&self) -> usize {
        self.rt
            .block_on(self.manager.recover_all())
            .map(|ids| ids.len())
            .unwrap_or(0)
    }

    pub fn discard_recovery(&self) {
        let _ = self.rt.block_on(self.manager.discard_recovery());
    }

    pub fn get_log(&self, id: DownloadId) -> async_channel::Receiver<String> {
        let (tx, rx) = async_channel::bounded(1);
        let manager = Arc::clone(&self.manager);
        self.rt.spawn(async move {
            let log = manager.get_log(id).await;
            let _ = tx.send(log).await;
        });
        rx
    }

    pub fn fetch_thumbnail(&self, url: String) -> async_channel::Receiver<Option<Arc<gpui::Image>>> {
        let (tx, rx) = async_channel::bounded(1);
        let cache = Arc::clone(&self.thumbnails);
        self.rt.spawn(async move {
            let img = cache
                .get_bytes(&url)
                .await
                .and_then(|bytes| image_from_bytes(&bytes));
            let _ = tx.send(img).await;
        });
        rx
    }

    pub fn history_list(
        &self,
        query: &str,
        sort: HistorySort,
    ) -> Result<Vec<HistoricDownload>, CoreError> {
        match &self.history {
            Some(store) => store.list(query, sort),
            None => Ok(Vec::new()),
        }
    }

    pub fn history_remove(&self, url: &str) -> Result<(), CoreError> {
        match &self.history {
            Some(store) => store.remove(url),
            None => Ok(()),
        }
    }

    pub fn history_clear(&self) -> Result<(), CoreError> {
        match &self.history {
            Some(store) => store.clear(),
            None => Ok(()),
        }
    }

    #[cfg(test)]
    pub fn history_prune(&self, retention: HistoryLength) -> Result<usize, CoreError> {
        match &self.history {
            Some(store) => store.prune(retention),
            None => Ok(0),
        }
    }

    pub fn keyring_list(&self) -> Vec<CredentialEntry> {
        self.keyring
            .as_ref()
            .map(|k| k.list())
            .unwrap_or_default()
    }

    pub fn keyring_upsert(&self, entry: CredentialEntry) -> Result<CredentialEntry, CoreError> {
        match &self.keyring {
            Some(store) => store.upsert(entry),
            None => Err(CoreError::KeyringError(
                "Keyring store is not available".to_string(),
            )),
        }
    }

    pub fn keyring_remove(&self, id: &str) -> Result<bool, CoreError> {
        match &self.keyring {
            Some(store) => store.remove(id),
            None => Ok(false),
        }
    }

    pub fn keyring_find_for_url(&self, url: &str) -> Option<CredentialEntry> {
        self.keyring
            .as_ref()
            .and_then(|store| store.find_for_url(url))
    }

    pub fn check_updates(
        &self,
        current_version: &str,
        allow_preview: bool,
    ) -> async_channel::Receiver<Result<Option<UpdateInfo>, CoreError>> {
        let (tx, rx) = async_channel::bounded(1);
        let version = current_version.to_string();
        self.rt.spawn(async move {
            let res = check_github_updates(&version, allow_preview).await;
            let _ = tx.send(res).await;
        });
        rx
    }

    pub fn pick_folder(&self, initial: Option<PathBuf>) -> async_channel::Receiver<Option<PathBuf>> {
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new();
            if let Some(dir) = initial.filter(|p| p.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            let picked = dialog.pick_folder();
            let _ = tx.send_blocking(picked);
        });
        rx
    }

    pub fn pick_file(
        &self,
        title: &str,
        filters: &[(&str, &[&str])],
    ) -> async_channel::Receiver<Option<PathBuf>> {
        let (tx, rx) = async_channel::bounded(1);
        let title_owned = title.to_string();
        let filters_owned: Vec<(String, Vec<String>)> = filters
            .iter()
            .map(|(name, exts)| {
                (
                    (*name).to_string(),
                    exts.iter().map(|ext| (*ext).to_string()).collect(),
                )
            })
            .collect();

        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new();
            if !title_owned.trim().is_empty() {
                dialog = dialog.set_title(&title_owned);
            }
            for (name, exts) in &filters_owned {
                let ext_refs: Vec<&str> = exts.iter().map(String::as_str).collect();
                dialog = dialog.add_filter(name, &ext_refs);
            }
            let picked = dialog.pick_file();
            let _ = tx.send_blocking(picked);
        });
        rx
    }

    pub fn apply_settings(&self, new_settings: AppSettings) -> Result<AppSettings, CoreError> {
        let normalized = new_settings.normalized();
        save_settings(&self.config_path, &normalized)?;

        {
            let mut guard = self.settings.lock().unwrap();
            *guard = normalized.clone();
        }

        if let Some(ref h) = self.history {
            let _ = h.prune(normalized.history_length);
        }

        self.rt
            .block_on(self.manager.update_settings(normalized.clone()));

        Ok(normalized)
    }

    pub fn shutdown(&self) {
        self.rt.block_on(self.manager.shutdown());
    }
}

pub fn build_fast_download_requests(
    discovered: &DiscoveryResult,
    as_audio: Option<bool>,
    save_dir: &Path,
    settings: &AppSettings,
    credential: Option<CredentialPair>,
) -> Result<Vec<DownloadRequest>, CoreError> {
    let prev = &settings.previous_download;
    let file_type = match as_audio {
        Some(true) => {
            if prev.file_type.is_audio() {
                prev.file_type
            } else {
                MediaFileType::Mp3
            }
        }
        Some(false) => {
            if prev.file_type.is_video() {
                prev.file_type
            } else {
                MediaFileType::Mp4
            }
        }
        None => prev.file_type,
    };

    let quality = if file_type.is_audio() {
        QualityPreset::AudioOnly {
            format_id: None,
            ext: file_type.ext_no_dot().to_string(),
        }
    } else {
        QualityPreset::BestVideo
    };

    let effective_save_dir = if !save_dir.as_os_str().is_empty() {
        save_dir.to_path_buf()
    } else if let Some(ref folder) = prev.save_folder {
        folder.clone()
    } else {
        settings.download_dir.clone()
    };

    match discovered {
        DiscoveryResult::Single(media) => {
            let is_youtube = media.url.to_ascii_lowercase().contains("youtube");
            let avoid_opus = cfg!(windows)
                && is_youtube
                && settings.preferred_audio_codec == beardl_core::models::AudioCodec::Any
                && file_type != MediaFileType::Webm;
            let plan = resolve_audio_plan(
                &media.formats,
                file_type,
                &settings.preferred_audio_language,
                settings.keep_original_audio_with_preferred,
                avoid_opus,
            );
            let effective_file_type = plan.effective_file_type;
            let effective_quality = match plan.primary_audio_format_id {
                Some(primary) if effective_file_type.is_audio() => QualityPreset::AudioOnly {
                    format_id: Some(primary),
                    ext: effective_file_type.ext_no_dot().to_string(),
                },
                Some(primary) => QualityPreset::VideoWithAudio {
                    video_format_id: None,
                    audio_format_id: Some(primary),
                    worst_video: false,
                    worst_audio: false,
                    has_muxed_audio: false,
                    label: String::new(),
                },
                None => quality,
            };
            let subtitle_languages = resolve_preferred_subtitles(
                &media.subtitles,
                &settings.preferred_subtitle_language,
                settings.include_auto_generated_subtitles,
            );
            let item_save_dir = media
                .suggested_save_folder
                .clone()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(effective_save_dir);
            Ok(vec![DownloadRequest {
                url: media.url.clone(),
                title: media.title.clone(),
                save_dir: item_save_dir,
                quality: effective_quality,
                file_type: effective_file_type,
                custom_filename: None,
                playlist_position: None,
                requires_playlist_items: false,
                subtitle_languages,
                split_chapters: prev.split_chapters,
                export_description: false,
                exclude_from_history: prev.exclude_from_history,
                time_frame: None,
                credential,
                post_processor_arg: None,
                thumbnail_url: media.thumbnail_url.clone(),
                duration_secs: media.duration_secs,
                suggested_save_folder: media.suggested_save_folder.clone(),
                suggested_filename: None,
                use_best_quality: false,
                secondary_audio_format_id: plan.secondary_audio_format_id,
                use_audio_multistreams: plan.use_audio_multistreams,
            }])
        }
        DiscoveryResult::Playlist(playlist) => {
            if playlist.items.is_empty() {
                return Err(CoreError::ParseError(
                    "Playlist contains no downloadable media items".to_string(),
                ));
            }
            let mut items: Vec<(usize, &_)> = playlist
                .items
                .iter()
                .enumerate()
                .map(|(i, item)| (i + 1, item))
                .collect();
            if prev.reverse_download_order {
                items.reverse();
            }

            let requests = items
                .into_iter()
                .map(|(pos, item)| {
                    let title = if prev.number_titles {
                        format!("{pos:02} - {}", item.title)
                    } else {
                        item.title.clone()
                    };
                    let requires_playlist_items = item.url == playlist.url;
                    let item_save_dir = item
                        .suggested_save_folder
                        .clone()
                        .filter(|p| !p.as_os_str().is_empty())
                        .unwrap_or_else(|| effective_save_dir.clone());
                    let is_youtube = item.url.to_ascii_lowercase().contains("youtube");
                    let avoid_opus = cfg!(windows)
                        && is_youtube
                        && settings.preferred_audio_codec == beardl_core::models::AudioCodec::Any
                        && file_type != MediaFileType::Webm;
                    let plan = resolve_audio_plan(
                        &item.formats,
                        file_type,
                        &settings.preferred_audio_language,
                        settings.keep_original_audio_with_preferred,
                        avoid_opus,
                    );
                    let item_file_type = plan.effective_file_type;
                    let item_quality = match plan.primary_audio_format_id {
                        Some(primary) if item_file_type.is_audio() => QualityPreset::AudioOnly {
                            format_id: Some(primary),
                            ext: item_file_type.ext_no_dot().to_string(),
                        },
                        Some(primary) => QualityPreset::VideoWithAudio {
                            video_format_id: None,
                            audio_format_id: Some(primary),
                            worst_video: false,
                            worst_audio: false,
                            has_muxed_audio: false,
                            label: String::new(),
                        },
                        None => quality.clone(),
                    };
                    let subtitle_languages = resolve_preferred_subtitles(
                        &item.subtitles,
                        &settings.preferred_subtitle_language,
                        settings.include_auto_generated_subtitles,
                    );
                    DownloadRequest {
                        url: item.url.clone(),
                        title,
                        save_dir: item_save_dir,
                        quality: item_quality,
                        file_type: item_file_type,
                        custom_filename: None,
                        playlist_position: Some(pos),
                        requires_playlist_items,
                        subtitle_languages,
                        split_chapters: prev.split_chapters,
                        export_description: false,
                        exclude_from_history: prev.exclude_from_history,
                        time_frame: None,
                        credential: credential.clone(),
                        post_processor_arg: None,
                        thumbnail_url: item.thumbnail_url.clone(),
                        duration_secs: item.duration_secs,
                        suggested_save_folder: item.suggested_save_folder.clone(),
                        suggested_filename: None,
                        use_best_quality: false,
                        secondary_audio_format_id: plan.secondary_audio_format_id,
                        use_audio_multistreams: plan.use_audio_multistreams,
                    }
                })
                .collect();
            Ok(requests)
        }
    }
}

impl Drop for CoreBridge {
    fn drop(&mut self) {
        if tokio::runtime::Handle::try_current().is_err() {
            self.shutdown();
        }
    }
}

impl Default for CoreBridge {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use beardl_core::models::{Language, MediaInfo, PlaylistInfo, ThemeMode};

    #[test]
    fn image_from_bytes_detects_png_jpeg_webp_and_rejects_unknown() {
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00];
        let img_png = image_from_bytes(&png).unwrap();
        assert_eq!(img_png.format, gpui::ImageFormat::Png);

        let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
        let img_jpg = image_from_bytes(&jpeg).unwrap();
        assert_eq!(img_jpg.format, gpui::ImageFormat::Jpeg);

        let webp = b"RIFF\x24\x00\x00\x00WEBPVP8 ";
        let img_webp = image_from_bytes(webp).unwrap();
        assert_eq!(img_webp.format, gpui::ImageFormat::Webp);

        assert!(image_from_bytes(&[]).is_none());
        assert!(image_from_bytes(b"<html>not an image</html>").is_none());
    }

    #[test]
    fn build_fast_download_requests_respects_audio_override_and_never_exports_description() {
        let mut settings = AppSettings::default();
        settings.previous_download.file_type = MediaFileType::Mkv;
        settings.previous_download.split_chapters = true;
        settings.previous_download.exclude_from_history = true;
        settings.previous_download.number_titles = true;
        settings.previous_download.reverse_download_order = true;

        let mut single = DiscoveryResult::Single(Box::new(MediaInfo {
            id: "1".into(),
            url: "https://example.com/v1".into(),
            title: "Video One".into(),
            suggested_save_folder: Some(PathBuf::from("D:/BatchOut")),
            ..Default::default()
        }));

        let audio_reqs = build_fast_download_requests(
            &single,
            Some(true),
            Path::new("C:/Out"),
            &settings,
            None,
        )
        .unwrap();
        assert_eq!(audio_reqs.len(), 1);
        assert_eq!(audio_reqs[0].save_dir, PathBuf::from("D:/BatchOut"));
        assert_eq!(
            audio_reqs[0].suggested_save_folder.as_deref(),
            Some(Path::new("D:/BatchOut"))
        );
        if let DiscoveryResult::Single(ref mut m) = single {
            m.suggested_save_folder = None;
        }
        assert_eq!(audio_reqs[0].file_type, MediaFileType::Mp3);
        assert!(matches!(
            audio_reqs[0].quality,
            QualityPreset::AudioOnly { .. }
        ));
        assert!(!audio_reqs[0].export_description);
        assert!(audio_reqs[0].split_chapters);
        assert!(audio_reqs[0].exclude_from_history);

        let playlist = DiscoveryResult::Playlist(PlaylistInfo {
            title: "My List".into(),
            url: "https://example.com/list".into(),
            items: vec![
                MediaInfo {
                    id: "a".into(),
                    url: "https://example.com/a".into(),
                    title: "First".into(),
                    ..Default::default()
                },
                MediaInfo {
                    id: "b".into(),
                    url: "https://example.com/list".into(),
                    title: "Second".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        });

        let pl_reqs = build_fast_download_requests(
            &playlist,
            None,
            Path::new("C:/Out"),
            &settings,
            None,
        )
        .unwrap();
        assert_eq!(pl_reqs.len(), 2);
        // Reversed order + numbered titles
        assert_eq!(pl_reqs[0].title, "02 - Second");
        assert!(pl_reqs[0].requires_playlist_items);
        assert_eq!(pl_reqs[0].playlist_position, Some(2));
        assert_eq!(pl_reqs[1].title, "01 - First");
        assert!(!pl_reqs[1].requires_playlist_items);
        assert!(!pl_reqs[0].export_description);
        assert!(!pl_reqs[1].export_description);
    }

    #[test]
    fn core_bridge_applies_settings_and_manages_history_keyring_recovery_and_duplicates() {
        let base = std::env::temp_dir().join(format!("beardl-ui-runtime-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        let config_path = base.join("settings.json");
        let data_dir = base.join("data");
        let missing_ytdlp = base.join("missing-yt-dlp.exe");
        let stub_ytdlp = base.join("stub-yt-dlp.exe");
        std::fs::write(&stub_ytdlp, b"stub").unwrap();

        let bridge = CoreBridge::with_paths(config_path.clone(), data_dir.clone());
        let mut next = bridge.settings();
        next.language = Language::English;
        next.theme = ThemeMode::Dark;
        next.max_concurrent_downloads = 99;
        next.ytdlp_path = Some(missing_ytdlp);

        let applied = bridge.apply_settings(next).unwrap();
        assert_eq!(applied.language, Language::English);
        assert_eq!(applied.theme, ThemeMode::Dark);
        assert_eq!(applied.max_concurrent_downloads, 10);
        assert!(bridge.resolved_ytdlp().is_none());

        let rx = bridge.discover("https://example.com/watch?v=1".to_string(), None);
        let discovery_res = rx.recv_blocking().unwrap();
        assert!(discovery_res.is_err());

        let mut with_stub = bridge.settings();
        with_stub.ytdlp_path = Some(stub_ytdlp.clone());
        bridge.apply_settings(with_stub).unwrap();
        assert_eq!(bridge.resolved_ytdlp(), Some(stub_ytdlp));
        assert_eq!(bridge.resolved_tools().ytdlp.is_some(), true);

        // Keyring operations
        let saved_cred = bridge
            .keyring_upsert(CredentialEntry {
                id: String::new(),
                name: "Test".into(),
                url: "https://example.com".into(),
                username: "u".into(),
                password: "p".into(),
            })
            .unwrap();
        assert_eq!(bridge.keyring_list().len(), 1);
        assert_eq!(
            bridge
                .keyring_find_for_url("https://example.com/watch?v=42")
                .map(|c| c.id),
            Some(saved_cred.id.clone())
        );
        assert!(bridge.keyring_remove(&saved_cred.id).unwrap());
        assert!(bridge.keyring_list().is_empty());

        // History + Duplicate check
        let saved_file = base.join("video.mp4");
        std::fs::write(&saved_file, b"video").unwrap();
        bridge
            .history
            .as_ref()
            .unwrap()
            .upsert(&HistoricDownload {
                url: "https://example.com/done".into(),
                title: "Done".into(),
                path: saved_file.clone(),
                downloaded_on: std::time::SystemTime::now().into(),
            })
            .unwrap();
        assert_eq!(bridge.history_list("", HistorySort::Newest).unwrap().len(), 1);

        let dupes = bridge.check_duplicates(&[DownloadRequest::basic(
            "https://example.com/done",
            "Done",
            &base,
            QualityPreset::BestVideo,
        )]);
        assert_eq!(dupes.len(), 1);

        bridge.history_remove("https://example.com/done").unwrap();
        assert!(bridge.history_list("", HistorySort::Newest).unwrap().is_empty());

        // History prune & clear
        bridge
            .history
            .as_ref()
            .unwrap()
            .upsert(&HistoricDownload {
                url: "https://example.com/old".into(),
                title: "Old".into(),
                path: saved_file,
                downloaded_on: std::time::SystemTime::now().into(),
            })
            .unwrap();
        assert_eq!(bridge.history_prune(HistoryLength::Forever).unwrap(), 0);
        bridge.history_clear().unwrap();
        assert!(bridge.history_list("", HistorySort::Newest).unwrap().is_empty());

        // Thumbnail cache rejects non-http URLs cleanly
        let thumb_rx = bridge.fetch_thumbnail("not-a-url".to_string());
        assert!(thumb_rx.recv_blocking().unwrap().is_none());

        // Batch discovery rejects empty batch file cleanly
        let empty_batch = base.join("empty.txt");
        std::fs::write(&empty_batch, "# comment only\n").unwrap();
        let batch_rx = bridge.discover_batch(empty_batch, None);
        assert!(batch_rx.recv_blocking().unwrap().is_err());

        // Recovery operations
        assert_eq!(bridge.pending_recovery_count(), 0);
        bridge.discard_recovery();
        assert_eq!(bridge.recover_all(), 0);

        bridge.shutdown();
        let _ = std::fs::remove_dir_all(&base);
    }
}
