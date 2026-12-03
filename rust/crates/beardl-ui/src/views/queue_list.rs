use crate::app::BearDlApp;
use crate::assets::bear_logo_image;
use crate::i18n::{Strings, downloads_count_label, localize_download_failure};
use crate::rtl;
use crate::theme::ThemePalette;
use crate::widgets;
use beardl_core::models::{
    DownloadEvent, DownloadId, DownloadProgress, DownloadRequest, DownloadStatus, Language,
    MediaFileType,
};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ObjectFit, ParentElement, Rgba,
    SharedString, StatefulInteractiveElement, Styled, StyledImage, div, img,
    prelude::FluentBuilder, px, relative, rgb,
};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueFilter {
    All,
    Active,
    Running,
    Queued,
    Completed,
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UiDownloadItem {
    pub id: DownloadId,
    pub request: DownloadRequest,
    pub status: DownloadStatus,
    pub progress: DownloadProgress,
}

impl UiDownloadItem {
    pub fn display_path(&self) -> Option<&Path> {
        match &self.status {
            DownloadStatus::Completed {
                output_path: Some(path),
            } => Some(path.as_path()),
            _ => self
                .request
                .suggested_save_folder
                .as_deref()
                .or(Some(self.request.save_dir.as_path()))
                .filter(|p| !p.as_os_str().is_empty()),
        }
    }
}

pub fn apply_download_event(items: &mut Vec<UiDownloadItem>, event: DownloadEvent) -> bool {
    match event {
        DownloadEvent::Added { id, request } => {
            if !items.iter().any(|item| item.id == id) {
                items.insert(
                    0,
                    UiDownloadItem {
                        id,
                        request,
                        status: DownloadStatus::Queued,
                        progress: DownloadProgress::default(),
                    },
                );
                true
            } else {
                false
            }
        }
        DownloadEvent::StatusChanged { id, status } => {
            if let Some(item) = items.iter_mut().find(|item| item.id == id) {
                if matches!(status, DownloadStatus::Completed { .. }) {
                    item.progress.percent = 100.0;
                }
                item.status = status;
                true
            } else {
                false
            }
        }
        DownloadEvent::Progress { id, progress } => {
            if let Some(item) = items.iter_mut().find(|item| item.id == id) {
                item.progress = progress;
                true
            } else {
                false
            }
        }
        DownloadEvent::Removed { id } => {
            let before = items.len();
            items.retain(|item| item.id != id);
            items.len() != before
        }
        DownloadEvent::LogUpdated { .. } => false,
    }
}

pub fn filter_matches(item: &UiDownloadItem, filter: QueueFilter) -> bool {
    match filter {
        QueueFilter::All => true,
        QueueFilter::Active => matches!(
            item.status,
            DownloadStatus::Queued
                | DownloadStatus::Running
                | DownloadStatus::Paused
                | DownloadStatus::PostProcessing
        ),
        QueueFilter::Running => matches!(
            item.status,
            DownloadStatus::Running | DownloadStatus::Paused | DownloadStatus::PostProcessing
        ),
        QueueFilter::Queued => matches!(item.status, DownloadStatus::Queued),
        QueueFilter::Completed => matches!(item.status, DownloadStatus::Completed { .. }),
        QueueFilter::Failed => {
            matches!(
                item.status,
                DownloadStatus::Failed { .. } | DownloadStatus::Cancelled
            )
        }
    }
}

pub fn count_for_filter(items: &[UiDownloadItem], filter: QueueFilter) -> usize {
    items
        .iter()
        .filter(|item| filter_matches(item, filter))
        .count()
}

#[cfg(windows)]
pub fn open_folder_path(path: &Path) {
    use beardl_core::process::CREATE_NO_WINDOW;
    use std::os::windows::process::CommandExt;

    let mut cmd = std::process::Command::new("explorer.exe");
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.arg(path);
    let _ = cmd.spawn();
}

#[cfg(not(windows))]
pub fn open_folder_path(path: &Path) {
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(not(target_os = "macos"))]
    let program = "xdg-open";

    let mut cmd = std::process::Command::new(program);
    cmd.arg(path);
    let _ = cmd.spawn();
}

#[cfg(windows)]
pub fn open_item_location(item: &UiDownloadItem) {
    use beardl_core::process::CREATE_NO_WINDOW;
    use std::os::windows::process::CommandExt;

    if let DownloadStatus::Completed {
        output_path: Some(ref p),
    } = item.status
        && p.exists()
    {
        let mut cmd = std::process::Command::new("explorer.exe");
        cmd.creation_flags(CREATE_NO_WINDOW);
        let escaped = p.display().to_string().replace('"', "");
        cmd.raw_arg(format!("/select,\"{escaped}\""));
        let _ = cmd.spawn();
    } else {
        let folder = item
            .request
            .suggested_save_folder
            .as_deref()
            .unwrap_or(&item.request.save_dir);
        open_folder_path(folder);
    }
}

