use crate::i18n::{Strings, localize_core_error};
use crate::runtime::{CoreBridge, build_fast_download_requests};
use crate::views::about::AboutViewState;
use crate::views::add_download::{
    AddDownloadState, AddInputField, AddStage, build_audio_choices, build_quality_choices,
    build_video_choices,
};
use crate::views::history::HistoryViewState;
use crate::views::keyring::{KeyringField, KeyringViewState};
use crate::views::queue_list::{
    QueueFilter, UiDownloadItem, apply_download_event, open_item_location,
};
use crate::views::settings::{SettingsViewState, open_download_folder};
use crate::views::shell::{
    AppPage, ClassicMenuOpen, DuplicatePromptState, ToastMessage, extract_clipboard_http_url,
    render_shell,
};
use beardl_core::batch::M3uFile;
use beardl_core::error::CoreError;
use beardl_core::history::HistorySort;
use beardl_core::keyring::{CredentialEntry, find_matching_credential};
use beardl_core::launch_url::LaunchTarget;
use beardl_core::models::{
    AppSettings, CredentialPair, DiscoveryResult, DownloadEvent, DownloadId, DownloadRequest,
    DownloadStatus, Language, MediaInfo, PlaylistInfo, PreviousDownloadOptions, ThemeMode,
};
use beardl_core::url_extract::extract_http_url;
use beardl_core::ytdlp::sanitize_filename;
use gpui::{
    AsyncApp, ClipboardItem, Context, FocusHandle, IntoElement, KeyDownEvent, Render, Subscription,
    WeakEntity, Window,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

pub const APP_VERSION: &str = match option_env!("BEARDL_VERSION") {
    Some(v) if !v.is_empty() => v,
    _ => "2026.5.0",
};
const MAX_UI_THUMBNAILS: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsFileTarget {
    Cookies,
    Ytdlp,
    Ffmpeg,
    Deno,
    Aria2c,
}

pub struct BearDlApp {
    pub(crate) bridge: Arc<CoreBridge>,
    pub(crate) settings: AppSettings,
    pub(crate) active_page: AppPage,
    pub(crate) classic_menu: ClassicMenuOpen,
    pub(crate) quick_url: String,
    pub(crate) quick_url_focus: FocusHandle,
    pub(crate) clipboard_suggestion: Option<String>,
    pub(crate) dismissed_clipboard_url: Option<String>,
    pub(crate) pending_recovery_count: usize,
    pub(crate) duplicate_prompt: Option<DuplicatePromptState>,
    pub(crate) toast: Option<ToastMessage>,
    next_toast_id: u64,
    discovery_seq: u64,
    pub(crate) add_download: AddDownloadState,
    pub(crate) settings_view: SettingsViewState,
    pub(crate) history_view: HistoryViewState,
    pub(crate) keyring_view: KeyringViewState,
    pub(crate) about_view: AboutViewState,
    pub(crate) downloads: Vec<UiDownloadItem>,
    pub(crate) queue_filter: QueueFilter,
    pub(crate) expanded_logs: HashMap<DownloadId, String>,
    pub(crate) thumbnail_cache_ui: HashMap<String, Arc<gpui::Image>>,
    thumbnail_order_ui: VecDeque<String>,
    thumbnail_in_flight: HashSet<String>,
    window_activation_sub: Option<Subscription>,
    pub(crate) root_focus: FocusHandle,
    pub(crate) open_dropdown: Option<&'static str>,
    pub(crate) settings_exp_fast_download: bool,
    pub(crate) settings_exp_aria: bool,
    pub(crate) settings_exp_metadata: bool,
    pub(crate) settings_exp_thumbnails: bool,
    pub(crate) settings_exp_advanced: bool,
    pub(crate) history_open: bool,
    pub(crate) keyring_open: bool,
    pub(crate) about_open: bool,
    pub(crate) show_disclaimer_modal: bool,
    pub(crate) disclaimer_dont_show_again: bool,
    pub(crate) close_confirm_open: bool,
    pub(crate) force_close_confirmed: bool,
    pub(crate) caret_visible: bool,
    caret_blink_active: bool,
    caret_blink_epoch: u64,
    caret_focus_fingerprint: Option<u64>,
}

impl BearDlApp {
    pub fn new(bridge: Arc<CoreBridge>, cx: &mut Context<Self>) -> Self {
        let settings = bridge.settings();
        let pending_recovery_count = bridge.pending_recovery_count();
        let settings_view = SettingsViewState::from_settings(&settings, cx);
        let history_view = HistoryViewState::new(settings.history_sort_newest, cx);
        let mut keyring_view = KeyringViewState::new(cx);
        keyring_view.entries = bridge.keyring_list();

        let clipboard_suggestion = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .and_then(|t| extract_clipboard_http_url(Some(&t)));

        let rx = bridge.event_receiver();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            while let Ok(ev) = rx.recv().await {
                let is_completed = matches!(
                    ev,
                    DownloadEvent::StatusChanged {
                        status: DownloadStatus::Completed { .. },
                        ..
                    }
                );
                let ok = this
                    .update(cx, |app, cx| {
                        let log_updated_id = match &ev {
                            DownloadEvent::LogUpdated { id } => Some(*id),
                            _ => None,
                        };
                        let added_thumb_url = match &ev {
                            DownloadEvent::Added { request, .. } => request.thumbnail_url.clone(),
                            _ => None,
                        };
                        let changed = apply_download_event(&mut app.downloads, ev);
                        if let Some(thumb_url) = added_thumb_url {
                            app.request_thumbnail(thumb_url, cx);
                        }
                        if is_completed {
                            app.refresh_history_data();
                        }
                        if let Some(id) = log_updated_id
                            && app.expanded_logs.contains_key(&id)
                        {
                            app.refresh_expanded_log(id, cx);
                        }
                        if changed {
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !ok {
                    break;
                }
            }
        })
        .detach();

        let show_disclaimer_modal = settings.show_disclaimer_on_startup;
        Self {
            bridge,
            settings,
            active_page: AppPage::Downloads,
            classic_menu: ClassicMenuOpen::None,
            quick_url: String::new(),
            quick_url_focus: cx.focus_handle(),
            clipboard_suggestion,
            dismissed_clipboard_url: None,
            pending_recovery_count,
            duplicate_prompt: None,
            toast: None,
            next_toast_id: 1,
            discovery_seq: 0,
            add_download: AddDownloadState::new(cx),
            settings_view,
            history_view,
            keyring_view,
            about_view: AboutViewState::new(),
            downloads: Vec::new(),
            queue_filter: QueueFilter::All,
            expanded_logs: HashMap::new(),
            thumbnail_cache_ui: HashMap::new(),
            thumbnail_order_ui: VecDeque::new(),
            thumbnail_in_flight: HashSet::new(),
            window_activation_sub: None,
            root_focus: cx.focus_handle(),
            open_dropdown: None,
            settings_exp_fast_download: false,
            settings_exp_aria: false,
            settings_exp_metadata: false,
            settings_exp_thumbnails: false,
            settings_exp_advanced: false,
            history_open: false,
            keyring_open: false,
            about_open: false,
            show_disclaimer_modal,
            disclaimer_dont_show_again: false,
            close_confirm_open: false,
            force_close_confirmed: false,
            caret_visible: true,
            caret_blink_active: false,
            caret_blink_epoch: 0,
            caret_focus_fingerprint: None,
        }
    }

    pub(crate) fn toggle_dropdown(&mut self, id: &'static str, cx: &mut Context<Self>) {
        if self.open_dropdown == Some(id) {
            self.open_dropdown = None;
        } else {
            self.open_dropdown = Some(id);
        }
        cx.notify();
    }

    pub(crate) fn close_dropdown(&mut self, cx: &mut Context<Self>) {
        if self.open_dropdown.is_some() {
            self.open_dropdown = None;
            cx.notify();
        }
    }

    pub(crate) fn observe_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.window_activation_sub = Some(cx.observe_window_activation(
            window,
            |app, window, cx| {
                if window.is_window_active() {
                    app.refresh_clipboard_suggestion(cx);
                }
            },
        ));
    }

    pub(crate) fn set_page(&mut self, page: AppPage, cx: &mut Context<Self>) {
        self.classic_menu = ClassicMenuOpen::None;
        self.open_dropdown = None;
        if self.active_page != page {
            self.active_page = page;
        }
        if page == AppPage::Downloads {
            self.check_clipboard_suggestion_inner(cx);
        } else if page == AppPage::Settings {
            self.settings_view.recheck_tools();
        }
        cx.notify();
    }

    pub(crate) fn open_history_modal(&mut self, cx: &mut Context<Self>) {
        self.classic_menu = ClassicMenuOpen::None;
        self.open_dropdown = None;
        self.keyring_open = false;
        self.about_open = false;
        self.refresh_history_data();
        self.history_open = true;
        cx.notify();
    }

    pub(crate) fn open_keyring_modal(&mut self, cx: &mut Context<Self>) {
        self.classic_menu = ClassicMenuOpen::None;
        self.open_dropdown = None;
        self.history_open = false;
        self.about_open = false;
        self.refresh_keyring_data();
        self.keyring_open = true;
        cx.notify();
    }

    pub(crate) fn open_about_modal(&mut self, cx: &mut Context<Self>) {
        self.classic_menu = ClassicMenuOpen::None;
        self.open_dropdown = None;
        self.history_open = false;
        self.keyring_open = false;
        self.settings_view.recheck_tools();
        self.about_open = true;
        cx.notify();
    }

    pub(crate) fn close_info_modals(&mut self, cx: &mut Context<Self>) {
        if self.history_open || self.keyring_open || self.about_open {
            self.history_open = false;
            self.keyring_open = false;
            self.about_open = false;
            cx.notify();
        }
    }

    pub(crate) fn copy_debug_info(&mut self, cx: &mut Context<Self>) {
        let text = crate::views::about::build_debug_info_text(self);
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        let msg = if self.settings.language == Language::Arabic {
            "تم نسخ معلومات التشخيص"
        } else {
            "Debug info copied"
        };
        self.show_toast(true, msg, cx);
    }

    pub(crate) fn set_classic_menu(&mut self, menu: ClassicMenuOpen, cx: &mut Context<Self>) {
        if self.classic_menu != menu {
            self.classic_menu = menu;
            cx.notify();
        }
    }

    pub(crate) fn set_queue_filter(&mut self, filter: QueueFilter, cx: &mut Context<Self>) {
        if self.queue_filter != filter {
            self.queue_filter = filter;
            cx.notify();
        }
    }

    pub(crate) fn set_language(&mut self, language: Language, cx: &mut Context<Self>) {
        if self.settings.language == language && self.settings_view.language == language {
            return;
        }
        let old = self.settings.clone();
        let mut next = old.clone();
        next.language = language;
        match self.bridge.apply_settings(next) {
            Ok(saved) => {
                self.settings = saved.clone();
                self.sync_settings_view_preserving_dirty(&old, &saved);
                self.settings_view.status_message = None;
                self.refresh_discovered_choices();
            }
            Err(err) => {
                let localized = localize_core_error(&err, self.settings.language);
                self.settings_view.status_message = Some((false, localized.clone()));
                self.show_toast(false, localized, cx);
                return;
            }
        }
        cx.notify();
    }

    pub(crate) fn set_theme(&mut self, theme: ThemeMode, cx: &mut Context<Self>) {
        if self.settings.theme == theme && self.settings_view.theme == theme {
            return;
        }
        let old = self.settings.clone();
        let mut next = old.clone();
        next.theme = theme;
        match self.bridge.apply_settings(next) {
            Ok(saved) => {
                self.settings = saved.clone();
                self.sync_settings_view_preserving_dirty(&old, &saved);
            }
            Err(err) => {
                let localized = localize_core_error(&err, self.settings.language);
                self.settings_view.status_message = Some((false, localized.clone()));
                self.show_toast(false, localized, cx);
                return;
            }
        }
        cx.notify();
    }

    pub(crate) fn update_app_settings(
        &mut self,
        next: AppSettings,
        cx: &mut Context<Self>,
    ) -> bool {
        match self.bridge.apply_settings(next) {
            Ok(saved) => {
                self.settings = saved.clone();
                self.settings_view.sync_from_settings(&saved);
                self.settings_view.recheck_tools();
                self.history_view.sort = if saved.history_sort_newest {
                    HistorySort::Newest
                } else {
                    HistorySort::Oldest
                };
                self.refresh_discovered_choices();
                cx.notify();
                true
            }
            Err(err) => {
                let msg = localize_core_error(&err, self.settings.language);
                self.show_toast(false, msg, cx);
                false
            }
        }
    }

    fn sync_settings_view_preserving_dirty(&mut self, old: &AppSettings, saved: &AppSettings) {
        let opt_path = |p: &Option<PathBuf>| {
            p.as_ref()
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_default()
        };

        let old_download_dir = old.download_dir.to_string_lossy().into_owned();
        let dirty_download_dir = (self.settings_view.download_dir_input != old_download_dir
            && saved.download_dir == old.download_dir)
            .then(|| self.settings_view.download_dir_input.clone());

        let old_ytdlp = opt_path(&old.ytdlp_path);
        let dirty_ytdlp = (self.settings_view.ytdlp_path_input != old_ytdlp
            && saved.ytdlp_path == old.ytdlp_path)
            .then(|| self.settings_view.ytdlp_path_input.clone());

        let old_ffmpeg = opt_path(&old.ffmpeg_path);
        let dirty_ffmpeg = (self.settings_view.ffmpeg_path_input != old_ffmpeg
            && saved.ffmpeg_path == old.ffmpeg_path)
            .then(|| self.settings_view.ffmpeg_path_input.clone());

        let old_deno = opt_path(&old.deno_path);
        let dirty_deno = (self.settings_view.deno_path_input != old_deno
            && saved.deno_path == old.deno_path)
            .then(|| self.settings_view.deno_path_input.clone());

        let old_aria2c = opt_path(&old.aria2c_path);
        let dirty_aria2c = (self.settings_view.aria2c_path_input != old_aria2c
            && saved.aria2c_path == old.aria2c_path)
            .then(|| self.settings_view.aria2c_path_input.clone());

        let dirty_proxy = (self.settings_view.proxy_url_input != old.proxy_url
            && saved.proxy_url == old.proxy_url)
            .then(|| self.settings_view.proxy_url_input.clone());

        let old_speed = old.speed_limit_kib.to_string();
        let dirty_speed = (self.settings_view.speed_limit_input != old_speed
            && saved.speed_limit_kib == old.speed_limit_kib)
            .then(|| self.settings_view.speed_limit_input.clone());

        let dirty_disc_args = (self.settings_view.ytdlp_discovery_args_input
            != old.ytdlp_discovery_args
            && saved.ytdlp_discovery_args == old.ytdlp_discovery_args)
            .then(|| self.settings_view.ytdlp_discovery_args_input.clone());

        let dirty_dl_args = (self.settings_view.ytdlp_download_args_input
            != old.ytdlp_download_args
            && saved.ytdlp_download_args == old.ytdlp_download_args)
            .then(|| self.settings_view.ytdlp_download_args_input.clone());

        self.settings_view.sync_from_settings(saved);

        if let Some(v) = dirty_download_dir {
            self.settings_view.download_dir_input = v;
        }
        if let Some(v) = dirty_ytdlp {
            self.settings_view.ytdlp_path_input = v;
        }
        if let Some(v) = dirty_ffmpeg {
            self.settings_view.ffmpeg_path_input = v;
        }
        if let Some(v) = dirty_deno {
            self.settings_view.deno_path_input = v;
        }
        if let Some(v) = dirty_aria2c {
            self.settings_view.aria2c_path_input = v;
        }
        if let Some(v) = dirty_proxy {
            self.settings_view.proxy_url_input = v;
        }
        if let Some(v) = dirty_speed {
            self.settings_view.speed_limit_input = v;
        }
        if let Some(v) = dirty_disc_args {
            self.settings_view.ytdlp_discovery_args_input = v;
        }
        if let Some(v) = dirty_dl_args {
            self.settings_view.ytdlp_download_args_input = v;
        }
    }

    fn sync_add_download_thumbnail(&mut self, key: &str, image: &Arc<gpui::Image>) -> bool {
        let single_matches = self
            .add_download
            .discovered
            .as_ref()
            .and_then(|m| m.thumbnail_url.as_deref())
            .map(str::trim)
            == Some(key);
        let playlist_matches = self
            .add_download
            .playlist
            .as_ref()
            .and_then(|p| p.thumbnail_url.as_deref())
            .map(str::trim)
            == Some(key);
        if single_matches || playlist_matches {
            self.add_download.thumbnail_image = Some(Arc::clone(image));
            true
        } else {
            false
        }
    }

    fn request_add_download_thumbnail(&mut self, cx: &mut Context<Self>) {
        let thumb_url = self
            .add_download
            .discovered
            .as_ref()
            .and_then(|m| m.thumbnail_url.as_deref())
            .or_else(|| {
                self.add_download
                    .playlist
                    .as_ref()
                    .and_then(|p| p.thumbnail_url.as_deref())
            })
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        if let Some(url) = thumb_url {
            self.request_thumbnail(url, cx);
        }
    }

    pub(crate) fn cache_thumbnail_ui(&mut self, key: String, image: Arc<gpui::Image>) {
        cache_thumbnail_bounded(
            &mut self.thumbnail_cache_ui,
            &mut self.thumbnail_order_ui,
            key,
            image,
            MAX_UI_THUMBNAILS,
        );
    }

    pub(crate) fn request_thumbnail(&mut self, url: String, cx: &mut Context<Self>) {
        let key = url.trim().to_string();
        if key.is_empty() {
            return;
        }
        if let Some(existing) = self.thumbnail_cache_ui.get(&key).cloned() {
            if self.sync_add_download_thumbnail(&key, &existing) {
                cx.notify();
            }
            return;
        }
        if self.thumbnail_in_flight.contains(&key) {
            return;
        }
        self.thumbnail_in_flight.insert(key.clone());
        let rx = self.bridge.fetch_thumbnail(key.clone());
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let fetched = rx.recv().await.ok().flatten();
            let _ = this.update(cx, |app, cx| {
                app.thumbnail_in_flight.remove(&key);
                if let Some(image) = fetched {
                    app.sync_add_download_thumbnail(&key, &image);
                    app.cache_thumbnail_ui(key, image);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn set_max_concurrent(&mut self, max_concurrent: usize, cx: &mut Context<Self>) {
        let clamped = max_concurrent.clamp(1, 10);
        if self.settings.max_concurrent_downloads == clamped
            && self.settings_view.max_concurrent == clamped
        {
            return;
        }
        let old = self.settings.clone();
        let mut next = old.clone();
        next.max_concurrent_downloads = clamped;
        match self.bridge.apply_settings(next) {
            Ok(saved) => {
                self.settings = saved.clone();
                self.sync_settings_view_preserving_dirty(&old, &saved);
            }
            Err(err) => {
                let localized = localize_core_error(&err, self.settings.language);
                self.settings_view.status_message = Some((false, localized));
            }
        }
        cx.notify();
    }

    // --- Quick URL & Clipboard ---

    pub(crate) fn quick_paste(&mut self, cx: &mut Context<Self>) {
        let Some(raw) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        let cleaned = extract_http_url(&raw).unwrap_or_else(|| raw.trim().replace(['\r', '\n'], ""));
        if !cleaned.is_empty() {
            self.quick_url = cleaned;
            cx.notify();
        }
    }

    pub(crate) fn quick_clear(&mut self, cx: &mut Context<Self>) {
        if !self.quick_url.is_empty() {
            self.quick_url.clear();
            cx.notify();
        }
    }

    pub(crate) fn quick_download(&mut self, cx: &mut Context<Self>) {
        let raw = self.quick_url.trim().to_string();
        if raw.is_empty() {
            return;
        }
        let url = extract_http_url(&raw).unwrap_or(raw);
        let save_dir = if self.settings.simplified_mode {
            self.settings.download_dir.clone()
        } else {
            self.settings
                .previous_download
                .save_folder
                .clone()
                .unwrap_or_else(|| self.settings.download_dir.clone())
        };
        let cred = if self.settings.auto_use_keyring_credentials {
            find_matching_credential(&self.keyring_view.entries, &url)
                .map(CredentialEntry::to_pair)
        } else {
            None
        };
        let rx = self.bridge.fast_download(url, None, save_dir, cred);
        self.quick_url.clear();
        cx.notify();

        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            if let Ok(Err(err)) = rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    let msg = localize_core_error(&err, app.settings.language);
                    app.show_toast(false, msg, cx);
                });
            }
        })
        .detach();
    }

    pub(crate) fn quick_customize(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.quick_url.trim().to_string();
        if raw.is_empty() {
            return;
        }
        let url = extract_http_url(&raw).unwrap_or(raw);
        self.quick_url.clear();
        self.open_add_download_modal(Some(url), window, cx);
    }

    pub(crate) fn quick_download_or_customize(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.quick_url.trim().is_empty() {
            return;
        }
        if self.settings.fast_download {
            self.quick_download(cx);
        } else {
            self.quick_customize(window, cx);
        }
    }

    fn check_clipboard_suggestion_inner(&mut self, cx: &Context<Self>) {
        let candidate = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .and_then(|t| extract_clipboard_http_url(Some(&t)));
        self.clipboard_suggestion = candidate;
    }

    pub(crate) fn refresh_clipboard_suggestion(&mut self, cx: &mut Context<Self>) {
        let prev = self.clipboard_suggestion.clone();
        self.check_clipboard_suggestion_inner(cx);
        if self.clipboard_suggestion != prev {
            cx.notify();
        }
    }

    pub(crate) fn use_clipboard_suggestion(&mut self, cx: &mut Context<Self>) {
        if let Some(url) = self.clipboard_suggestion.take() {
            self.quick_url = url;
            cx.notify();
        }
    }

    pub(crate) fn dismiss_clipboard_suggestion(&mut self, cx: &mut Context<Self>) {
        if let Some(url) = self.clipboard_suggestion.take() {
            self.dismissed_clipboard_url = Some(url);
            cx.notify();
        }
    }

    // --- Add Download & Batch ---

    pub(crate) fn open_add_download_modal(
        &mut self,
        initial_url: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.classic_menu = ClassicMenuOpen::None;
        self.open_dropdown = None;
        self.refresh_keyring_data();
        self.discovery_seq = self.discovery_seq.wrapping_add(1);
        let trimmed_initial = initial_url
            .map(|u| u.trim().to_string())
            .filter(|u| !u.is_empty());

        self.add_download
            .reset_for_open(&self.settings, trimmed_initial.clone());
        self.add_download.available_credentials = self.keyring_view.entries.clone();
        self.add_download
            .sync_auto_credential(self.settings.auto_use_keyring_credentials);
        self.add_download.export_description = false;
        self.add_download.is_open = true;

        window.focus(&self.add_download.url_focus);
        if trimmed_initial.is_some() {
            self.add_download.stage = AddStage::Discovering;
            self.start_discovery(cx);
            return;
        }
        cx.notify();
    }

    pub(crate) fn close_add_download_modal(&mut self, cx: &mut Context<Self>) {
        self.open_dropdown = None;
        if self.add_download.is_open {
            self.discovery_seq = self.discovery_seq.wrapping_add(1);
            self.add_download.is_discovering = false;
            self.add_download.is_open = false;
            self.add_download.export_description = false;
            cx.notify();
        }
    }

    fn handle_discovery_success(
        &mut self,
        result: DiscoveryResult,
        cred: Option<CredentialPair>,
        cx: &mut Context<Self>,
    ) {
        if self.add_download.download_immediately_video
            || self.add_download.download_immediately_audio
        {
            let as_audio = Some(self.add_download.download_immediately_audio);
            let save_dir = if !self.add_download.save_folder.as_os_str().is_empty() {
                self.add_download.save_folder.clone()
            } else {
                self.settings
                    .previous_download
                    .save_folder
                    .clone()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or_else(|| self.settings.download_dir.clone())
            };
            match build_fast_download_requests(&result, as_audio, &save_dir, &self.settings, cred.clone()) {
                Ok(mut requests) => {
                    if cred.is_none()
                        && self.settings.auto_use_keyring_credentials
                        && !self.add_download.auth_user_override
                    {
                        for req in &mut requests {
                            if req.credential.is_none() {
                                req.credential =
                                    find_matching_credential(&self.keyring_view.entries, &req.url)
                                        .map(CredentialEntry::to_pair);
                            }
                        }
                    }
                    let m3u_export = match &result {
                        DiscoveryResult::Playlist(pl) if self.add_download.playlist_export_m3u => {
                            Some((save_dir, pl.title.clone(), requests.clone()))
                        }
                        _ => None,
                    };
                    self.submit_download_requests(requests, m3u_export, cx);
                    self.close_add_download_modal(cx);
                }
                Err(err) => {
                    self.add_download.stage = AddStage::UrlInput;
                    self.add_download.discovery_error = Some(err);
                }
            }
            return;
        }

        let strings = Strings::for_lang(self.settings.language);
        self.add_download
            .apply_discovery_result(result, &self.settings, strings);
        self.request_add_download_thumbnail(cx);
    }

    pub(crate) fn start_discovery(&mut self, cx: &mut Context<Self>) {
        if self.add_download.is_discovering {
            return;
        }
        let input = self.add_download.url_input.trim().to_string();
        if input.is_empty() {
            return;
        }

        self.discovery_seq = self.discovery_seq.wrapping_add(1);
        let seq = self.discovery_seq;
        self.add_download.stage = AddStage::Discovering;
        self.add_download.is_discovering = true;
        self.add_download.discovery_error = None;
        self.add_download.discovered = None;
        self.add_download.playlist = None;
        self.add_download.thumbnail_image = None;
        self.add_download.quality_choices.clear();
        self.add_download.selected_quality_ix = 0;
        cx.notify();

        let cred = if self.add_download.use_authentication {
            self.add_download
                .resolve_credential(&self.keyring_view.entries)
        } else if self.settings.auto_use_keyring_credentials && !self.add_download.auth_user_override
        {
            find_matching_credential(&self.keyring_view.entries, &input)
                .map(CredentialEntry::to_pair)
        } else {
            None
        };
        let rx = self.bridge.discover(input, cred.clone());
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let received = rx.recv().await;
            let _ = this.update(cx, |app, cx| {
                if app.discovery_seq != seq || !app.add_download.is_open {
                    return;
                }
                app.add_download.is_discovering = false;
                match received {
                    Ok(Ok(result)) => {
                        if let DiscoveryResult::Playlist(ref pl) = result
                            && pl.items.is_empty()
                        {
                            app.add_download.stage = AddStage::UrlInput;
                            app.add_download.discovery_error = Some(CoreError::ParseError(
                                "Playlist returned no downloadable media items".to_string(),
                            ));
                            cx.notify();
                            return;
                        }
                        app.handle_discovery_success(result, cred, cx);
                    }
                    Ok(Err(err)) => {
                        app.add_download.stage = AddStage::UrlInput;
                        app.add_download.discovery_error = Some(err);
                    }
                    Err(_) => {
                        app.add_download.stage = AddStage::UrlInput;
                        app.add_download.discovery_error = Some(CoreError::DiscoveryFailed {
                            exit_code: None,
                            stderr: String::new(),
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn pick_batch_file(&mut self, cx: &mut Context<Self>) {
        let strings = Strings::for_lang(self.settings.language);
        let rx = self
            .bridge
            .pick_file(strings.select_batch_file, &[("Text files", &["txt"])]);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let Ok(Some(path)) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                app.discover_batch_path(path, cx);
            });
        })
        .detach();
    }

    fn discover_batch_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.add_download.is_discovering {
            return;
        }
        self.refresh_keyring_data();
        if !self.add_download.is_open {
            self.add_download.reset_for_open(&self.settings, None);
            self.add_download.available_credentials = self.keyring_view.entries.clone();
        }
        self.discovery_seq = self.discovery_seq.wrapping_add(1);
        let seq = self.discovery_seq;
        self.add_download.is_open = true;
        self.add_download.stage = AddStage::Discovering;
        self.add_download.is_discovering = true;
        self.add_download.discovery_error = None;
        self.add_download.discovered = None;
        self.add_download.playlist = None;
        self.add_download.batch_items.clear();
        self.add_download.thumbnail_image = None;
        cx.notify();

        let batch_title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("Batch")
            .to_string();
        let batch_url = path.to_string_lossy().into_owned();
        let cred = if self.add_download.use_authentication {
            self.add_download
                .resolve_credential(&self.keyring_view.entries)
        } else {
            None
        };

        let allow_auto_keyring =
            self.settings.auto_use_keyring_credentials && !self.add_download.auth_user_override;
        let rx = self
            .bridge
            .discover_batch_with_auto_keyring(path, cred.clone(), allow_auto_keyring);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let received = rx.recv().await;
            let _ = this.update(cx, |app, cx| {
                if app.discovery_seq != seq || !app.add_download.is_open {
                    return;
                }
                app.add_download.is_discovering = false;
                match received {
                    Ok(Ok(results)) => {
                        app.add_download.batch_items = results.clone();
                        if let Some(combined) =
                            combine_batch_results(results, &batch_title, &batch_url)
                        {
                            app.handle_discovery_success(combined, cred, cx);
                        } else {
                            app.add_download.stage = AddStage::UrlInput;
                            app.add_download.discovery_error = Some(CoreError::ParseError(
                                "Batch file contains no valid URLs".to_string(),
                            ));
                        }
                    }
                    Ok(Err(err)) => {
                        let msg = localize_core_error(&err, app.settings.language);
                        app.add_download.stage = AddStage::UrlInput;
                        app.add_download.discovery_error = Some(err);
                        app.show_toast(false, msg, cx);
                    }
                    Err(_) => {
                        app.add_download.stage = AddStage::UrlInput;
                        app.add_download.discovery_error = Some(CoreError::DiscoveryFailed {
                            exit_code: None,
                            stderr: String::new(),
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn pick_save_folder_for_add(&mut self, cx: &mut Context<Self>) {
        let initial = if !self.add_download.save_folder.as_os_str().is_empty() {
            self.add_download.save_folder.clone()
        } else {
            self.settings
                .previous_download
                .save_folder
                .clone()
                .unwrap_or_else(|| self.settings.download_dir.clone())
        };
        let rx = self.bridge.pick_folder(Some(initial));
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let Ok(Some(folder)) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                app.add_download.save_folder = folder.clone();
                let old = app.settings.clone();
                let mut next = old.clone();
                next.previous_download.save_folder = Some(folder);
                if let Ok(saved) = app.bridge.apply_settings(next) {
                    app.settings = saved.clone();
                    app.sync_settings_view_preserving_dirty(&old, &saved);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn submit_download_requests(
        &mut self,
        requests: Vec<DownloadRequest>,
        m3u_export: Option<(PathBuf, String, Vec<DownloadRequest>)>,
        cx: &mut Context<Self>,
    ) {
        if requests.is_empty() {
            return;
        }
        if self.settings.warn_before_duplicate_download {
            let duplicates = self.bridge.check_duplicates(&requests);
            if !duplicates.is_empty() {
                self.duplicate_prompt = Some(DuplicatePromptState {
                    requests,
                    m3u_export,
                    duplicates,
                });
                cx.notify();
                return;
            }
        }
        self.finalize_enqueue_requests(requests, m3u_export, cx);
    }

    fn finalize_enqueue_requests(
        &mut self,
        requests: Vec<DownloadRequest>,
        m3u_export: Option<(PathBuf, String, Vec<DownloadRequest>)>,
        cx: &mut Context<Self>,
    ) {
        if let Some((base_dir, title, m3u_reqs)) = m3u_export {
            let safe_title = sanitize_filename(&title, self.settings.limit_characters);
            let file_stem = if safe_title.trim().is_empty() {
                "playlist".to_string()
            } else {
                safe_title
            };
            let mut m3u = M3uFile::new(&title);
            for req in &m3u_reqs {
                let name = req
                    .custom_filename
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(&req.title);
                let safe_item = sanitize_filename(name, self.settings.limit_characters);
                let ext = req.file_type.dot_extension();
                let filename = if ext.is_empty() {
                    format!("{safe_item}.mp4")
                } else {
                    format!("{safe_item}{ext}")
                };
                let folder = req
                    .suggested_save_folder
                    .as_deref()
                    .unwrap_or(&req.save_dir);
                m3u.add_path(Some(&base_dir), &folder.join(filename));
            }
            if let Err(err) = m3u.write_to_path(&base_dir.join(file_stem)) {
                let msg = localize_core_error(&err, self.settings.language);
                self.show_toast(false, msg, cx);
            }
        }

        if self.add_download.discovered.is_some()
            || self.add_download.playlist.is_some()
            || self.add_download.is_open
        {
            let save_folder = if !self.add_download.save_folder.as_os_str().is_empty() {
                Some(self.add_download.save_folder.clone())
            } else {
                requests
                    .first()
                    .map(|r| r.save_dir.clone())
                    .filter(|p| !p.as_os_str().is_empty())
            };
            let updated_prev = PreviousDownloadOptions {
                save_folder,
                file_type: self.add_download.file_type,
                split_chapters: self.add_download.split_chapters,
                exclude_from_history: self.add_download.exclude_from_history,
                number_titles: self.add_download.playlist_number_titles,
                reverse_download_order: self.add_download.playlist_reverse_order,
                export_m3u: self.add_download.playlist_export_m3u,
                download_immediately_as_video: self.add_download.download_immediately_video,
                download_immediately_as_audio: self.add_download.download_immediately_audio
                    && !self.add_download.download_immediately_video,
            };
            if updated_prev != self.settings.previous_download {
                let old = self.settings.clone();
                let mut next = old.clone();
                next.previous_download = updated_prev;
                if let Ok(saved) = self.bridge.apply_settings(next) {
                    self.settings = saved.clone();
                    self.sync_settings_view_preserving_dirty(&old, &saved);
                }
            }
        }

        if requests.len() == 1 {
            self.bridge.enqueue(requests.into_iter().next().unwrap());
        } else {
            self.bridge.enqueue_batch(requests);
        }
        self.add_download.export_description = false;
        self.add_download.is_open = false;
        cx.notify();
    }

    // --- Queue Row Actions ---

    pub(crate) fn pause_download(&mut self, id: DownloadId, _cx: &mut Context<Self>) {
        self.bridge.pause(id);
    }

    pub(crate) fn resume_download(&mut self, id: DownloadId, _cx: &mut Context<Self>) {
        self.bridge.resume(id);
    }

    pub(crate) fn cancel_download(&mut self, id: DownloadId, _cx: &mut Context<Self>) {
        self.bridge.cancel(id);
    }

    pub(crate) fn retry_download(&mut self, id: DownloadId, _cx: &mut Context<Self>) {
        self.bridge.retry(id);
    }

    pub(crate) fn remove_download(&mut self, id: DownloadId, cx: &mut Context<Self>) {
        let before = self.downloads.len();
        self.downloads.retain(|item| item.id != id);
        self.expanded_logs.remove(&id);
        if self.downloads.len() != before {
            cx.notify();
        }
    }

    pub(crate) fn stop_all_downloads(&mut self, _cx: &mut Context<Self>) {
        self.bridge.stop_all();
    }

    pub(crate) fn retry_all_failed(&mut self, _cx: &mut Context<Self>) {
        self.bridge.retry_all_failed();
    }

    pub(crate) fn clear_queued_downloads(&mut self, _cx: &mut Context<Self>) {
        self.bridge.clear_queued();
    }

    pub(crate) fn clear_completed_downloads(&mut self, _cx: &mut Context<Self>) {
        self.bridge.clear_completed();
    }

    pub(crate) fn open_download_file(&self, path: &Path) {
        if !path.exists() {
            return;
        }
        open_path_with_system(path);
    }

    pub(crate) fn open_download_folder(&self, item: &UiDownloadItem) {
        open_item_location(item);
    }

    pub(crate) fn copy_download_file(&mut self, path: &Path, cx: &mut Context<Self>) {
        let strings = Strings::for_lang(self.settings.language);
        match crate::file_clipboard::copy_file_to_clipboard(path) {
            Ok(()) => {
                self.show_toast(true, strings.file_copied, cx);
            }
            Err(_) => {
                self.copy_download_path(path, cx);
            }
        }
    }

    pub(crate) fn toggle_disclaimer_dont_show(&mut self, cx: &mut Context<Self>) {
        self.disclaimer_dont_show_again = !self.disclaimer_dont_show_again;
        cx.notify();
    }

    pub(crate) fn accept_disclaimer(&mut self, cx: &mut Context<Self>) {
        self.show_disclaimer_modal = false;
        if self.disclaimer_dont_show_again && self.settings.show_disclaimer_on_startup {
            let mut next = self.settings.clone();
            next.show_disclaimer_on_startup = false;
            self.update_app_settings(next, cx);
        } else {
            cx.notify();
        }
    }

    pub(crate) fn has_active_downloads(&self) -> bool {
        self.downloads.iter().any(|item| {
            matches!(
                item.status,
                DownloadStatus::Queued
                    | DownloadStatus::Running
                    | DownloadStatus::Paused
                    | DownloadStatus::PostProcessing
            )
        })
    }

    pub(crate) fn persist_window_geometry(&mut self, window: &Window) {
        let maximized = window.is_maximized();
        let mut next = self.settings.clone();
        next.window_maximized = maximized;
        if !maximized {
            let vp = window.viewport_size();
            let w: f32 = vp.width.into();
            let h: f32 = vp.height.into();
            if w.is_finite() && h.is_finite() && w >= 800.0 && h >= 600.0 {
                next.window_width = Some(w.clamp(800.0, 3840.0).round() as u32);
                next.window_height = Some(h.clamp(600.0, 2160.0).round() as u32);
            }
        }
        self.settings = next.clone();
        let _ = self.bridge.apply_settings(next);
    }

    pub(crate) fn cancel_close_confirm(&mut self, cx: &mut Context<Self>) {
        self.close_confirm_open = false;
        cx.notify();
    }

    pub(crate) fn confirm_close_and_exit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.force_close_confirmed = true;
        self.close_confirm_open = false;
        self.persist_window_geometry(window);
        self.bridge.shutdown();
        cx.notify();
        window.remove_window();
    }

    pub(crate) fn handle_dropped_paths(
        &mut self,
        paths: &[PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for path in paths {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ext == "txt" && path.is_file() {
                self.handle_launch_target(LaunchTarget::BatchFile(path.clone()), window, cx);
                return;
            }
            if ext == "url"
                && path.is_file()
                && let Ok(content) = std::fs::read_to_string(path)
                && let Some(raw_url) = content
                    .lines()
                    .find_map(|line| line.strip_prefix("URL=").or_else(|| line.strip_prefix("url=")))
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            {
                self.handle_launch_target(LaunchTarget::Url(raw_url.to_string()), window, cx);
                return;
            }
        }
    }

    pub(crate) fn copy_download_path(&mut self, path: &Path, cx: &mut Context<Self>) {
        let text = path.to_string_lossy().into_owned();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        let strings = Strings::for_lang(self.settings.language);
        self.show_toast(true, strings.path_copied, cx);
    }

    pub(crate) fn toggle_download_log(&mut self, id: DownloadId, cx: &mut Context<Self>) {
        if self.expanded_logs.remove(&id).is_some() {
            cx.notify();
            return;
        }
        self.expanded_logs.insert(id, String::new());
        cx.notify();
        self.refresh_expanded_log(id, cx);
    }

    fn refresh_expanded_log(&self, id: DownloadId, cx: &mut Context<Self>) {
        let rx = self.bridge.get_log(id);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let Ok(log_text) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                if app.expanded_logs.contains_key(&id) {
                    app.expanded_logs.insert(id, log_text);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn copy_download_log(&mut self, id: DownloadId, cx: &mut Context<Self>) {
        let rx = self.bridge.get_log(id);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let Ok(log_text) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(log_text));
                let strings = Strings::for_lang(app.settings.language);
                app.show_toast(true, strings.log_copied, cx);
            });
        })
        .detach();
    }

    // --- Recovery & Duplicates ---

    pub(crate) fn recover_pending_downloads(&mut self, cx: &mut Context<Self>) {
        let _ = self.bridge.recover_all();
        self.pending_recovery_count = 0;
        cx.notify();
    }

    pub(crate) fn discard_pending_recovery(&mut self, cx: &mut Context<Self>) {
        self.bridge.discard_recovery();
        self.pending_recovery_count = 0;
        cx.notify();
    }

    pub(crate) fn confirm_duplicate_downloads(&mut self, cx: &mut Context<Self>) {
        let Some(prompt) = self.duplicate_prompt.take() else {
            return;
        };
        self.finalize_enqueue_requests(prompt.requests, prompt.m3u_export, cx);
    }

    pub(crate) fn cancel_duplicate_downloads(&mut self, cx: &mut Context<Self>) {
        if self.duplicate_prompt.take().is_some() {
            cx.notify();
        }
    }

    // --- History / Keyring / Settings / About ---

    fn refresh_history_data(&mut self) {
        if let Ok(items) = self
            .bridge
            .history_list(&self.history_view.search, self.history_view.sort)
        {
            self.history_view.items = items;
        }
    }

    pub(crate) fn refresh_history(&mut self, cx: &mut Context<Self>) {
        self.refresh_history_data();
        cx.notify();
    }

    pub(crate) fn set_history_sort(&mut self, sort: HistorySort, cx: &mut Context<Self>) {
        let sort_newest = sort == HistorySort::Newest;
        self.history_view.sort = sort;
        if self.settings.history_sort_newest != sort_newest {
            let mut next = self.settings.clone();
            next.history_sort_newest = sort_newest;
            let _ = self.update_app_settings(next, cx);
        }
        self.refresh_history(cx);
    }

    pub(crate) fn redownload_from_history(
        &mut self,
        url: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.settings.fast_download {
            let save_dir = self
                .settings
                .previous_download
                .save_folder
                .clone()
                .unwrap_or_else(|| self.settings.download_dir.clone());
            let rx = self.bridge.fast_download(url, None, save_dir, None);
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                if let Ok(Err(err)) = rx.recv().await {
                    let _ = this.update(cx, |app, cx| {
                        let msg = localize_core_error(&err, app.settings.language);
                        app.show_toast(false, msg, cx);
                    });
                }
            })
            .detach();
            self.set_page(AppPage::Downloads, cx);
        } else {
            self.set_page(AppPage::Downloads, cx);
            self.open_add_download_modal(Some(url), window, cx);
        }
    }

    pub(crate) fn delete_history_item(&mut self, url: &str, cx: &mut Context<Self>) {
        if let Err(err) = self.bridge.history_remove(url) {
            let msg = localize_core_error(&err, self.settings.language);
            self.show_toast(false, msg, cx);
            return;
        }
        self.refresh_history_data();
        cx.notify();
    }

    pub(crate) fn clear_all_history(&mut self, cx: &mut Context<Self>) {
        if let Err(err) = self.bridge.history_clear() {
            let msg = localize_core_error(&err, self.settings.language);
            self.show_toast(false, msg, cx);
            return;
        }
        self.history_view.confirm_clear = false;
        self.refresh_history_data();
        cx.notify();
    }

    fn refresh_keyring_data(&mut self) {
        self.keyring_view.entries = self.bridge.keyring_list();
        self.add_download.available_credentials = self.keyring_view.entries.clone();
    }

    pub(crate) fn save_credential(&mut self, entry: CredentialEntry, cx: &mut Context<Self>) {
        match self.bridge.keyring_upsert(entry) {
            Ok(_) => {
                self.keyring_view.show_form = false;
                self.keyring_view.editing_id = None;
                self.refresh_keyring_data();
            }
            Err(err) => {
                let msg = localize_core_error(&err, self.settings.language);
                self.show_toast(false, msg, cx);
                return;
            }
        }
        cx.notify();
    }

    pub(crate) fn delete_credential(&mut self, id: &str, cx: &mut Context<Self>) {
        match self.bridge.keyring_remove(id) {
            Ok(_) => self.refresh_keyring_data(),
            Err(err) => {
                let msg = localize_core_error(&err, self.settings.language);
                self.show_toast(false, msg, cx);
                return;
            }
        }
        cx.notify();
    }

    pub(crate) fn recheck_settings_tools(&mut self, cx: &mut Context<Self>) {
        self.settings_view.recheck_tools();
        cx.notify();
    }

    pub(crate) fn save_settings_form(&mut self, cx: &mut Context<Self>) {
        let next = self.settings_view.to_settings();
        match self.bridge.apply_settings(next) {
            Ok(saved) => {
                self.settings = saved.clone();
                self.settings_view.sync_from_settings(&saved);
                self.settings_view.recheck_tools();
                let strings = Strings::for_lang(self.settings.language);
                self.settings_view.status_message =
                    Some((true, strings.settings_saved.to_string()));
                self.refresh_discovered_choices();
                self.show_toast(true, strings.settings_saved, cx);
            }
            Err(err) => {
                let localized = localize_core_error(&err, self.settings.language);
                self.settings_view.status_message = Some((false, localized.clone()));
                self.show_toast(false, localized, cx);
            }
        }
        cx.notify();
    }

    pub(crate) fn pick_folder_for_settings(&mut self, cx: &mut Context<Self>) {
        let initial = Some(self.settings_view.effective_download_dir());
        let rx = self.bridge.pick_folder(initial);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let Ok(Some(folder)) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                let old = app.settings.clone();
                let mut next = old.clone();
                next.download_dir = folder.clone();
                match app.bridge.apply_settings(next) {
                    Ok(saved) => {
                        app.settings = saved.clone();
                        app.sync_settings_view_preserving_dirty(&old, &saved);
                        app.settings_view.status_message = None;
                        app.refresh_discovered_choices();
                    }
                    Err(err) => {
                        app.settings_view.download_dir_input = folder.to_string_lossy().into_owned();
                        let localized = localize_core_error(&err, app.settings.language);
                        app.settings_view.status_message = Some((false, localized.clone()));
                        app.show_toast(false, localized, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn pick_file_for_settings(
        &mut self,
        target: SettingsFileTarget,
        cx: &mut Context<Self>,
    ) {
        let strings = Strings::for_lang(self.settings.language);
        let title = match target {
            SettingsFileTarget::Cookies => strings.select_cookies_file,
            SettingsFileTarget::Ytdlp => strings.ytdlp_path_label,
            SettingsFileTarget::Ffmpeg => strings.ffmpeg_path_label,
            SettingsFileTarget::Deno => strings.deno_path_label,
            SettingsFileTarget::Aria2c => strings.aria2c_path_label,
        };
        let rx = self.bridge.pick_file(title, &[]);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let Ok(Some(path)) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                let old = app.settings.clone();
                let mut next = old.clone();
                match target {
                    SettingsFileTarget::Cookies => next.cookies_path = Some(path),
                    SettingsFileTarget::Ytdlp => next.ytdlp_path = Some(path),
                    SettingsFileTarget::Ffmpeg => next.ffmpeg_path = Some(path),
                    SettingsFileTarget::Deno => next.deno_path = Some(path),
                    SettingsFileTarget::Aria2c => next.aria2c_path = Some(path),
                }
                match app.bridge.apply_settings(next) {
                    Ok(saved) => {
                        app.settings = saved.clone();
                        app.sync_settings_view_preserving_dirty(&old, &saved);
                        app.settings_view.status_message = None;
                        app.settings_view.recheck_tools();
                    }
                    Err(err) => {
                        let localized = localize_core_error(&err, app.settings.language);
                        app.settings_view.status_message = Some((false, localized.clone()));
                        app.show_toast(false, localized, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn open_settings_download_folder(&self) {
        let dir = self.settings_view.effective_download_dir();
        open_download_folder(&dir);
    }

    pub(crate) fn check_for_updates(&mut self, cx: &mut Context<Self>) {
        if self.about_view.checking_updates {
            return;
        }
        self.about_view.checking_updates = true;
        self.about_view.update_result = None;
        cx.notify();

        let rx = self
            .bridge
            .check_updates(APP_VERSION, self.settings.allow_preview_updates);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let received = rx.recv().await;
            let _ = this.update(cx, |app, cx| {
                app.about_view.checking_updates = false;
                app.about_view.update_result = Some(match received {
                    Ok(Ok(info)) => Ok(info),
                    Ok(Err(err)) => Err(localize_core_error(&err, app.settings.language)),
                    Err(_) => Err(Strings::for_lang(app.settings.language)
                        .update_check_failed
                        .to_string()),
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn open_external_url(&self, raw_url: &str) {
        let Ok(parsed) = url::Url::parse(raw_url.trim()) else {
            return;
        };
        if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none_or(str::is_empty)
        {
            return;
        }
        open_url_with_system(parsed.as_str());
    }

    pub(crate) fn show_toast(
        &mut self,
        is_success: bool,
        text: impl Into<String>,
        cx: &mut Context<Self>,
    ) {
        let id = self.next_toast_id;
        self.next_toast_id = self.next_toast_id.wrapping_add(1);
        self.toast = Some(ToastMessage {
            is_success,
            text: text.into(),
            id,
        });
        cx.notify();

        let timer = cx.background_executor().timer(Duration::from_secs(5));
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            timer.await;
            let _ = this.update(cx, |app, cx| {
                if dismiss_toast_if_id(&mut app.toast, id) {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn dismiss_toast(&mut self, cx: &mut Context<Self>) {
        if self.toast.take().is_some() {
            cx.notify();
        }
    }

    pub(crate) fn handle_launch_target(
        &mut self,
        target: LaunchTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match target {
            LaunchTarget::Url(url) => {
                self.set_page(AppPage::Downloads, cx);
                if self.settings.fast_download {
                    let save_dir = self
                        .settings
                        .previous_download
                        .save_folder
                        .clone()
                        .unwrap_or_else(|| self.settings.download_dir.clone());
                    let rx = self.bridge.fast_download(url, None, save_dir, None);
                    cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                        if let Ok(Err(err)) = rx.recv().await {
                            let _ = this.update(cx, |app, cx| {
                                let msg = localize_core_error(&err, app.settings.language);
                                app.show_toast(false, msg, cx);
                            });
                        }
                    })
                    .detach();
                } else {
                    self.open_add_download_modal(Some(url), window, cx);
                }
            }
            LaunchTarget::BatchFile(path) => {
                self.set_page(AppPage::Downloads, cx);
                self.discover_batch_path(path, cx);
            }
        }
    }

    fn refresh_discovered_choices(&mut self) {
        if let Some(info) = &self.add_download.discovered {
            let strings = Strings::for_lang(self.settings.language);
            self.add_download.quality_choices = build_quality_choices(info, strings);
            self.add_download.video_choices = build_video_choices(info, strings);
            self.add_download.audio_choices = build_audio_choices(info, strings);
            if self.add_download.selected_quality_ix >= self.add_download.quality_choices.len() {
                self.add_download.selected_quality_ix = 0;
            }
            if self.add_download.selected_video_ix >= self.add_download.video_choices.len() {
                self.add_download.selected_video_ix = 0;
            }
            if self.add_download.selected_audio_ix >= self.add_download.audio_choices.len() {
                self.add_download.selected_audio_ix = 0;
            }
        }
    }

    fn focused_text_input_fingerprint(&self, window: &Window) -> Option<u64> {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();

        if self.quick_url_focus.is_focused(window) {
            1u8.hash(&mut h);
            self.quick_url.hash(&mut h);
            return Some(h.finish());
        }
        if self.add_download.url_focus.is_focused(window) {
            2u8.hash(&mut h);
            self.add_download.url_input.hash(&mut h);
            return Some(h.finish());
        }
        if self.add_download.input_focus.is_focused(window) {
            3u8.hash(&mut h);
            match self.add_download.active_field {
                AddInputField::Url => {
                    0u8.hash(&mut h);
                    self.add_download.url_input.hash(&mut h);
                }
                AddInputField::SaveFilename => {
                    1u8.hash(&mut h);
                    self.add_download.custom_filename.hash(&mut h);
                }
                AddInputField::SubtitleSearch => {
                    2u8.hash(&mut h);
                    self.add_download.subtitle_search.hash(&mut h);
                }
                AddInputField::StartTime => {
                    3u8.hash(&mut h);
                    self.add_download.start_time.hash(&mut h);
                }
                AddInputField::EndTime => {
                    4u8.hash(&mut h);
                    self.add_download.end_time.hash(&mut h);
                }
                AddInputField::ManualUsername => {
                    5u8.hash(&mut h);
                    self.add_download.manual_username.hash(&mut h);
                }
                AddInputField::ManualPassword => {
                    6u8.hash(&mut h);
                    self.add_download.manual_password.hash(&mut h);
                }
                AddInputField::PlaylistItemFilename(idx) => {
                    7u8.hash(&mut h);
                    idx.hash(&mut h);
                    self.add_download
                        .playlist_filenames
                        .get(idx)
                        .map(String::as_str)
                        .unwrap_or("")
                        .hash(&mut h);
                }
                AddInputField::PlaylistItemStart(idx) => {
                    8u8.hash(&mut h);
                    idx.hash(&mut h);
                    self.add_download
                        .playlist_start_times
                        .get(idx)
                        .map(String::as_str)
                        .unwrap_or("")
                        .hash(&mut h);
                }
                AddInputField::PlaylistItemEnd(idx) => {
                    9u8.hash(&mut h);
                    idx.hash(&mut h);
                    self.add_download
                        .playlist_end_times
                        .get(idx)
                        .map(String::as_str)
                        .unwrap_or("")
                        .hash(&mut h);
                }
            }
            return Some(h.finish());
        }
        if self.history_view.focus.is_focused(window) {
            4u8.hash(&mut h);
            self.history_view.search.hash(&mut h);
            return Some(h.finish());
        }
        if self.keyring_view.focus.is_focused(window) {
            5u8.hash(&mut h);
            match self.keyring_view.active_field {
                KeyringField::Search => {
                    0u8.hash(&mut h);
                    self.keyring_view.search.hash(&mut h);
                }
                KeyringField::Name => {
                    1u8.hash(&mut h);
                    self.keyring_view.name_input.hash(&mut h);
                }
                KeyringField::Url => {
                    2u8.hash(&mut h);
                    self.keyring_view.url_input.hash(&mut h);
                }
                KeyringField::Username => {
                    3u8.hash(&mut h);
                    self.keyring_view.username_input.hash(&mut h);
                }
                KeyringField::Password => {
                    4u8.hash(&mut h);
                    self.keyring_view.password_input.hash(&mut h);
                }
            }
            return Some(h.finish());
        }
        let sv = &self.settings_view;
        let settings_inputs: [(u8, &FocusHandle, &str); 11] = [
            (10, &sv.download_dir_focus, &sv.download_dir_input),
            (11, &sv.ytdlp_focus, &sv.ytdlp_path_input),
            (12, &sv.ffmpeg_focus, &sv.ffmpeg_path_input),
            (13, &sv.deno_focus, &sv.deno_path_input),
            (14, &sv.aria2c_focus, &sv.aria2c_path_input),
            (15, &sv.proxy_url_focus, &sv.proxy_url_input),
            (16, &sv.speed_limit_focus, &sv.speed_limit_input),
            (17, &sv.discovery_args_focus, &sv.ytdlp_discovery_args_input),
            (18, &sv.download_args_focus, &sv.ytdlp_download_args_input),
            (19, &sv.pp_name_focus, &sv.pp_name_input),
            (20, &sv.pp_args_focus, &sv.pp_args_input),
        ];
        for (tag, handle, value) in settings_inputs {
            if handle.is_focused(window) {
                tag.hash(&mut h);
                value.hash(&mut h);
                return Some(h.finish());
            }
        }
        None
    }

    fn focused_copyable_text(&self, window: &Window) -> Option<String> {
        if self.quick_url_focus.is_focused(window) {
            return Some(self.quick_url.clone());
        }
        if self.add_download.url_focus.is_focused(window) {
            return Some(self.add_download.url_input.clone());
        }
        if self.add_download.input_focus.is_focused(window) {
            return match self.add_download.active_field {
                AddInputField::Url => Some(self.add_download.url_input.clone()),
                AddInputField::SaveFilename => Some(self.add_download.custom_filename.clone()),
                AddInputField::SubtitleSearch => Some(self.add_download.subtitle_search.clone()),
                AddInputField::StartTime => Some(self.add_download.start_time.clone()),
                AddInputField::EndTime => Some(self.add_download.end_time.clone()),
                AddInputField::ManualUsername => Some(self.add_download.manual_username.clone()),
                AddInputField::ManualPassword => None,
                AddInputField::PlaylistItemFilename(idx) => {
                    self.add_download.playlist_filenames.get(idx).cloned()
                }
                AddInputField::PlaylistItemStart(idx) => {
                    self.add_download.playlist_start_times.get(idx).cloned()
                }
                AddInputField::PlaylistItemEnd(idx) => {
                    self.add_download.playlist_end_times.get(idx).cloned()
                }
            };
        }
        if self.history_view.focus.is_focused(window) {
            return Some(self.history_view.search.clone());
        }
        if self.keyring_view.focus.is_focused(window) {
            return match self.keyring_view.active_field {
                KeyringField::Search => Some(self.keyring_view.search.clone()),
                KeyringField::Name => Some(self.keyring_view.name_input.clone()),
                KeyringField::Url => Some(self.keyring_view.url_input.clone()),
                KeyringField::Username => Some(self.keyring_view.username_input.clone()),
                KeyringField::Password => None,
            };
        }
        let sv = &self.settings_view;
        let settings_inputs: [(&FocusHandle, &str); 11] = [
            (&sv.download_dir_focus, &sv.download_dir_input),
            (&sv.ytdlp_focus, &sv.ytdlp_path_input),
            (&sv.ffmpeg_focus, &sv.ffmpeg_path_input),
            (&sv.deno_focus, &sv.deno_path_input),
            (&sv.aria2c_focus, &sv.aria2c_path_input),
            (&sv.proxy_url_focus, &sv.proxy_url_input),
            (&sv.speed_limit_focus, &sv.speed_limit_input),
            (&sv.discovery_args_focus, &sv.ytdlp_discovery_args_input),
            (&sv.download_args_focus, &sv.ytdlp_download_args_input),
            (&sv.pp_name_focus, &sv.pp_name_input),
            (&sv.pp_args_focus, &sv.pp_args_input),
        ];
        for (handle, value) in settings_inputs {
            if handle.is_focused(window) {
                return Some(value.to_string());
            }
        }
        None
    }

    fn clear_focused_cuttable_text(&mut self, window: &Window) -> bool {
        if self.quick_url_focus.is_focused(window) {
            if !self.quick_url.is_empty() {
                self.quick_url.clear();
                return true;
            }
            return false;
        }
        if self.add_download.url_focus.is_focused(window) {
            if !self.add_download.url_input.is_empty() {
                self.add_download.url_input.clear();
                self.add_download
                    .sync_auto_credential(self.settings.auto_use_keyring_credentials);
                return true;
            }
            return false;
        }
        if self.add_download.input_focus.is_focused(window) {
            let field = self.add_download.active_field;
            let buf: Option<&mut String> = match field {
                AddInputField::Url => Some(&mut self.add_download.url_input),
                AddInputField::SaveFilename => Some(&mut self.add_download.custom_filename),
                AddInputField::SubtitleSearch => Some(&mut self.add_download.subtitle_search),
                AddInputField::StartTime => Some(&mut self.add_download.start_time),
                AddInputField::EndTime => Some(&mut self.add_download.end_time),
                AddInputField::ManualUsername => Some(&mut self.add_download.manual_username),
                AddInputField::ManualPassword => None,
                AddInputField::PlaylistItemFilename(idx) => {
                    self.add_download.playlist_filenames.get_mut(idx)
                }
                AddInputField::PlaylistItemStart(idx) => {
                    self.add_download.playlist_start_times.get_mut(idx)
                }
                AddInputField::PlaylistItemEnd(idx) => {
                    self.add_download.playlist_end_times.get_mut(idx)
                }
            };
            if let Some(target) = buf
                && !target.is_empty()
            {
                target.clear();
                if field == AddInputField::Url {
                    self.add_download
                        .sync_auto_credential(self.settings.auto_use_keyring_credentials);
                } else if field == AddInputField::ManualUsername {
                    self.add_download.auth_user_override = true;
                }
                return true;
            }
            return false;
        }
        if self.history_view.focus.is_focused(window) {
            if !self.history_view.search.is_empty() {
                self.history_view.search.clear();
                self.refresh_history_data();
                return true;
            }
            return false;
        }
        if self.keyring_view.focus.is_focused(window) {
            let buf: Option<&mut String> = match self.keyring_view.active_field {
                KeyringField::Search => Some(&mut self.keyring_view.search),
                KeyringField::Name => Some(&mut self.keyring_view.name_input),
                KeyringField::Url => Some(&mut self.keyring_view.url_input),
                KeyringField::Username => Some(&mut self.keyring_view.username_input),
                KeyringField::Password => None,
            };
            if let Some(target) = buf
                && !target.is_empty()
            {
                target.clear();
                return true;
            }
            return false;
        }
        let sv = &mut self.settings_view;
        let target: Option<&mut String> = if sv.download_dir_focus.is_focused(window) {
            Some(&mut sv.download_dir_input)
        } else if sv.ytdlp_focus.is_focused(window) {
            Some(&mut sv.ytdlp_path_input)
        } else if sv.ffmpeg_focus.is_focused(window) {
            Some(&mut sv.ffmpeg_path_input)
        } else if sv.deno_focus.is_focused(window) {
            Some(&mut sv.deno_path_input)
        } else if sv.aria2c_focus.is_focused(window) {
            Some(&mut sv.aria2c_path_input)
        } else if sv.proxy_url_focus.is_focused(window) {
            Some(&mut sv.proxy_url_input)
        } else if sv.speed_limit_focus.is_focused(window) {
            Some(&mut sv.speed_limit_input)
        } else if sv.discovery_args_focus.is_focused(window) {
            Some(&mut sv.ytdlp_discovery_args_input)
        } else if sv.download_args_focus.is_focused(window) {
            Some(&mut sv.ytdlp_download_args_input)
        } else if sv.pp_name_focus.is_focused(window) {
            Some(&mut sv.pp_name_input)
        } else if sv.pp_args_focus.is_focused(window) {
            Some(&mut sv.pp_args_input)
        } else {
            None
        };
        if let Some(buf) = target
            && !buf.is_empty()
        {
            buf.clear();
            return true;
        }
        false
    }

    fn is_text_input_focused(&self, window: &Window) -> bool {
        self.settings_view.is_any_input_focused(window)
            || self.focused_text_input_fingerprint(window).is_some()
    }

    fn propagate_caret_visible(&mut self) {
        let v = self.caret_visible;
        self.add_download.caret_visible = v;
        self.settings_view.caret_visible = v;
        self.history_view.caret_visible = v;
        self.keyring_view.caret_visible = v;
    }

    pub(crate) fn reset_caret_blink(&mut self, cx: &mut Context<Self>) {
        self.caret_blink_active = true;
        self.caret_visible = true;
        self.propagate_caret_visible();
        self.caret_blink_epoch = self.caret_blink_epoch.wrapping_add(1);
        let epoch = self.caret_blink_epoch;
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(530))
                    .await;
                let keep_going = this
                    .update(cx, |app, cx| {
                        if !app.caret_blink_active || app.caret_blink_epoch != epoch {
                            return false;
                        }
                        app.caret_visible = !app.caret_visible;
                        app.propagate_caret_visible();
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    fn stop_caret_blink(&mut self) {
        self.caret_blink_active = false;
        self.caret_visible = true;
        self.propagate_caret_visible();
        self.caret_blink_epoch = self.caret_blink_epoch.wrapping_add(1);
    }

    fn sync_caret_blink(&mut self, window: &Window, cx: &mut Context<Self>) {
        let next_fp = self.focused_text_input_fingerprint(window);
        match next_caret_blink_action(self.caret_blink_active, self.caret_focus_fingerprint, next_fp)
        {
            CaretBlinkAction::Reset => {
                self.caret_focus_fingerprint = next_fp;
                self.reset_caret_blink(cx);
            }
            CaretBlinkAction::Stop => {
                self.caret_focus_fingerprint = None;
                self.stop_caret_blink();
            }
            CaretBlinkAction::Keep => {}
        }
    }

    pub(crate) fn handle_global_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &event.keystroke;
        let cmd = (ks.modifiers.control && !ks.modifiers.alt) || ks.modifiers.platform;
        let shift = ks.modifiers.shift;

        if ks.key.eq_ignore_ascii_case("escape") {
            if self.open_dropdown.is_some() {
                self.close_dropdown(cx);
                return;
            }
            if self.duplicate_prompt.is_some() {
                self.cancel_duplicate_downloads(cx);
                return;
            }
            if self.add_download.is_open {
                self.close_add_download_modal(cx);
                return;
            }
            if self.history_open || self.keyring_open || self.about_open {
                self.close_info_modals(cx);
                return;
            }
            if self.classic_menu != ClassicMenuOpen::None {
                self.set_classic_menu(ClassicMenuOpen::None, cx);
                return;
            }
            if self.settings_view.pp_form_open {
                self.settings_view.cancel_pp_form();
                cx.notify();
                return;
            }
        }

        if ks.key.eq_ignore_ascii_case("f1") && !cmd && !shift && !ks.modifiers.alt {
            self.open_about_modal(cx);
            return;
        }

        if !cmd {
            return;
        }

        if shift {
            if ks.key.eq_ignore_ascii_case("s") {
                self.stop_all_downloads(cx);
            } else if ks.key.eq_ignore_ascii_case("r") {
                self.retry_all_failed(cx);
            }
            return;
        }

        match ks.key.to_ascii_lowercase().as_str() {
            "n" => self.open_add_download_modal(None, window, cx),
            "h" => self.open_history_modal(cx),
            "k" => self.open_keyring_modal(cx),
            "i" => self.set_page(AppPage::Settings, cx),
            "q" => {
                self.bridge.shutdown();
                cx.quit();
            }
            "c" => {
                if let Some(text) = self.focused_copyable_text(window)
                    && !text.is_empty()
                {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                }
            }
            "x" => {
                if let Some(text) = self.focused_copyable_text(window)
                    && !text.is_empty()
                {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                    if self.clear_focused_cuttable_text(window) {
                        cx.notify();
                    }
                }
            }
            "v" => {
                if self.active_page == AppPage::Downloads
                    && !self.add_download.is_open
                    && !self.history_open
                    && !self.keyring_open
                    && !self.about_open
                    && self.duplicate_prompt.is_none()
                    && !self.is_text_input_focused(window)
                {
                    self.quick_paste(cx);
                    window.focus(&self.quick_url_focus);
                }
            }
            _ => {}
        }
    }
}

pub fn combine_batch_results(
    results: Vec<DiscoveryResult>,
    batch_title: &str,
    batch_url: &str,
) -> Option<DiscoveryResult> {
    if results.is_empty() {
        return None;
    }
    if results.len() == 1 {
        let single = results.into_iter().next().unwrap();
        if let DiscoveryResult::Playlist(ref pl) = single
            && pl.items.is_empty()
        {
            return None;
        }
        return Some(single);
    }

    let mut items: Vec<MediaInfo> = Vec::new();
    let mut thumbnail_url: Option<String> = None;
    let mut subtitles = Vec::new();
    let mut seen_sub_codes = std::collections::HashSet::new();
    let mut failed_urls = Vec::new();

    for res in results {
        match res {
            DiscoveryResult::Single(media) => {
                if thumbnail_url.is_none() {
                    thumbnail_url = media.thumbnail_url.clone();
                }
                for sub in &media.subtitles {
                    if seen_sub_codes.insert(sub.code.clone()) {
                        subtitles.push(sub.clone());
                    }
                }
                items.push(*media);
            }
            DiscoveryResult::Playlist(pl) => {
                if thumbnail_url.is_none() {
                    thumbnail_url = pl.thumbnail_url.clone();
                }
                for sub in pl.subtitles {
                    if seen_sub_codes.insert(sub.code.clone()) {
                        subtitles.push(sub);
                    }
                }
                failed_urls.extend(pl.failed_urls);
                items.extend(pl.items);
            }
        }
    }

    if items.is_empty() {
        return None;
    }

    Some(DiscoveryResult::Playlist(PlaylistInfo {
        title: batch_title.to_string(),
        url: batch_url.to_string(),
        thumbnail_url,
        items,
        subtitles,
        failed_urls,
    }))
}

pub fn cache_thumbnail_bounded(
    cache: &mut HashMap<String, Arc<gpui::Image>>,
    order: &mut VecDeque<String>,
    key: String,
    image: Arc<gpui::Image>,
    max_entries: usize,
) {
    if max_entries == 0 {
        return;
    }
    if cache.contains_key(&key) {
        order.retain(|k| k != &key);
    } else {
        while cache.len() >= max_entries {
            if let Some(oldest) = order.pop_front() {
                cache.remove(&oldest);
            } else {
                break;
            }
        }
    }
    order.push_back(key.clone());
    cache.insert(key, image);
}

pub fn dismiss_toast_if_id(toast: &mut Option<ToastMessage>, target_id: u64) -> bool {
    if toast.as_ref().is_some_and(|t| t.id == target_id) {
        *toast = None;
        true
    } else {
        false
    }
}

#[cfg(windows)]
fn open_path_with_system(path: &Path) {
    use beardl_core::process::CREATE_NO_WINDOW;
    use std::os::windows::process::CommandExt;

    let mut cmd = std::process::Command::new("explorer.exe");
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.arg(path);
    let _ = cmd.spawn();
}

#[cfg(not(windows))]
fn open_path_with_system(path: &Path) {
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(not(target_os = "macos"))]
    let program = "xdg-open";

    let mut cmd = std::process::Command::new(program);
    cmd.arg(path);
    let _ = cmd.spawn();
}

#[cfg(windows)]
fn open_url_with_system(url: &str) {
    use beardl_core::process::CREATE_NO_WINDOW;
    use std::os::windows::process::CommandExt;

    let mut cmd = std::process::Command::new("explorer.exe");
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.arg(url);
    let _ = cmd.spawn();
}

#[cfg(not(windows))]
fn open_url_with_system(url: &str) {
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(not(target_os = "macos"))]
    let program = "xdg-open";

    let mut cmd = std::process::Command::new(program);
    cmd.arg(url);
    let _ = cmd.spawn();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaretBlinkAction {
    Reset,
    Stop,
    Keep,
}

pub fn next_caret_blink_action(
    blink_active: bool,
    prev_fingerprint: Option<u64>,
    next_fingerprint: Option<u64>,
) -> CaretBlinkAction {
    match next_fingerprint {
        Some(fp) => {
            if !blink_active || prev_fingerprint != Some(fp) {
                CaretBlinkAction::Reset
            } else {
                CaretBlinkAction::Keep
            }
        }
        None => {
            if blink_active || prev_fingerprint.is_some() {
                CaretBlinkAction::Stop
            } else {
                CaretBlinkAction::Keep
            }
        }
    }
}

impl Render for BearDlApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_caret_blink(window, cx);
        render_shell(self, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use beardl_core::duplicates::{DuplicateDownload, DuplicateReason};
    use beardl_core::models::QualityPreset;

    #[test]
    fn dismiss_toast_if_id_only_clears_matching_toast() {
        let mut toast = Some(ToastMessage {
            is_success: true,
            text: "Saved".into(),
            id: 42,
        });

        assert!(!dismiss_toast_if_id(&mut toast, 41));
        assert!(toast.is_some());

        assert!(dismiss_toast_if_id(&mut toast, 42));
        assert!(toast.is_none());
    }

    #[test]
    fn duplicate_prompt_state_preserves_requests_and_m3u_metadata() {
        let req = DownloadRequest::basic(
            "https://example.com/v1",
            "Video 1",
            PathBuf::from("C:/Downloads"),
            QualityPreset::BestVideo,
        );
        let prompt = DuplicatePromptState {
            requests: vec![req.clone()],
            m3u_export: Some((
                PathBuf::from("C:/Downloads"),
                "Playlist".to_string(),
                vec![req],
            )),
            duplicates: vec![DuplicateDownload {
                url: "https://example.com/v1".to_string(),
                reason: DuplicateReason::Active,
                path: None,
            }],
        };

        assert_eq!(prompt.requests.len(), 1);
        assert_eq!(prompt.duplicates.len(), 1);
        assert_eq!(prompt.m3u_export.as_ref().unwrap().1, "Playlist");
    }

    #[test]
    fn combine_batch_results_handles_single_and_multi_entry_batches() {
        assert!(combine_batch_results(Vec::new(), "Batch", "C:/batch.txt").is_none());

        let m1 = MediaInfo {
            id: "1".into(),
            url: "https://example.com/1".into(),
            title: "One".into(),
            thumbnail_url: Some("https://example.com/t1.jpg".into()),
            ..Default::default()
        };
        let m2 = MediaInfo {
            id: "2".into(),
            url: "https://example.com/2".into(),
            title: "Two".into(),
            ..Default::default()
        };

        let single_res = combine_batch_results(
            vec![DiscoveryResult::Single(Box::new(m1.clone()))],
            "Batch",
            "C:/batch.txt",
        )
        .unwrap();
        assert!(matches!(single_res, DiscoveryResult::Single(_)));

        let multi_res = combine_batch_results(
            vec![
                DiscoveryResult::Single(Box::new(m1)),
                DiscoveryResult::Single(Box::new(m2)),
            ],
            "MyBatch",
            "C:/MyBatch.txt",
        )
        .unwrap();
        match multi_res {
            DiscoveryResult::Playlist(pl) => {
                assert_eq!(pl.title, "MyBatch");
                assert_eq!(pl.items.len(), 2);
                assert_eq!(
                    pl.thumbnail_url.as_deref(),
                    Some("https://example.com/t1.jpg")
                );
            }
            _ => panic!("expected synthetic playlist for multi-entry batch"),
        }
    }

    #[test]
    fn cache_thumbnail_ui_evicts_after_96_and_failed_fetch_does_not_poison_cache() {
        let img = crate::assets::bear_logo_image();
        let mut cache = HashMap::new();
        let mut order = VecDeque::new();

        for i in 0..=MAX_UI_THUMBNAILS {
            let key = format!("https://example.com/thumb-{i}.jpg");
            cache_thumbnail_bounded(&mut cache, &mut order, key, Arc::clone(&img), MAX_UI_THUMBNAILS);
        }

        assert!(cache.len() <= MAX_UI_THUMBNAILS);
        assert_eq!(cache.len(), MAX_UI_THUMBNAILS);
        assert_eq!(order.len(), MAX_UI_THUMBNAILS);
        assert!(!cache.contains_key("https://example.com/thumb-0.jpg"));
        assert!(cache.contains_key("https://example.com/thumb-1.jpg"));
        assert!(cache.contains_key(&format!("https://example.com/thumb-{MAX_UI_THUMBNAILS}.jpg")));

        // Re-inserting an existing key promotes it without exceeding MAX_UI_THUMBNAILS entries.
        cache_thumbnail_bounded(
            &mut cache,
            &mut order,
            "https://example.com/thumb-1.jpg".to_string(),
            Arc::clone(&img),
            MAX_UI_THUMBNAILS,
        );
        let extra = MAX_UI_THUMBNAILS + 1;
        cache_thumbnail_bounded(
            &mut cache,
            &mut order,
            format!("https://example.com/thumb-{extra}.jpg"),
            Arc::clone(&img),
            MAX_UI_THUMBNAILS,
        );
        assert_eq!(cache.len(), MAX_UI_THUMBNAILS);
        assert!(cache.contains_key("https://example.com/thumb-1.jpg"));
        assert!(!cache.contains_key("https://example.com/thumb-2.jpg"));

        // Failed fetch returns None from bridge and must not poison cache.
        let base = std::env::temp_dir().join(format!("beardl-thumb-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let bridge = CoreBridge::with_paths(base.join("settings.json"), base.join("data"));
        let failed = bridge.fetch_thumbnail("not-a-valid-url".to_string()).recv_blocking().unwrap();
        assert!(failed.is_none());
        assert!(!cache.contains_key("not-a-valid-url"));
        bridge.shutdown();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn caret_blink_state_machine_resets_on_focus_and_typing_and_stops_when_unfocused() {
        // Idle unfocused -> Keep (zero background work)
        assert_eq!(next_caret_blink_action(false, None, None), CaretBlinkAction::Keep);

        // Unfocused -> focused: Reset immediately so caret is visible on first frame
        assert_eq!(
            next_caret_blink_action(false, None, Some(101)),
            CaretBlinkAction::Reset
        );

        // Focused, same fingerprint (e.g. 530ms blink tick or download progress): Keep
        assert_eq!(
            next_caret_blink_action(true, Some(101), Some(101)),
            CaretBlinkAction::Keep
        );

        // Focused, text changed or focus switched to another input: Reset (solid while typing)
        assert_eq!(
            next_caret_blink_action(true, Some(101), Some(202)),
            CaretBlinkAction::Reset
        );

        // Focused -> unfocused: Stop timer (zero idle CPU)
        assert_eq!(
            next_caret_blink_action(true, Some(202), None),
            CaretBlinkAction::Stop
        );
    }
}