#[cfg(not(windows))]
pub fn open_item_location(item: &UiDownloadItem) {
    let fallback = item
        .request
        .suggested_save_folder
        .as_deref()
        .unwrap_or(&item.request.save_dir);
    let target = match &item.status {
        DownloadStatus::Completed {
            output_path: Some(p),
        } if p.exists() => p.parent().unwrap_or(fallback),
        _ => fallback,
    };

    open_folder_path(target);
}

pub fn status_pill_colors(
    status: &DownloadStatus,
    palette: &ThemePalette,
    strings: &'static Strings,
) -> (&'static str, Rgba, Rgba) {
    match status {
        DownloadStatus::Running => (
            strings.status_downloading,
            palette.status_running_fg,
            palette.status_running_bg,
        ),
        DownloadStatus::Paused => (
            strings.status_paused,
            palette.status_warning_fg,
            palette.status_warning_bg,
        ),
        DownloadStatus::PostProcessing => (
            strings.status_post_processing,
            palette.status_warning_fg,
            palette.status_warning_bg,
        ),
        DownloadStatus::Queued => (
            strings.status_queued,
            palette.pill_neutral_fg,
            palette.pill_neutral_bg,
        ),
        DownloadStatus::Completed { .. } => (
            strings.status_completed,
            palette.status_success_fg,
            palette.status_success_bg,
        ),
        DownloadStatus::Failed { .. } => (
            strings.status_failed,
            palette.status_error_fg,
            palette.status_error_bg,
        ),
        DownloadStatus::Cancelled => (
            strings.status_cancelled,
            palette.pill_neutral_fg,
            palette.pill_neutral_bg,
        ),
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;

    let value = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if value < MB {
        format!("{:.1} KB", value / KB)
    } else if value < GB {
        format!("{:.1} MB", value / MB)
    } else {
        format!("{:.2} GB", value / GB)
    }
}

pub fn format_size_progress(downloaded: Option<u64>, total: Option<u64>) -> Option<String> {
    match (downloaded, total) {
        (Some(dl), Some(tot)) if tot > 0 => {
            Some(format!("{} / {}", format_bytes(dl), format_bytes(tot)))
        }
        (Some(dl), _) if dl > 0 => Some(format_bytes(dl)),
        (None, Some(tot)) if tot > 0 => Some(format_bytes(tot)),
        _ => None,
    }
}

fn clamp_percent(percent: f32) -> f32 {
    if percent.is_finite() {
        percent.clamp(0.0, 100.0)
    } else {
        0.0
    }
}

pub fn format_telemetry_chips(item: &UiDownloadItem) -> Vec<String> {
    let mut chips = Vec::new();
    let show_progress = matches!(
        item.status,
        DownloadStatus::Queued
            | DownloadStatus::Running
            | DownloadStatus::Paused
            | DownloadStatus::PostProcessing
            | DownloadStatus::Completed { .. }
    );
    if !show_progress {
        return chips;
    }

    let safe_percent = clamp_percent(item.progress.percent);
    chips.push(format!("{safe_percent:.1}%"));

    if matches!(item.status, DownloadStatus::Running) {
        if let Some(speed) = item
            .progress
            .speed_text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            chips.push(speed.to_string());
        }
        if let Some(eta) = item
            .progress
            .eta_text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            chips.push(eta.to_string());
        }
    }

    if let Some(size) =
        format_size_progress(item.progress.downloaded_bytes, item.progress.total_bytes)
    {
        chips.push(size);
    }

    chips
}

fn file_type_chip_label(ft: MediaFileType) -> &'static str {
    match ft {
        MediaFileType::Video => "VIDEO",
        MediaFileType::Mp4 => "MP4",
        MediaFileType::Webm => "WEBM",
        MediaFileType::Mkv => "MKV",
        MediaFileType::Mov => "MOV",
        MediaFileType::Avi => "AVI",
        MediaFileType::Audio => "AUDIO",
        MediaFileType::Mp3 => "MP3",
        MediaFileType::M4a => "M4A",
        MediaFileType::Opus => "OPUS",
        MediaFileType::Flac => "FLAC",
        MediaFileType::Wav => "WAV",
        MediaFileType::Ogg => "OGG",
    }
}

fn action_button(
    id: (&'static str, u64),
    icon: &'static str,
    label: &'static str,
    is_rtl: bool,
    bg: Rgba,
    hover_bg: Rgba,
    border: Rgba,
    text_color: Rgba,
) -> gpui::Stateful<gpui::Div> {
    rtl::row_dir(
        is_rtl,
        div()
            .min_h(px(28.))
            .px(px(9.))
            .py(px(4.))
            .rounded(px(6.))
            .bg(bg)
            .border_1()
            .border_color(border)
            .flex()
            .items_center()
            .justify_center()
            .gap_1p5(),
    )
    .id(id)
    .cursor_pointer()
    .hover(move |style| style.bg(hover_bg))
    .child(widgets::fluent_icon(icon, 11.0, text_color))
    .child(
        div()
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(text_color)
            .whitespace_nowrap()
            .child(label),
    )
}

fn render_thumbnail(
    item: &UiDownloadItem,
    thumbnails: &HashMap<String, Arc<gpui::Image>>,
    palette: &ThemePalette,
) -> gpui::Div {
    let loaded = item
        .request
        .thumbnail_url
        .as_ref()
        .and_then(|url| thumbnails.get(url.trim()));

    let base = div()
        .w(px(96.))
        .h(px(54.))
        .flex_shrink_0()
        .rounded(px(8.))
        .bg(palette.thumbnail_bg)
        .border_1()
        .border_color(palette.border)
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center();

    if let Some(thumb) = loaded {
        base.child(
            img(thumb.clone())
                .w(px(96.))
                .h(px(54.))
                .rounded(px(8.))
                .object_fit(ObjectFit::Cover),
        )
    } else {
        base.child(
            img(bear_logo_image())
                .w(px(28.))
                .h(px(28.))
                .rounded(px(6.))
                .opacity(0.65),
        )
    }
}

fn render_progress_bar(
    percent: f32,
    bar_color: Rgba,
    is_rtl: bool,
    palette: &ThemePalette,
) -> gpui::Div {
    let safe_percent = clamp_percent(percent);
    let fraction = safe_percent / 100.0;

    div()
        .w_full()
        .h(px(6.))
        .rounded_full()
        .bg(palette.track_bg)
        .overflow_hidden()
        .flex()
        .flex_row()
        .when(is_rtl, |el| el.justify_end())
        .child(div().h_full().w(relative(fraction)).bg(bar_color))
}

fn render_download_card(
    item: &UiDownloadItem,
    expanded_log: Option<&str>,
    thumbnails: &HashMap<String, Arc<gpui::Image>>,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let lang = if is_rtl {
        Language::Arabic
    } else {
        Language::English
    };

    let custom_title = item
        .request
        .custom_filename
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let req_title = item.request.title.trim();
    let (title, title_is_fallback_url) = if let Some(custom) = custom_title {
        (custom.to_string(), false)
    } else if !req_title.is_empty() {
        (item.request.title.clone(), false)
    } else {
        (item.request.url.clone(), true)
    };

    let (status_label, status_fg, status_bg) = status_pill_colors(&item.status, &palette, strings);
    let show_progress_bar = !matches!(item.status, DownloadStatus::Cancelled);
    let bar_color = match item.status {
        DownloadStatus::Completed { .. } => palette.status_success_fg,
        DownloadStatus::Paused | DownloadStatus::PostProcessing => palette.status_warning_fg,
        DownloadStatus::Failed { .. } => palette.status_error_fg,
        _ => palette.accent,
    };

    let title_row = rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .flex()
            .items_start()
            .justify_between()
            .gap_2(),
    )
    .child(if title_is_fallback_url {
        rtl::ltr_chip(title, palette.text)
            .flex_1()
            .min_w(px(0.))
            .overflow_hidden()
            .text_ellipsis()
            .whitespace_nowrap()
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .into_any_element()
    } else {
        rtl::text_dir(
            is_rtl,
            div()
                .flex_1()
                .min_w(px(0.))
                .overflow_hidden()
                .line_clamp(2)
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.text),
        )
        .child(title)
        .into_any_element()
    })
    .child(
        div()
            .flex_shrink_0()
            .px(px(6.))
            .py(px(2.))
            .rounded(px(6.))
            .bg(palette.pill_neutral_bg)
            .border_1()
            .border_color(palette.border)
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .child(rtl::ltr_chip(
                file_type_chip_label(item.request.file_type),
                palette.pill_neutral_fg,
            )),
    );

    let mut status_row = rtl::row_dir(
        is_rtl,
        div().w_full().flex().flex_wrap().items_center().gap_2(),
    )
    .child(widgets::status_pill(status_label, status_fg, status_bg));

    if let DownloadStatus::Failed { reason, .. } = &item.status {
        let localized = localize_download_failure(reason, lang);
        status_row = status_row.child(
            rtl::text_dir(
                is_rtl,
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .line_clamp(2)
                    .text_xs()
                    .text_color(palette.status_error_fg),
            )
            .child(localized),
        );
    } else {
        let telemetry_chips = format_telemetry_chips(item);
        for (idx, chip) in telemetry_chips.into_iter().enumerate() {
            let color = if idx == 0 {
                palette.text
            } else {
                palette.muted
            };
            let el = rtl::ltr_chip(chip, color).text_xs();
            let el = if idx == 0 {
                el.font_weight(FontWeight::MEDIUM)
            } else {
                el
            };
            status_row = status_row.child(el);
        }
    }

    let mut info_col = rtl::align_start(
        is_rtl,
        div().flex_1().min_w(px(0.)).flex().flex_col().gap(px(6.)),
    )
    .child(title_row)
    .child(status_row);

    if show_progress_bar {
        info_col = info_col.child(render_progress_bar(
            item.progress.percent,
            bar_color,
            is_rtl,
            &palette,
        ));
    }

    if let Some(path) = item.display_path() {
        let path_str = path.to_string_lossy().into_owned();
        info_col = info_col.child(
            div().w_full().min_w(px(0.)).overflow_hidden().child(
                rtl::ltr_chip(path_str, palette.muted)
                    .w_full()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .text_xs(),
            ),
        );
    }

    let item_id = item.id;
    let is_log_open = expanded_log.is_some();
    let mut actions = rtl::row_dir(
        is_rtl,
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1p5()
            .flex_shrink_0(),
    );

    match &item.status {
        DownloadStatus::Running | DownloadStatus::PostProcessing => {
            actions = actions
                .child(
                    action_button(
                        ("download-pause", item_id.0),
                        widgets::icons::PAUSE,
                        strings.action_pause,
                        is_rtl,
                        palette.elevated_bg,
                        palette.subtle_hover,
                        palette.border,
                        palette.text,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.pause_download(item_id, cx);
                    })),
                )
                .child(
                    action_button(
                        ("download-stop", item_id.0),
                        widgets::icons::STOP,
                        strings.action_stop,
                        is_rtl,
                        palette.elevated_bg,
                        palette.subtle_hover,
                        palette.border,
                        palette.text,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.cancel_download(item_id, cx);
                    })),
                );
        }
        DownloadStatus::Paused => {
            actions = actions
                .child(
                    action_button(
                        ("download-resume", item_id.0),
                        widgets::icons::PLAY,
                        strings.action_resume,
                        is_rtl,
                        palette.accent,
                        palette.accent_hover,
                        palette.accent,
                        rgb(0xffffff),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.resume_download(item_id, cx);
                    })),
                )
                .child(
                    action_button(
                        ("download-stop", item_id.0),
                        widgets::icons::STOP,
                        strings.action_stop,
                        is_rtl,
                        palette.elevated_bg,
                        palette.subtle_hover,
                        palette.border,
                        palette.text,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.cancel_download(item_id, cx);
                    })),
                );
        }
        DownloadStatus::Queued => {
            actions = actions.child(
                action_button(
                    ("download-stop", item_id.0),
                    widgets::icons::STOP,
                    strings.action_stop,
                    is_rtl,
                    palette.elevated_bg,
                    palette.subtle_hover,
                    palette.border,
                    palette.text,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.cancel_download(item_id, cx);
                })),
            );
        }
        DownloadStatus::Completed { output_path } => {
            if let Some(path) = output_path.clone() {
                let path_for_play = path.clone();
                let path_for_copy = path;
                actions = actions
                    .child(
                        action_button(
                            ("download-play", item_id.0),
                            widgets::icons::PLAY,
                            strings.action_play,
                            is_rtl,
                            palette.elevated_bg,
                            palette.subtle_hover,
                            palette.border,
                            palette.text,
                        )
                        .on_click(cx.listener(move |this, _, _, _| {
                            this.open_download_file(&path_for_play);
                        })),
                    )
                    .child(
                        action_button(
                            ("download-copy-path", item_id.0),
                            widgets::icons::LINK,
                            strings.action_copy_path,
                            is_rtl,
                            palette.elevated_bg,
                            palette.subtle_hover,
                            palette.border,
                            palette.text,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.copy_download_path(&path_for_copy, cx);
                        })),
                    );
            }
            let item_for_open = item.clone();
            actions = actions.child(
                action_button(
                    ("download-open", item_id.0),
                    widgets::icons::FOLDER,
                    strings.action_open_folder,
                    is_rtl,
                    palette.elevated_bg,
                    palette.subtle_hover,
                    palette.border,
                    palette.text,
                )
                .on_click(cx.listener(move |this, _, _, _| {
                    this.open_download_folder(&item_for_open);
                })),
            );
        }
        DownloadStatus::Failed { .. } | DownloadStatus::Cancelled => {
            actions = actions
                .child(
                    action_button(
                        ("download-retry", item_id.0),
                        widgets::icons::REFRESH,
                        strings.action_retry,
                        is_rtl,
                        palette.accent,
                        palette.accent_hover,
                        palette.accent,
                        rgb(0xffffff),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.retry_download(item_id, cx);
                    })),
                )
                .child(
                    action_button(
                        ("download-remove", item_id.0),
                        widgets::icons::DELETE,
                        strings.action_clear,
                        is_rtl,
                        palette.elevated_bg,
                        palette.subtle_hover,
                        palette.border,
                        palette.muted,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.remove_download(item_id, cx);
                    })),
                );
        }
    }

    actions = actions.child(
        action_button(
            ("download-log-toggle", item_id.0),
            widgets::icons::LOG,
            if is_log_open {
                strings.action_hide_log
            } else {
                strings.action_view_log
            },
            is_rtl,
            if is_log_open {
                palette.accent_subtle
            } else {
                palette.elevated_bg
            },
            palette.subtle_hover,
            if is_log_open {
                palette.accent_subtle_border
            } else {
                palette.border
            },
            if is_log_open {
                palette.accent_fg
            } else {
                palette.text
            },
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.toggle_download_log(item_id, cx);
        })),
    );

    let main_row = rtl::row_dir(is_rtl, div().w_full().flex().items_center().gap_3())
        .child(render_thumbnail(item, thumbnails, &palette))
        .child(info_col)
        .child(actions);

    let mut card = rtl::align_start(
        is_rtl,
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .rounded(px(8.))
            .bg(palette.card_bg)
            .border_1()
            .border_color(palette.border),
    )
    .id(("download-card", item_id.0))
    .child(main_row);

    if let Some(log_text) = expanded_log {
        let trimmed = log_text.trim();
        let fallback_text: SharedString = if is_rtl {
            "لا توجد مخرجات في السجل بعد.".into()
        } else {
            "No log output yet.".into()
        };

        let log_header = rtl::row_dir(
            is_rtl,
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap_2(),
        )
        .child(
            rtl::text_dir(
                is_rtl,
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.muted),
            )
            .child(strings.action_view_log),
        )
        .child(
            action_button(
                ("download-log-copy", item_id.0),
                widgets::icons::PASTE,
                strings.action_copy_log,
                is_rtl,
                palette.elevated_bg,
                palette.subtle_hover,
                palette.border,
                palette.text,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.copy_download_log(item_id, cx);
            })),
        );

        let mut lines_col = div().w_full().flex().flex_col().gap(px(2.));
        if trimmed.is_empty() {
            lines_col = lines_col.child(
                rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(palette.muted))
                    .child(fallback_text),
            );
        } else {
            for line in log_text.lines() {
                let line_text = if line.is_empty() {
                    " ".to_string()
                } else {
                    format!("\u{200E}{line}")
                };
                lines_col = lines_col.child(
                    div()
                        .w_full()
                        .text_left()
                        .text_xs()
                        .font_family("Consolas")
                        .text_color(palette.text)
                        .child(line_text),
                );
            }
        }

        let log_scroll = div()
            .id(("download-log-scroll", item_id.0))
            .w_full()
            .h(px(200.))
            .overflow_y_scroll()
            .p_2()
            .rounded(px(8.))
            .bg(palette.input_bg)
            .border_1()
            .border_color(palette.border)
            .child(lines_col);

        card = card
            .child(div().w_full().h(px(1.)).bg(palette.border))
            .child(log_header)
            .child(log_scroll);
    }

    card
}

#[allow(clippy::too_many_arguments)]
pub fn render_queue_section_with_details(
    items: &[UiDownloadItem],
    filter: QueueFilter,
    expanded_logs: &HashMap<DownloadId, String>,
    thumbnails: &HashMap<String, Arc<gpui::Image>>,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement + use<> {
    let lang = if is_rtl {
        Language::Arabic
    } else {
        Language::English
    };

    let filtered: Vec<&UiDownloadItem> = items
        .iter()
        .filter(|item| filter_matches(item, filter))
        .collect();

    let filters = [
        (QueueFilter::All, "queue-filter-all", strings.filter_all),
        (
            QueueFilter::Active,
            "queue-filter-active",
            strings.filter_active,
        ),
        (
            QueueFilter::Completed,
            "queue-filter-completed",
            strings.filter_completed,
        ),
        (
            QueueFilter::Failed,
            "queue-filter-failed",
            strings.filter_failed,
        ),
    ];

    let mut filter_pills = rtl::row_dir(is_rtl, div().flex().items_center().gap_2());
    for (filter_item, id, label) in filters {
        let count = count_for_filter(items, filter_item);
        let active = filter == filter_item
            || (filter_item == QueueFilter::Active && filter == QueueFilter::Running);
        let label_color = if active { rgb(0xffffff) } else { palette.text };
        let count_color = if active { rgb(0xffffff) } else { palette.muted };

        filter_pills = filter_pills.child(
            div()
                .id(id)
                .px_3()
                .py_1()
                .rounded_md()
                .border_1()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .bg(if active {
                    palette.accent
                } else {
                    palette.surface_alt
                })
                .border_color(if active {
                    palette.accent
                } else {
                    palette.border
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_queue_filter(filter_item, cx);
                }))
                .child(
                    rtl::row_dir(
                        is_rtl,
                        div().flex().items_center().gap_1().text_color(label_color),
                    )
                    .child(label)
                    .child(rtl::ltr_chip(format!("({count})"), count_color)),
                ),
        );
    }

    let header = rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3(),
    )
    .child(
        rtl::text_dir(
            is_rtl,
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.text),
        )
        .child(downloads_count_label(lang, filtered.len())),
    )
    .child(filter_pills);

    let list_body = if filtered.is_empty() {
        rtl::align_start(
            is_rtl,
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap_1()
                .p_5()
                .rounded(px(12.))
                .bg(palette.card_bg)
                .border_1()
                .border_color(palette.border),
        )
        .child(
            rtl::text_dir(
                is_rtl,
                div()
                    .w_full()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.text),
            )
            .child(strings.empty_filtered_title),
        )
        .child(
            rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(palette.muted))
                .child(strings.empty_filtered_subtitle),
        )
        .into_any_element()
    } else {
        let mut cards_col = div().w_full().flex().flex_col().gap_3();
        for item in filtered {
            let log_text = expanded_logs.get(&item.id).map(String::as_str);
            cards_col = cards_col.child(render_download_card(
                item, log_text, thumbnails, is_rtl, palette, strings, cx,
            ));
        }

        div()
            .id("queue-scroll")
            .w_full()
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .child(cards_col)
            .into_any_element()
    };

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap_3()
        .child(header)
        .child(list_body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use beardl_core::models::{DownloadFailureReason, QualityPreset};
    use std::path::PathBuf;

    fn sample_request(title: &str) -> DownloadRequest {
        DownloadRequest::basic(
            format!("https://example.com/{title}"),
            title.to_string(),
            PathBuf::from("C:/Downloads"),
            QualityPreset::BestVideo,
        )
    }

    #[test]
    fn apply_download_event_lifecycle_updates_status_and_progress() {
        let mut items = Vec::new();
        let id1 = DownloadId(1);
        let id2 = DownloadId(2);

        assert!(apply_download_event(
            &mut items,
            DownloadEvent::Added {
                id: id1,
                request: sample_request("first"),
            },
        ));
        assert!(apply_download_event(
            &mut items,
            DownloadEvent::Added {
                id: id2,
                request: sample_request("second"),
            },
        ));
        // Duplicate Added for id1 should be ignored
        assert!(!apply_download_event(
            &mut items,
            DownloadEvent::Added {
                id: id1,
                request: sample_request("duplicate"),
            },
        ));

        assert_eq!(items.len(), 2);
        // Newest download appears at top (index 0)
        assert_eq!(items[0].id, id2);
        assert_eq!(items[1].id, id1);
        assert_eq!(items[1].status, DownloadStatus::Queued);

        assert!(apply_download_event(
            &mut items,
            DownloadEvent::StatusChanged {
                id: id1,
                status: DownloadStatus::Running,
            },
        ));
        assert_eq!(items[1].status, DownloadStatus::Running);

        assert!(apply_download_event(
            &mut items,
            DownloadEvent::Progress {
                id: id1,
                progress: DownloadProgress {
                    percent: 47.5,
                    speed_text: Some("2.4 MiB/s".to_string()),
                    eta_text: Some("00:12".to_string()),
                    downloaded_bytes: Some(500),
                    total_bytes: Some(1000),
                },
            },
        ));
        assert!((items[1].progress.percent - 47.5).abs() < f32::EPSILON);
        assert_eq!(items[1].progress.speed_text.as_deref(), Some("2.4 MiB/s"));
        assert_eq!(items[1].progress.eta_text.as_deref(), Some("00:12"));

        assert!(!apply_download_event(
            &mut items,
            DownloadEvent::StatusChanged {
                id: DownloadId(999),
                status: DownloadStatus::Cancelled,
            },
        ));
        assert!(!apply_download_event(
            &mut items,
            DownloadEvent::Progress {
                id: DownloadId(999),
                progress: DownloadProgress::default(),
            },
        ));

        let out = PathBuf::from("C:/Downloads/first.mp4");
        assert!(apply_download_event(
            &mut items,
            DownloadEvent::StatusChanged {
                id: id1,
                status: DownloadStatus::Completed {
                    output_path: Some(out.clone()),
                },
            },
        ));
        assert_eq!(
            items[1].status,
            DownloadStatus::Completed {
                output_path: Some(out)
            }
        );
        assert!((items[1].progress.percent - 100.0).abs() < f32::EPSILON);
    }

    #[test]
    fn apply_download_event_handles_failed_and_cancelled() {
        let mut items = Vec::new();
        let id1 = DownloadId(10);
        let id2 = DownloadId(11);

        apply_download_event(
            &mut items,
            DownloadEvent::Added {
                id: id1,
                request: sample_request("broken"),
            },
        );
        apply_download_event(
            &mut items,
            DownloadEvent::Added {
                id: id2,
                request: sample_request("stopped"),
            },
        );

        let expected_reason = DownloadFailureReason::ProcessExited {
            code: Some(1),
            detail: "HTTP 403".to_string(),
        };
        apply_download_event(
            &mut items,
            DownloadEvent::StatusChanged {
                id: id1,
                status: DownloadStatus::Failed {
                    reason: expected_reason.clone(),
                    message: "HTTP 403".to_string(),
                },
            },
        );
        apply_download_event(
            &mut items,
            DownloadEvent::StatusChanged {
                id: id2,
                status: DownloadStatus::Cancelled,
            },
        );

        assert_eq!(
            items[1].status,
            DownloadStatus::Failed {
                reason: expected_reason,
                message: "HTTP 403".to_string(),
            }
        );
        assert_eq!(items[0].status, DownloadStatus::Cancelled);
    }

    #[test]
    fn filter_matches_and_count_for_filter_cover_all_statuses() {
        let items = vec![
            UiDownloadItem {
                id: DownloadId(1),
                request: sample_request("queued"),
                status: DownloadStatus::Queued,
                progress: DownloadProgress::default(),
            },
            UiDownloadItem {
                id: DownloadId(2),
                request: sample_request("running"),
                status: DownloadStatus::Running,
                progress: DownloadProgress::default(),
            },
            UiDownloadItem {
                id: DownloadId(3),
                request: sample_request("post"),
                status: DownloadStatus::PostProcessing,
                progress: DownloadProgress::default(),
            },
            UiDownloadItem {
                id: DownloadId(4),
                request: sample_request("done"),
                status: DownloadStatus::Completed { output_path: None },
                progress: DownloadProgress {
                    percent: 100.0,
                    ..Default::default()
                },
            },
            UiDownloadItem {
                id: DownloadId(5),
                request: sample_request("err"),
                status: DownloadStatus::Failed {
                    reason: DownloadFailureReason::StartFailed("boom".to_string()),
                    message: "boom".to_string(),
                },
                progress: DownloadProgress::default(),
            },
            UiDownloadItem {
                id: DownloadId(6),
                request: sample_request("cancel"),
                status: DownloadStatus::Cancelled,
                progress: DownloadProgress::default(),
            },
        ];

        assert_eq!(count_for_filter(&items, QueueFilter::All), 6);
        assert_eq!(count_for_filter(&items, QueueFilter::Active), 3);
        assert_eq!(count_for_filter(&items, QueueFilter::Completed), 1);
        assert_eq!(count_for_filter(&items, QueueFilter::Failed), 2);

        assert!(filter_matches(&items[0], QueueFilter::Active));
        assert!(filter_matches(&items[1], QueueFilter::Active));
        assert!(filter_matches(&items[2], QueueFilter::Active));
        assert!(!filter_matches(&items[3], QueueFilter::Active));

        assert!(filter_matches(&items[3], QueueFilter::Completed));
        assert!(!filter_matches(&items[4], QueueFilter::Completed));

        assert!(filter_matches(&items[4], QueueFilter::Failed));
        assert!(filter_matches(&items[5], QueueFilter::Failed));
        assert!(!filter_matches(&items[0], QueueFilter::Failed));
    }

    #[test]
    fn paused_status_matches_active_and_running_filters() {
        let paused = UiDownloadItem {
            id: DownloadId(99),
            request: sample_request("paused"),
            status: DownloadStatus::Paused,
            progress: DownloadProgress {
                percent: 33.3,
                ..Default::default()
            },
        };

        assert!(filter_matches(&paused, QueueFilter::All));
        assert!(filter_matches(&paused, QueueFilter::Active));
        assert!(filter_matches(&paused, QueueFilter::Running));
        assert!(!filter_matches(&paused, QueueFilter::Queued));
        assert!(!filter_matches(&paused, QueueFilter::Completed));
        assert!(!filter_matches(&paused, QueueFilter::Failed));
    }

    #[test]
    fn status_pill_colors_cover_all_variants() {
        let palette = ThemePalette::dark();
        let strings = Strings::for_lang(Language::English);

        assert_eq!(
            status_pill_colors(&DownloadStatus::Running, &palette, strings),
            (
                strings.status_downloading,
                palette.status_running_fg,
                palette.status_running_bg
            )
        );
        assert_eq!(
            status_pill_colors(&DownloadStatus::Paused, &palette, strings),
            (
                strings.status_paused,
                palette.status_warning_fg,
                palette.status_warning_bg
            )
        );
        assert_eq!(
            status_pill_colors(&DownloadStatus::PostProcessing, &palette, strings),
            (
                strings.status_post_processing,
                palette.status_warning_fg,
                palette.status_warning_bg
            )
        );
        assert_eq!(
            status_pill_colors(&DownloadStatus::Queued, &palette, strings),
            (
                strings.status_queued,
                palette.pill_neutral_fg,
                palette.pill_neutral_bg
            )
        );
        assert_eq!(
            status_pill_colors(
                &DownloadStatus::Completed { output_path: None },
                &palette,
                strings
            ),
            (
                strings.status_completed,
                palette.status_success_fg,
                palette.status_success_bg
            )
        );
        assert_eq!(
            status_pill_colors(
                &DownloadStatus::Failed {
                    reason: DownloadFailureReason::IoError("disk full".into()),
                    message: "disk full".into(),
                },
                &palette,
                strings
            ),
            (
                strings.status_failed,
                palette.status_error_fg,
                palette.status_error_bg
            )
        );
        assert_eq!(
            status_pill_colors(&DownloadStatus::Cancelled, &palette, strings),
            (
                strings.status_cancelled,
                palette.pill_neutral_fg,
                palette.pill_neutral_bg
            )
        );
    }

    #[test]
    fn format_bytes_and_size_progress_format_units_cleanly() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.00 GB");

        assert_eq!(
            format_size_progress(Some(512), Some(1024)),
            Some("512 B / 1.0 KB".to_string())
        );
        assert_eq!(
            format_size_progress(Some(2048), None),
            Some("2.0 KB".to_string())
        );
        assert_eq!(
            format_size_progress(None, Some(1024 * 1024)),
            Some("1.0 MB".to_string())
        );
        assert_eq!(format_size_progress(None, None), None);
        assert_eq!(format_size_progress(Some(0), Some(0)), None);
    }

    #[test]
    fn format_telemetry_chips_and_display_path_handle_states() {
        let mut item = UiDownloadItem {
            id: DownloadId(12),
            request: sample_request("video"),
            status: DownloadStatus::Running,
            progress: DownloadProgress {
                percent: 42.4,
                speed_text: Some("3.2 MiB/s".to_string()),
                eta_text: Some("00:15".to_string()),
                downloaded_bytes: Some(10 * 1024 * 1024),
                total_bytes: Some(25 * 1024 * 1024),
            },
        };

        assert_eq!(
            format_telemetry_chips(&item),
            vec![
                "42.4%".to_string(),
                "3.2 MiB/s".to_string(),
                "00:15".to_string(),
                "10.0 MB / 25.0 MB".to_string(),
            ]
        );
        assert_eq!(item.display_path(), Some(Path::new("C:/Downloads")));

        item.status = DownloadStatus::Paused;
        assert_eq!(
            format_telemetry_chips(&item),
            vec!["42.4%".to_string(), "10.0 MB / 25.0 MB".to_string()]
        );

        item.status = DownloadStatus::Completed {
            output_path: Some(PathBuf::from("C:/Downloads/video.mp4")),
        };
        item.progress.percent = 100.0;
        assert_eq!(
            item.display_path(),
            Some(Path::new("C:/Downloads/video.mp4"))
        );

        item.status = DownloadStatus::Failed {
            reason: DownloadFailureReason::StartFailed("err".into()),
            message: "err".into(),
        };
        assert!(format_telemetry_chips(&item).is_empty());
    }
}
