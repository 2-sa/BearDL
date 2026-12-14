use crate::app::{APP_VERSION, BearDlApp};
use crate::assets::bear_logo_image;
use crate::i18n::{Strings, duplicates_count_label, queued_count_label};
use crate::input::{TextKeyAction, apply_text_keystroke};
use crate::rtl;
use crate::theme::ThemePalette;
use crate::views::about::render_about_dialog;
use crate::views::add_download::render_add_download_dialog_card;
use crate::views::history::render_history_dialog;
use crate::views::keyring::render_keyring_dialog;
use crate::views::queue_list::{QueueFilter, UiDownloadItem, render_queue_section_with_details};
use crate::views::settings::render_settings_view;
use crate::widgets;
use beardl_core::duplicates::DuplicateDownload;
use beardl_core::models::{
    DownloadRequest, DownloadStatus, Language, LayoutMode,
};
use beardl_core::url_extract::extract_http_url;
use gpui::{
    AnyElement, Context, Corner, CursorStyle, FontWeight, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, ParentElement, Rgba, StatefulInteractiveElement, Styled, Window,
    WindowControlArea, anchored, deferred, div, img, point, prelude::FluentBuilder, px, rgb,
};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppPage {
    Downloads,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassicMenuOpen {
    None,
    File,
    Edit,
    View,
    Downloads,
    Help,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastMessage {
    pub is_success: bool,
    pub text: String,
    pub id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicatePromptState {
    pub requests: Vec<DownloadRequest>,
    pub m3u_export: Option<(PathBuf, String, Vec<DownloadRequest>)>,
    pub duplicates: Vec<DuplicateDownload>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QueueCounts {
    pub all: usize,
    pub running: usize,
    pub queued: usize,
    pub completed: usize,
    pub failed: usize,
}

pub fn compute_queue_counts(items: &[UiDownloadItem]) -> QueueCounts {
    let mut counts = QueueCounts {
        all: items.len(),
        ..Default::default()
    };
    for item in items {
        match item.status {
            DownloadStatus::Running
            | DownloadStatus::Paused
            | DownloadStatus::PostProcessing => counts.running += 1,
            DownloadStatus::Queued => counts.queued += 1,
            DownloadStatus::Completed { .. } => counts.completed += 1,
            DownloadStatus::Failed { .. } | DownloadStatus::Cancelled => counts.failed += 1,
        }
    }
    counts
}

pub fn extract_clipboard_http_url(raw: Option<&str>) -> Option<String> {
    raw.and_then(extract_http_url)
}

pub fn should_show_clipboard_suggestion(
    clipboard_url: Option<&str>,
    quick_url: &str,
    dismissed_url: Option<&str>,
) -> bool {
    let Some(candidate) = clipboard_url.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    if candidate == quick_url.trim() {
        return false;
    }
    dismissed_url.map(str::trim) != Some(candidate)
}

pub fn can_stop_all(items: &[UiDownloadItem]) -> bool {
    items.iter().any(|item| {
        matches!(
            item.status,
            DownloadStatus::Queued
                | DownloadStatus::Running
                | DownloadStatus::Paused
                | DownloadStatus::PostProcessing
        )
    })
}

pub fn can_retry_all(items: &[UiDownloadItem]) -> bool {
    items
        .iter()
        .any(|item| matches!(item.status, DownloadStatus::Failed { .. }))
}

pub fn can_clear_queued(items: &[UiDownloadItem]) -> bool {
    items
        .iter()
        .any(|item| matches!(item.status, DownloadStatus::Queued))
}

pub fn can_clear_completed(items: &[UiDownloadItem]) -> bool {
    items.iter().any(|item| {
        matches!(
            item.status,
            DownloadStatus::Completed { .. }
                | DownloadStatus::Cancelled
                | DownloadStatus::Failed { .. }
        )
    })
}

pub fn caption_buttons_on_left(is_rtl: bool) -> bool {
    is_rtl
}

pub fn next_menu_on_hover(
    active: ClassicMenuOpen,
    hovered_menu: ClassicMenuOpen,
    is_hovered: bool,
) -> Option<ClassicMenuOpen> {
    if is_hovered && active != ClassicMenuOpen::None && active != hovered_menu {
        Some(hovered_menu)
    } else {
        None
    }
}

fn filter_title(filter: QueueFilter, strings: &'static Strings) -> &'static str {
    match filter {
        QueueFilter::All => strings.nav_all,
        QueueFilter::Active | QueueFilter::Running => strings.nav_running,
        QueueFilter::Queued => strings.nav_queued,
        QueueFilter::Completed => strings.nav_completed,
        QueueFilter::Failed => strings.nav_failed,
    }
}

fn filter_count(filter: QueueFilter, counts: QueueCounts) -> usize {
    match filter {
        QueueFilter::All => counts.all,
        QueueFilter::Active => counts.running + counts.queued,
        QueueFilter::Running => counts.running,
        QueueFilter::Queued => counts.queued,
        QueueFilter::Completed => counts.completed,
        QueueFilter::Failed => counts.failed,
    }
}

#[allow(clippy::too_many_arguments)]
fn sidebar_filter_row(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    count: usize,
    badge_fg: Rgba,
    badge_bg: Rgba,
    active: bool,
    is_rtl: bool,
    palette: &ThemePalette,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let hover_bg = palette.subtle_hover;

    rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .px(px(8.))
            .py(px(7.))
            .rounded(px(6.))
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .bg(if active {
                palette.subtle_hover
            } else {
                gpui::rgba(0x00000000)
            }),
    )
    .id(id)
    .cursor_pointer()
    .when(!active, |el| el.hover(move |s| s.bg(hover_bg)))
    .on_click(on_click)
    .child(
        rtl::row_dir(
            is_rtl,
            div().flex_1().min_w(px(0.)).flex().items_center().gap_2(),
        )
        .child(
            div()
                .w(px(3.))
                .h(px(16.))
                .rounded_full()
                .flex_shrink_0()
                .bg(if active {
                    palette.accent
                } else {
                    gpui::rgba(0x00000000)
                }),
        )
        .child(widgets::fluent_icon(
            icon,
            14.0,
            if active {
                palette.accent
            } else {
                palette.muted
            },
        ).w(px(16.)))
        .child(
            rtl::text_dir(
                is_rtl,
                div()
                    .text_sm()
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if active { palette.text } else { palette.muted })
                    .whitespace_nowrap(),
            )
            .child(label),
        ),
    )
    .when(count > 0, |row| {
        row.child(
            div()
                .min_w(px(20.))
                .h(px(20.))
                .px(px(6.))
                .rounded_full()
                .bg(badge_bg)
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .child(rtl::ltr_chip(count.to_string(), badge_fg)),
        )
    })
}

fn sidebar_nav_row(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    active: bool,
    is_rtl: bool,
    palette: &ThemePalette,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let hover_bg = palette.subtle_hover;

    rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .px(px(8.))
            .py(px(7.))
            .rounded(px(6.))
            .flex()
            .items_center()
            .gap_2()
            .bg(if active {
                palette.subtle_hover
            } else {
                gpui::rgba(0x00000000)
            }),
    )
    .id(id)
    .cursor_pointer()
    .when(!active, |el| el.hover(move |s| s.bg(hover_bg)))
    .on_click(on_click)
    .child(
        div()
            .w(px(3.))
            .h(px(16.))
            .rounded_full()
            .flex_shrink_0()
            .bg(if active {
                palette.accent
            } else {
                gpui::rgba(0x00000000)
            }),
    )
    .child(widgets::fluent_icon(
        icon,
        14.0,
        if active {
            palette.accent
        } else {
            palette.muted
        },
    ).w(px(16.)))
    .child(
        rtl::text_dir(
            is_rtl,
            div()
                .text_sm()
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(if active { palette.text } else { palette.muted })
                .whitespace_nowrap(),
        )
        .child(label),
    )
}

fn render_recovery_banner(
    pending_count: usize,
    is_rtl: bool,
    palette: &ThemePalette,
    strings: &'static Strings,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let lang = if is_rtl {
        Language::Arabic
    } else {
        Language::English
    };

    rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .px_4()
            .py_3()
            .rounded(px(12.))
            .bg(palette.status_warning_bg)
            .border_1()
            .border_color(palette.status_warning_fg),
    )
    .child(
        rtl::align_start(
            is_rtl,
            div().flex_1().min_w(px(200.)).flex().flex_col().gap(px(2.)),
        )
        .child(
            rtl::row_dir(is_rtl, div().flex().items_center().gap_2())
                .child(
                    rtl::text_dir(
                        is_rtl,
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.text),
                    )
                    .child(strings.recovery_title),
                )
                .child(widgets::status_pill(
                    queued_count_label(lang, pending_count),
                    palette.status_warning_fg,
                    palette.elevated_bg,
                )),
        )
        .child(
            rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(palette.muted))
                .child(strings.recovery_message),
        ),
    )
    .child(
        rtl::row_dir(is_rtl, div().flex().items_center().gap_2().flex_shrink_0())
            .child(widgets::primary_button(
                "recovery-recover-btn",
                strings.action_recover_downloads,
                palette,
                true,
                cx.listener(|this, _, _, cx| {
                    this.recover_pending_downloads(cx);
                }),
            ))
            .child(widgets::secondary_button(
                "recovery-discard-btn",
                strings.action_ignore,
                palette,
                true,
                cx.listener(|this, _, _, cx| {
                    this.discard_pending_recovery(cx);
                }),
            )),
    )
}

fn render_quick_url_card(
    app: &BearDlApp,
    is_rtl: bool,
    palette: &ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let is_focused = app.quick_url_focus.is_focused(window);
    let has_text = !app.quick_url.trim().is_empty();

    let url_input = div()
        .id("quick-url-input")
        .track_focus(&app.quick_url_focus)
        .flex_1()
        .min_w(px(0.))
        .min_h(px(36.))
        .px_1()
        .py_1()
        .flex()
        .items_center()
        .cursor(CursorStyle::IBeam)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, window, cx| {
                window.focus(&this.quick_url_focus);
                cx.notify();
            }),
        )
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            let ks = &event.keystroke;
            let is_paste = ((ks.modifiers.control && !ks.modifiers.alt) || ks.modifiers.platform)
                && ks.key.eq_ignore_ascii_case("v");
            let pasted = if is_paste {
                cx.read_from_clipboard()
                    .and_then(|item| item.text())
                    .map(|t| t.trim().to_string())
            } else {
                None
            };

            match apply_text_keystroke(&mut this.quick_url, ks, pasted.as_deref(), true) {
                TextKeyAction::Submit => {
                    cx.stop_propagation();
                    this.quick_download_or_customize(window, cx);
                }
                TextKeyAction::Changed | TextKeyAction::Cleared => {
                    cx.stop_propagation();
                    cx.notify();
                }
                TextKeyAction::Ignored => {}
            }
        }))
        .child(widgets::text_input_content(
            &app.quick_url,
            strings.quick_url_placeholder,
            is_focused,
            app.caret_visible,
            true,
            is_rtl,
            palette,
        ));

    let hover_bg = palette.subtle_hover;
    let accent_hover = palette.accent_hover;
    let accent_pressed = palette.accent_pressed;

    let customize_btn = div()
        .id("quick-url-customize-btn")
        .min_h(px(36.))
        .px(px(12.))
        .py(px(6.))
        .rounded(px(8.))
        .bg(palette.elevated_bg)
        .border_1()
        .border_color(palette.border)
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .when(has_text, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.quick_customize(window, cx);
                }))
        })
        .when(!has_text, |el| el.opacity(0.45))
        .child(
            rtl::row_dir(is_rtl, div().flex().items_center().gap_1p5())
                .child(widgets::fluent_icon(
                    widgets::icons::CUSTOMIZE,
                    13.0,
                    palette.text,
                ))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette.text)
                        .whitespace_nowrap()
                        .child(strings.action_customize),
                ),
        );

    let download_btn = div()
        .id("quick-url-download-btn")
        .min_h(px(36.))
        .px(px(14.))
        .py(px(6.))
        .rounded(px(8.))
        .bg(palette.accent)
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .when(has_text, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(accent_hover))
                .active(move |s| s.bg(accent_pressed))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.quick_download(cx);
                }))
        })
        .when(!has_text, |el| el.opacity(0.45))
        .child(
            rtl::row_dir(is_rtl, div().flex().items_center().gap_1p5())
                .child(widgets::fluent_icon(
                    widgets::icons::DOWNLOAD,
                    13.0,
                    rgb(0xffffff),
                ))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xffffff))
                        .whitespace_nowrap()
                        .child(strings.action_download),
                ),
        );

    rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .px(px(14.))
            .py(px(8.))
            .rounded(px(12.))
            .bg(palette.card_bg)
            .border_1()
            .border_color(if is_focused {
                palette.accent
            } else {
                palette.border
            }),
    )
    .child(widgets::fluent_icon(widgets::icons::LINK, 15.0, palette.muted))
    .child(url_input)
    .when(!app.quick_url.is_empty(), |row| {
        row.child(widgets::icon_button_glyph(
            "quick-url-clear-btn",
            widgets::icons::DISMISS,
            12.0,
            palette,
            true,
            cx.listener(|this, _, _, cx| {
                this.quick_clear(cx);
            }),
        ))
    })
    .child(widgets::icon_button_glyph(
        "quick-url-paste-btn",
        widgets::icons::PASTE,
        14.0,
        palette,
        true,
        cx.listener(|this, _, window, cx| {
            this.quick_paste(cx);
            window.focus(&this.quick_url_focus);
        }),
    ))
    .child(customize_btn)
    .child(download_btn)
}

fn render_clipboard_suggestion_bar(
    url: &str,
    is_rtl: bool,
    palette: &ThemePalette,
    strings: &'static Strings,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_3()
            .py_2()
            .rounded(px(12.))
            .bg(palette.accent_subtle)
            .border_1()
            .border_color(palette.accent_subtle_border),
    )
    .child(
        rtl::row_dir(
            is_rtl,
            div().flex_1().min_w(px(0.)).flex().items_center().gap_2(),
        )
        .child(widgets::fluent_icon(
            widgets::icons::PASTE,
            14.0,
            palette.accent_fg,
        ))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(palette.text)
                .whitespace_nowrap()
                .child(strings.clipboard_detected),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .child(rtl::ltr_chip(url.to_string(), palette.accent_fg)),
        ),
    )
    .child(
        rtl::row_dir(is_rtl, div().flex().items_center().gap_1p5().flex_shrink_0())
            .child(
                widgets::primary_button(
                    "clipboard-use-btn",
                    strings.action_use_url,
                    palette,
                    true,
                    cx.listener(|this, _, window, cx| {
                        this.use_clipboard_suggestion(cx);
                        window.focus(&this.quick_url_focus);
                    }),
                )
                .min_h(px(30.))
                .px(px(12.))
                .py(px(4.)),
            )
            .child(widgets::icon_button_glyph(
                "clipboard-dismiss-btn",
                widgets::icons::DISMISS,
                12.0,
                palette,
                true,
                cx.listener(|this, _, _, cx| {
                    this.dismiss_clipboard_suggestion(cx);
                }),
            )),
    )
}

fn render_batch_actions_row(
    items: &[UiDownloadItem],
    is_rtl: bool,
    palette: &ThemePalette,
    strings: &'static Strings,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    rtl::row_dir(is_rtl, div().flex().items_center().gap_1p5())
        .when(can_stop_all(items), |row| {
            row.child(widgets::secondary_button(
                "batch-stop-all",
                strings.action_stop_all,
                palette,
                true,
                cx.listener(|this, _, _, cx| {
                    this.stop_all_downloads(cx);
                }),
            ))
        })
        .when(can_retry_all(items), |row| {
            row.child(widgets::secondary_button(
                "batch-retry-all",
                strings.action_retry_all,
                palette,
                true,
                cx.listener(|this, _, _, cx| {
                    this.retry_all_failed(cx);
                }),
            ))
        })
        .when(can_clear_queued(items), |row| {
            row.child(widgets::secondary_button(
                "batch-clear-queued",
                strings.action_clear_queued,
                palette,
                true,
                cx.listener(|this, _, _, cx| {
                    this.clear_queued_downloads(cx);
                }),
            ))
        })
        .when(can_clear_completed(items), |row| {
            row.child(widgets::secondary_button(
                "batch-clear-completed",
                strings.action_clear_completed,
                palette,
                true,
                cx.listener(|this, _, _, cx| {
                    this.clear_completed_downloads(cx);
                }),
            ))
        })
}

fn render_modern_empty_state(
    is_rtl: bool,
    palette: &ThemePalette,
    strings: &'static Strings,
) -> impl IntoElement {
    let hint_tile = |header_el: AnyElement, text: &'static str| {
        div()
            .flex_1()
            .min_w(px(140.))
            .p(px(10.))
            .rounded(px(10.))
            .bg(palette.surface_alt)
            .border_1()
            .border_color(palette.border)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_1p5()
            .child(header_el)
            .child(
                div()
                    .w_full()
                    .text_center()
                    .text_xs()
                    .text_color(palette.muted)
                    .child(text),
            )
    };

    let key_badge = |key: &'static str| {
        div()
            .px_2()
            .py(px(2.))
            .rounded(px(6.))
            .bg(palette.accent_subtle)
            .border_1()
            .border_color(palette.accent_subtle_border)
            .flex()
            .items_center()
            .justify_center()
            .child(
                rtl::ltr_chip(key, palette.accent_fg)
                    .font_family("Consolas")
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .into_any_element()
    };

    div()
        .w_full()
        .flex_1()
        .min_h(px(0.))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .w_full()
                .max_w(px(540.))
                .px(px(24.))
                .py(px(20.))
                .rounded(px(16.))
                .bg(palette.card_bg)
                .border_1()
                .border_color(palette.border)
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .child(img(bear_logo_image()).w(px(60.)).h(px(60.)).rounded(px(14.)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(20.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_center()
                                .text_color(palette.text)
                                .child(strings.empty_downloads_title),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_center()
                                .text_color(palette.muted)
                                .child(strings.empty_downloads_subtitle),
                        ),
                )
                .child(
                    rtl::row_dir(
                        is_rtl,
                        div().w_full().pt_1().flex().flex_wrap().gap(px(10.)),
                    )
                    .child(hint_tile(key_badge("Ctrl+V"), strings.hint_paste_shortcut))
                    .child(hint_tile(
                        widgets::fluent_icon(widgets::icons::DRAG, 20.0, palette.accent_fg)
                            .into_any_element(),
                        strings.hint_batch_file,
                    ))
                    .child(hint_tile(key_badge("Enter"), strings.hint_enter_submit)),
                ),
        )
}

fn render_classic_home_card(
    is_rtl: bool,
    palette: &ThemePalette,
    strings: &'static Strings,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let quick_link = |id: &'static str,
                      icon: &'static str,
                      label: &'static str,
                      on_click: Box<dyn Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App)>| {
        let hover_bg = palette.subtle_hover;
        rtl::row_dir(
            is_rtl,
            div()
                .px_2p5()
                .py_1p5()
                .rounded(px(6.))
                .flex()
                .items_center()
                .gap_2(),
        )
        .id(id)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(move |ev, win, app| on_click(ev, win, app))
        .child(widgets::fluent_icon(icon, 14.0, palette.accent_fg))
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(palette.accent_fg)
                .child(label),
        )
    };

    rtl::align_start(
        is_rtl,
        div()
            .w_full()
            .max_w(px(560.))
            .p(px(48.))
            .flex()
            .flex_col()
            .gap_3(),
    )
    .child(img(bear_logo_image()).w(px(64.)).h(px(64.)).rounded(px(14.)))
    .child(
        rtl::text_dir(
            is_rtl,
            div()
                .w_full()
                .text_size(px(24.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.text),
        )
        .child(strings.empty_downloads_title),
    )
    .child(
        rtl::text_dir(
            is_rtl,
            div().w_full().text_size(px(13.)).text_color(palette.muted),
        )
        .child(strings.empty_downloads_subtitle),
    )
    .child(
        rtl::align_start(is_rtl, div().pt_2().flex().flex_col().gap_1())
            .child(quick_link(
                "classic-home-add",
                widgets::icons::ADD,
                strings.action_add_download,
                Box::new(cx.listener(|this, _, window, cx| {
                    this.open_add_download_modal(None, window, cx);
                })),
            ))
            .child(quick_link(
                "classic-home-keyring",
                widgets::icons::KEY,
                strings.nav_keyring,
                Box::new(cx.listener(|this, _, _, cx| {
                    this.open_keyring_modal(cx);
                })),
            ))
            .child(quick_link(
                "classic-home-settings",
                widgets::icons::SETTINGS,
                strings.nav_settings,
                Box::new(cx.listener(|this, _, _, cx| {
                    this.set_page(AppPage::Settings, cx);
                })),
            )),
    )
}

fn render_active_non_downloads_page(
    app: &BearDlApp,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> AnyElement {
    match app.active_page {
        AppPage::Downloads => div().into_any_element(),
        AppPage::Settings => {
            render_settings_view(app, is_rtl, palette, strings, window, cx).into_any_element()
        }
    }
}

fn render_modern_shell(
    app: &BearDlApp,
    counts: QueueCounts,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let on_downloads = app.active_page == AppPage::Downloads;

    let sidebar = div()
        .w(px(176.))
        .h_full()
        .flex_shrink_0()
        .bg(palette.bg)
        .px_2()
        .py_3()
        .flex()
        .flex_col()
        .gap_1()
        .child(sidebar_filter_row(
            "nav-filter-all",
            widgets::icons::ALL_APPS,
            strings.nav_all,
            counts.all,
            palette.accent_fg,
            palette.accent_subtle,
            on_downloads && app.queue_filter == QueueFilter::All,
            is_rtl,
            &palette,
            cx.listener(|this, _, _, cx| {
                this.set_page(AppPage::Downloads, cx);
                this.set_queue_filter(QueueFilter::All, cx);
            }),
        ))
        .child(sidebar_filter_row(
            "nav-filter-running",
            widgets::icons::PLAY,
            strings.nav_running,
            counts.running,
            palette.status_running_fg,
            palette.status_running_bg,
            on_downloads
                && matches!(
                    app.queue_filter,
                    QueueFilter::Running | QueueFilter::Active
                ),
            is_rtl,
            &palette,
            cx.listener(|this, _, _, cx| {
                this.set_page(AppPage::Downloads, cx);
                this.set_queue_filter(QueueFilter::Running, cx);
            }),
        ))
        .child(sidebar_filter_row(
            "nav-filter-queued",
            widgets::icons::CLOCK,
            strings.nav_queued,
            counts.queued,
            palette.pill_neutral_fg,
            palette.pill_neutral_bg,
            on_downloads && app.queue_filter == QueueFilter::Queued,
            is_rtl,
            &palette,
            cx.listener(|this, _, _, cx| {
                this.set_page(AppPage::Downloads, cx);
                this.set_queue_filter(QueueFilter::Queued, cx);
            }),
        ))
        .child(sidebar_filter_row(
            "nav-filter-completed",
            widgets::icons::CHECKMARK,
            strings.nav_completed,
            counts.completed,
            palette.status_success_fg,
            palette.status_success_bg,
            on_downloads && app.queue_filter == QueueFilter::Completed,
            is_rtl,
            &palette,
            cx.listener(|this, _, _, cx| {
                this.set_page(AppPage::Downloads, cx);
                this.set_queue_filter(QueueFilter::Completed, cx);
            }),
        ))
        .child(sidebar_filter_row(
            "nav-filter-failed",
            widgets::icons::ERROR_BADGE,
            strings.nav_failed,
            counts.failed,
            palette.status_error_fg,
            palette.status_error_bg,
            on_downloads && app.queue_filter == QueueFilter::Failed,
            is_rtl,
            &palette,
            cx.listener(|this, _, _, cx| {
                this.set_page(AppPage::Downloads, cx);
                this.set_queue_filter(QueueFilter::Failed, cx);
            }),
        ))
        .child(div().flex_1())
        .child(sidebar_nav_row(
            "nav-save-folder",
            widgets::icons::FOLDER,
            strings.nav_save_folder,
            false,
            is_rtl,
            &palette,
            cx.listener(|this, _, _, _| {
                this.open_settings_download_folder();
            }),
        ))
        .child(div().w_full().h(px(1.)).my_1().bg(palette.divider))
        .child(sidebar_nav_row(
            "nav-history",
            widgets::icons::HISTORY,
            strings.nav_history,
            app.history_open,
            is_rtl,
            &palette,
            cx.listener(|this, _, _, cx| {
                this.open_history_modal(cx);
            }),
        ))
        .child(sidebar_nav_row(
            "nav-keyring",
            widgets::icons::KEY,
            strings.nav_keyring,
            app.keyring_open,
            is_rtl,
            &palette,
            cx.listener(|this, _, _, cx| {
                this.open_keyring_modal(cx);
            }),
        ))
        .child(sidebar_nav_row(
            "nav-settings",
            widgets::icons::SETTINGS,
            strings.nav_settings,
            app.active_page == AppPage::Settings,
            is_rtl,
            &palette,
            cx.listener(|this, _, _, cx| {
                this.set_page(AppPage::Settings, cx);
            }),
        ))
        .child(
            div()
                .relative()
                .w_full()
                .flex()
                .flex_col()
                .child(sidebar_nav_row(
                    "nav-help",
                    widgets::icons::HELP,
                    strings.menu_help,
                    app.modern_help_menu_open || app.about_open,
                    is_rtl,
                    &palette,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_modern_help_menu(cx);
                    }),
                ))
                .when(app.modern_help_menu_open, |wrap| {
                    let help_panel = render_classic_menu_panel(
                        app,
                        ClassicMenuOpen::Help,
                        is_rtl,
                        &palette,
                        strings,
                        cx,
                    );
                    wrap.child(
                        div()
                            .absolute()
                            .bottom_full()
                            .when(is_rtl, |el| el.right_0())
                            .when(!is_rtl, |el| el.left_0())
                            .child(
                                deferred(
                                    anchored()
                                        .anchor(if is_rtl {
                                            Corner::BottomRight
                                        } else {
                                            Corner::BottomLeft
                                        })
                                        .snap_to_window_with_margin(px(8.))
                                        .child(help_panel),
                                )
                                .with_priority(25),
                            ),
                    )
                }),
        );

    let main_workspace = if app.active_page == AppPage::Downloads {
        let show_clipboard = should_show_clipboard_suggestion(
            app.clipboard_suggestion.as_deref(),
            &app.quick_url,
            app.dismissed_clipboard_url.as_deref(),
        );
        let section_count = filter_count(app.queue_filter, counts);

        let mut ws = div()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .bg(palette.bg)
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(render_quick_url_card(
                app, is_rtl, &palette, strings, window, cx,
            ));

        if show_clipboard && let Some(clip_url) = app.clipboard_suggestion.as_deref() {
            ws = ws.child(render_clipboard_suggestion_bar(
                clip_url, is_rtl, &palette, strings, cx,
            ));
        }

        if app.pending_recovery_count > 0 {
            ws = ws.child(render_recovery_banner(
                app.pending_recovery_count,
                is_rtl,
                &palette,
                strings,
                cx,
            ));
        }

        if app.downloads.is_empty() {
            ws = ws.child(render_modern_empty_state(is_rtl, &palette, strings));
        } else {
            ws = ws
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
                            .child(
                                rtl::text_dir(
                                    is_rtl,
                                    div()
                                        .text_lg()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(palette.text),
                                )
                                .child(filter_title(app.queue_filter, strings)),
                            )
                            .child(widgets::status_pill(
                                section_count.to_string(),
                                palette.pill_neutral_fg,
                                palette.pill_neutral_bg,
                            )),
                    )
                    .child(render_batch_actions_row(
                        &app.downloads,
                        is_rtl,
                        &palette,
                        strings,
                        cx,
                    )),
                )
                .child(
                    div()
                        .w_full()
                        .flex_1()
                        .min_h(px(0.))
                        .child(render_queue_section_with_details(
                            &app.downloads,
                            app.queue_filter,
                            &app.expanded_logs,
                            &app.thumbnail_cache_ui,
                            is_rtl,
                            palette,
                            strings,
                            cx,
                        )),
                );
        }

        ws
    } else {
        div()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .bg(palette.bg)
            .p_4()
            .child(render_active_non_downloads_page(
                app, is_rtl, palette, strings, window, cx,
            ))
    };

    rtl::row_dir(is_rtl, div().size_full().flex())
        .child(sidebar)
        .child(main_workspace)
}

fn render_classic_shell(
    app: &BearDlApp,
    counts: QueueCounts,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let mut shell = div()
        .size_full()
        .flex()
        .flex_col()
        .bg(palette.bg)
        .child(div().w_full().h(px(1.)).bg(palette.divider));

    if app.active_page == AppPage::Downloads {
        if app.downloads.is_empty() {
            let mut home_col = div()
                .w_full()
                .flex_1()
                .min_h(px(0.))
                .flex()
                .flex_col()
                .gap_3();

            if app.pending_recovery_count > 0 {
                home_col = home_col.child(
                    div().w_full().px_4().pt_4().child(render_recovery_banner(
                        app.pending_recovery_count,
                        is_rtl,
                        &palette,
                        strings,
                        cx,
                    )),
                );
            }

            home_col = home_col.child(
                rtl::align_start(
                    is_rtl,
                    div().w_full().flex_1().flex().flex_col(),
                )
                .child(render_classic_home_card(is_rtl, &palette, strings, cx)),
            );

            return shell.child(home_col);
        }

        let can_stop = counts.running > 0 || counts.queued > 0;
        let can_retry = counts.failed > 0;
        let add_hover = palette.accent_hover;
        let add_pressed = palette.accent_pressed;
        let ghost_hover = palette.subtle_hover;
        let overflow_open = app.open_dropdown == Some("classic-cmd-more");
        let viewport = window.viewport_size();

        let add_btn = div()
            .id("classic-toolbar-add")
            .min_h(px(34.))
            .px(px(14.))
            .py(px(6.))
            .rounded(px(6.))
            .bg(palette.accent)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(move |s| s.bg(add_hover))
            .active(move |s| s.bg(add_pressed))
            .on_click(cx.listener(|this, _, window, cx| {
                this.open_add_download_modal(None, window, cx);
            }))
            .child(
                rtl::row_dir(is_rtl, div().flex().items_center().gap_2())
                    .child(widgets::fluent_icon(
                        widgets::icons::ADD,
                        13.0,
                        rgb(0xffffff),
                    ))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xffffff))
                            .whitespace_nowrap()
                            .child(strings.action_add_short),
                    ),
            );

        let cmd_btn = |id: &'static str,
                       icon: &'static str,
                       label: &'static str,
                       enabled: bool,
                       on_click: Box<dyn Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App)>| {
            div()
                .id(id)
                .min_h(px(32.))
                .px(px(10.))
                .py(px(5.))
                .rounded(px(6.))
                .flex()
                .items_center()
                .when(enabled, |el| {
                    el.cursor_pointer()
                        .hover(move |s| s.bg(ghost_hover))
                        .on_click(move |ev, win, app| on_click(ev, win, app))
                })
                .when(!enabled, |el| el.opacity(0.45))
                .child(
                    rtl::row_dir(is_rtl, div().flex().items_center().gap_2())
                        .child(widgets::fluent_icon(icon, 13.0, palette.text))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(palette.text)
                                .whitespace_nowrap()
                                .child(label),
                        ),
                )
        };

        let overflow_menu = div()
            .relative()
            .child(widgets::icon_button_glyph(
                "classic-cmd-more",
                widgets::icons::MORE,
                14.0,
                &palette,
                true,
                cx.listener(|this, _, _, cx| {
                    this.toggle_dropdown("classic-cmd-more", cx);
                }),
            ))
            .when(overflow_open, |wrap| {
                let dismiss_backdrop = deferred(
                    anchored()
                        .position(point(px(0.), px(0.)))
                        .child(
                            div()
                                .id("classic-cmd-more-dismiss")
                                .w(viewport.width)
                                .h(viewport.height)
                                .occlude()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.close_dropdown(cx);
                                    }),
                                ),
                        ),
                )
                .with_priority(19);

                let panel = div()
                    .mt(px(4.))
                    .min_w(px(200.))
                    .p(px(4.))
                    .rounded(px(8.))
                    .bg(palette.popup_bg)
                    .border_1()
                    .border_color(palette.popup_border)
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(menu_dropdown_item(
                        "classic-overflow-clear-queued",
                        widgets::icons::DELETE,
                        strings.action_clear_queued,
                        None,
                        can_clear_queued(&app.downloads),
                        is_rtl,
                        &palette,
                        cx.listener(|this, _, _, cx| {
                            this.close_dropdown(cx);
                            this.clear_queued_downloads(cx);
                        }),
                    ))
                    .child(menu_dropdown_item(
                        "classic-overflow-clear-completed",
                        widgets::icons::DELETE,
                        strings.action_clear_completed,
                        None,
                        can_clear_completed(&app.downloads),
                        is_rtl,
                        &palette,
                        cx.listener(|this, _, _, cx| {
                            this.close_dropdown(cx);
                            this.clear_completed_downloads(cx);
                        }),
                    ));

                wrap.child(dismiss_backdrop).child(
                    div()
                        .absolute()
                        .top_full()
                        .when(is_rtl, |el| el.left_0())
                        .when(!is_rtl, |el| el.right_0())
                        .child(
                            deferred(
                                anchored()
                                    .anchor(if is_rtl {
                                        Corner::TopLeft
                                    } else {
                                        Corner::TopRight
                                    })
                                    .snap_to_window_with_margin(px(8.))
                                    .child(panel),
                            )
                            .with_priority(20),
                        ),
                )
            });

        let toolbar = rtl::row_dir(
            is_rtl,
            div()
                .w_full()
                .px_4()
                .py_2()
                .bg(palette.bg)
                .border_b_1()
                .border_color(palette.divider)
                .flex()
                .items_center()
                .justify_between()
                .gap_3(),
        )
        .child(add_btn)
        .child(
            rtl::row_dir(is_rtl, div().flex().items_center().gap_1())
                .child(cmd_btn(
                    "classic-cmd-stop-all",
                    widgets::icons::STOP,
                    strings.action_stop_all,
                    can_stop,
                    Box::new(cx.listener(|this, _, _, cx| {
                        this.stop_all_downloads(cx);
                    })),
                ))
                .child(cmd_btn(
                    "classic-cmd-retry-all",
                    widgets::icons::REFRESH,
                    strings.action_retry_all,
                    can_retry,
                    Box::new(cx.listener(|this, _, _, cx| {
                        this.retry_all_failed(cx);
                    })),
                ))
                .child(overflow_menu),
        );

        let nav_sidebar = div()
            .w(px(176.))
            .h_full()
            .flex_shrink_0()
            .bg(palette.bg)
            .px_2()
            .py_3()
            .flex()
            .flex_col()
            .gap_1()
            .child(sidebar_filter_row(
                "classic-nav-all",
                widgets::icons::ALL_APPS,
                strings.nav_all,
                counts.all,
                palette.accent_fg,
                palette.accent_subtle,
                app.queue_filter == QueueFilter::All,
                is_rtl,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.set_queue_filter(QueueFilter::All, cx);
                }),
            ))
            .child(sidebar_filter_row(
                "classic-nav-running",
                widgets::icons::PLAY,
                strings.nav_running,
                counts.running,
                palette.status_running_fg,
                palette.status_running_bg,
                matches!(app.queue_filter, QueueFilter::Running | QueueFilter::Active),
                is_rtl,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.set_queue_filter(QueueFilter::Running, cx);
                }),
            ))
            .child(sidebar_filter_row(
                "classic-nav-queued",
                widgets::icons::CLOCK,
                strings.nav_queued,
                counts.queued,
                palette.pill_neutral_fg,
                palette.pill_neutral_bg,
                app.queue_filter == QueueFilter::Queued,
                is_rtl,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.set_queue_filter(QueueFilter::Queued, cx);
                }),
            ))
            .child(sidebar_filter_row(
                "classic-nav-completed",
                widgets::icons::CHECKMARK,
                strings.nav_completed,
                counts.completed,
                palette.status_success_fg,
                palette.status_success_bg,
                app.queue_filter == QueueFilter::Completed,
                is_rtl,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.set_queue_filter(QueueFilter::Completed, cx);
                }),
            ))
            .child(sidebar_filter_row(
                "classic-nav-failed",
                widgets::icons::ERROR_BADGE,
                strings.nav_failed,
                counts.failed,
                palette.status_error_fg,
                palette.status_error_bg,
                app.queue_filter == QueueFilter::Failed,
                is_rtl,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.set_queue_filter(QueueFilter::Failed, cx);
                }),
            ));

        let mut content_col = div()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .p_4()
            .flex()
            .flex_col()
            .gap_3();

        if app.pending_recovery_count > 0 {
            content_col = content_col.child(render_recovery_banner(
                app.pending_recovery_count,
                is_rtl,
                &palette,
                strings,
                cx,
            ));
        }

        content_col = content_col.child(
            div()
                .w_full()
                .flex_1()
                .min_h(px(0.))
                .child(render_queue_section_with_details(
                    &app.downloads,
                    app.queue_filter,
                    &app.expanded_logs,
                    &app.thumbnail_cache_ui,
                    is_rtl,
                    palette,
                    strings,
                    cx,
                )),
        );

        let split_body = rtl::row_dir(
            is_rtl,
            div().w_full().flex_1().min_h(px(0.)).flex(),
        )
        .child(nav_sidebar)
        .child(content_col);

        shell = shell.child(toolbar).child(split_body);
    } else {
        shell = shell.child(
            div()
                .w_full()
                .flex_1()
                .min_h(px(0.))
                .p_4()
                .child(render_active_non_downloads_page(
                    app, is_rtl, palette, strings, window, cx,
                )),
        );
    }

    shell
}

fn menu_dropdown_item(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    shortcut: Option<&'static str>,
    enabled: bool,
    is_rtl: bool,
    palette: &ThemePalette,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let hover_bg = palette.subtle_hover;
    rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .px_2p5()
            .py(px(7.))
            .rounded(px(6.))
            .flex()
            .items_center()
            .justify_between()
            .gap_4(),
    )
    .id(id)
    .when(enabled, |el| {
        el.cursor_pointer()
            .hover(move |s| s.bg(hover_bg))
            .on_click(on_click)
    })
    .when(!enabled, |el| el.opacity(0.45))
    .child(
        rtl::row_dir(is_rtl, div().flex().items_center().gap_2p5())
            .child(widgets::fluent_icon(icon, 13.0, palette.muted))
            .child(
                rtl::text_dir(is_rtl, div().text_sm().text_color(palette.text).whitespace_nowrap())
                    .child(label),
            ),
    )
    .when_some(shortcut, |row, sc| {
        row.child(rtl::ltr_chip(sc, palette.muted).text_xs())
    })
}

fn render_classic_menu_panel(
    app: &BearDlApp,
    menu: ClassicMenuOpen,
    is_rtl: bool,
    palette: &ThemePalette,
    strings: &'static Strings,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let mut panel = div()
        .mt(px(4.))
        .min_w(px(230.))
        .p(px(4.))
        .rounded(px(8.))
        .bg(palette.popup_bg)
        .border_1()
        .border_color(palette.popup_border)
        .flex()
        .flex_col()
        .gap(px(2.))
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

    match menu {
        ClassicMenuOpen::None => {}
        ClassicMenuOpen::File => {
            panel = panel
                .child(menu_dropdown_item(
                    "menu-item-add",
                    widgets::icons::ADD,
                    strings.action_add_download,
                    Some("Ctrl+N"),
                    true,
                    is_rtl,
                    palette,
                    cx.listener(|this, _, window, cx| {
                        this.open_add_download_modal(None, window, cx);
                    }),
                ))
                .child(div().w_full().h(px(1.)).my(px(2.)).bg(palette.divider))
                .child(menu_dropdown_item(
                    "menu-item-quit",
                    widgets::icons::DISMISS,
                    strings.menu_quit,
                    Some("Ctrl+Q"),
                    true,
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_classic_menu(ClassicMenuOpen::None, cx);
                        this.bridge.shutdown();
                        cx.quit();
                    }),
                ));
        }
        ClassicMenuOpen::Edit => {
            panel = panel
                .child(menu_dropdown_item(
                    "menu-item-keyring",
                    widgets::icons::KEY,
                    strings.nav_keyring,
                    Some("Ctrl+K"),
                    true,
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.open_keyring_modal(cx);
                    }),
                ))
                .child(menu_dropdown_item(
                    "menu-item-settings",
                    widgets::icons::SETTINGS,
                    strings.nav_settings,
                    Some("Ctrl+I"),
                    true,
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_page(AppPage::Settings, cx);
                    }),
                ));
        }
        ClassicMenuOpen::View => {
            panel = panel
                .child(menu_dropdown_item(
                    "menu-item-downloads",
                    widgets::icons::DOWNLOAD,
                    strings.tab_downloads,
                    None,
                    true,
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_page(AppPage::Downloads, cx);
                    }),
                ))
                .child(menu_dropdown_item(
                    "menu-item-history",
                    widgets::icons::HISTORY,
                    strings.nav_history,
                    Some("Ctrl+H"),
                    true,
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.open_history_modal(cx);
                    }),
                ))
                .child(div().w_full().h(px(1.)).my(px(2.)).bg(palette.divider))
                .child(menu_dropdown_item(
                    "menu-item-layout",
                    widgets::icons::ALL_APPS,
                    strings.layout_modern,
                    None,
                    true,
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_classic_menu(ClassicMenuOpen::None, cx);
                        this.toggle_layout_mode(cx);
                    }),
                ));
        }
        ClassicMenuOpen::Downloads => {
            panel = panel
                .child(menu_dropdown_item(
                    "menu-item-stop-all",
                    widgets::icons::STOP,
                    strings.action_stop_all,
                    Some("Ctrl+Shift+S"),
                    can_stop_all(&app.downloads),
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_classic_menu(ClassicMenuOpen::None, cx);
                        this.stop_all_downloads(cx);
                    }),
                ))
                .child(menu_dropdown_item(
                    "menu-item-retry-all",
                    widgets::icons::REFRESH,
                    strings.action_retry_all,
                    Some("Ctrl+Shift+R"),
                    can_retry_all(&app.downloads),
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_classic_menu(ClassicMenuOpen::None, cx);
                        this.retry_all_failed(cx);
                    }),
                ))
                .child(div().w_full().h(px(1.)).my(px(2.)).bg(palette.divider))
                .child(menu_dropdown_item(
                    "menu-item-clear-queued",
                    widgets::icons::DELETE,
                    strings.action_clear_queued,
                    None,
                    can_clear_queued(&app.downloads),
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_classic_menu(ClassicMenuOpen::None, cx);
                        this.clear_queued_downloads(cx);
                    }),
                ))
                .child(menu_dropdown_item(
                    "menu-item-clear-completed",
                    widgets::icons::DELETE,
                    strings.action_clear_completed,
                    None,
                    can_clear_completed(&app.downloads),
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_classic_menu(ClassicMenuOpen::None, cx);
                        this.clear_completed_downloads(cx);
                    }),
                ));
        }
        ClassicMenuOpen::Help => {
            panel = panel
                .child(menu_dropdown_item(
                    "menu-item-check-updates",
                    widgets::icons::CLOUD_DOWNLOAD,
                    strings.check_for_updates,
                    None,
                    true,
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.open_about_modal(cx);
                        this.check_for_updates(cx);
                    }),
                ))
                .child(div().w_full().h(px(1.)).my(px(2.)).bg(palette.divider))
                .child(menu_dropdown_item(
                    "menu-item-github",
                    widgets::icons::CODE,
                    "GitHub",
                    None,
                    true,
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_classic_menu(ClassicMenuOpen::None, cx);
                        this.close_modern_help_menu(cx);
                        this.open_external_url("https://github.com/2-sa/BearDL");
                    }),
                ))
                .child(menu_dropdown_item(
                    "menu-item-report-bug",
                    widgets::icons::BUG,
                    strings.menu_report_bug,
                    Some("Ctrl+Shift+I"),
                    true,
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_classic_menu(ClassicMenuOpen::None, cx);
                        this.close_modern_help_menu(cx);
                        this.open_external_url("https://github.com/2-sa/BearDL/issues/new");
                    }),
                ))
                .child(menu_dropdown_item(
                    "menu-item-discussions",
                    widgets::icons::CHAT,
                    strings.menu_discussions,
                    None,
                    true,
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_classic_menu(ClassicMenuOpen::None, cx);
                        this.close_modern_help_menu(cx);
                        this.open_external_url("https://github.com/2-sa/BearDL/discussions");
                    }),
                ))
                .child(div().w_full().h(px(1.)).my(px(2.)).bg(palette.divider))
                .child(menu_dropdown_item(
                    "menu-item-about",
                    widgets::icons::INFO,
                    strings.nav_about,
                    Some("F1"),
                    true,
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.open_about_modal(cx);
                    }),
                ));
        }
    }

    panel
}

fn render_caption_buttons(
    is_rtl: bool,
    palette: &ThemePalette,
    window: &Window,
    #[allow(unused_variables)] cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let hover_bg = palette.subtle_hover;
    let is_maximized = window.is_maximized();
    let max_glyph = if is_maximized {
        widgets::icons::CHROME_RESTORE
    } else {
        widgets::icons::CHROME_MAXIMIZE
    };

    // On Windows, GPUI handles WindowControlArea::{Min, Max, Close} natively via
    // WM_NCHITTEST + WM_NCLBUTTONDOWN + WM_NCLBUTTONUP (including maximize/restore
    // toggle and Windows 11 Snap Layouts). Attaching `.on_click(...)` intercepts
    // WM_NCLBUTTONUP and calling `window.zoom_window()` only calls SW_MAXIMIZE.
    let min_btn = div()
        .id("caption-minimize")
        .w(px(46.))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .window_control_area(WindowControlArea::Min)
        .hover(move |s| s.bg(hover_bg))
        .child(widgets::fluent_icon(
            widgets::icons::CHROME_MINIMIZE,
            10.0,
            palette.text,
        ));
    #[cfg(not(target_os = "windows"))]
    let min_btn = min_btn.on_click(|_, window, _| {
        window.minimize_window();
    });

    let max_btn = div()
        .id("caption-maximize")
        .w(px(46.))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .window_control_area(WindowControlArea::Max)
        .hover(move |s| s.bg(hover_bg))
        .child(widgets::fluent_icon(max_glyph, 10.0, palette.text));
    #[cfg(not(target_os = "windows"))]
    let max_btn = max_btn.on_click(|_, window, _| {
        window.zoom_window();
    });

    let close_btn = div()
        .id("caption-close")
        .w(px(46.))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .window_control_area(WindowControlArea::Close)
        .text_color(palette.text)
        .hover(|s| s.bg(rgb(0xc42b1c)).text_color(rgb(0xffffff)))
        .child(
            div()
                .font_family(widgets::icons::FONT_FAMILY)
                .text_size(px(10.))
                .line_height(px(10.))
                .child(widgets::icons::CHROME_CLOSE),
        );
    #[cfg(not(target_os = "windows"))]
    let close_btn = close_btn.on_click(cx.listener(|this, _, _, cx| {
        this.bridge.shutdown();
        cx.quit();
    }));

    let on_left = caption_buttons_on_left(is_rtl);
    rtl::row_dir(on_left, div().h_full().flex().items_center().flex_shrink_0())
        .child(min_btn)
        .child(max_btn)
        .child(close_btn)
}

fn render_integrated_titlebar(
    app: &BearDlApp,
    is_rtl: bool,
    palette: &ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let hover_bg = palette.subtle_hover;
    let show_back = app.active_page == AppPage::Settings;
    let back_glyph = if is_rtl {
        widgets::icons::FORWARD
    } else {
        widgets::icons::BACK
    };

    let mut left_group = rtl::row_dir(
        is_rtl,
        div()
            .h_full()
            .px_2()
            .flex()
            .items_center()
            .gap_1()
            .flex_shrink_0(),
    );

    if show_back {
        left_group = left_group.child(
            div()
                .id("titlebar-back-btn")
                .w(px(36.))
                .h(px(32.))
                .rounded(px(6.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_page(AppPage::Downloads, cx);
                }))
                .child(widgets::fluent_icon(back_glyph, 13.0, palette.text)),
        );
    }

    left_group = left_group.child(
        rtl::row_dir(
            is_rtl,
            div()
                .h_full()
                .px_1p5()
                .flex()
                .items_center()
                .gap_2()
                .window_control_area(WindowControlArea::Drag),
        )
        .child(img(bear_logo_image()).w(px(18.)).h(px(18.)).rounded(px(4.)))
        .child(
            rtl::ltr_chip(strings.app_title, palette.text)
                .text_xs()
                .font_weight(FontWeight::MEDIUM),
        ),
    );

    if app.settings.layout_mode == LayoutMode::Classic {
        let menu_items: [(&'static str, &'static str, ClassicMenuOpen); 5] = [
            ("classic-menu-file", strings.menu_file, ClassicMenuOpen::File),
            ("classic-menu-edit", strings.menu_edit, ClassicMenuOpen::Edit),
            ("classic-menu-view", strings.menu_view, ClassicMenuOpen::View),
            (
                "classic-menu-downloads",
                strings.menu_downloads,
                ClassicMenuOpen::Downloads,
            ),
            ("classic-menu-help", strings.menu_help, ClassicMenuOpen::Help),
        ];

        let mut menu_row = rtl::row_dir(is_rtl, div().flex().items_center().gap(px(2.)));
        for (id, label, menu) in menu_items {
            let is_open = app.classic_menu == menu;
            let trigger = div()
                .id(id)
                .px_2p5()
                .py(px(5.))
                .rounded(px(5.))
                .text_sm()
                .font_weight(FontWeight::NORMAL)
                .cursor_pointer()
                .bg(if is_open {
                    palette.subtle_hover
                } else {
                    gpui::rgba(0x00000000)
                })
                .text_color(palette.text)
                .when(!is_open, |el| el.hover(move |s| s.bg(hover_bg)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let next = if this.classic_menu == menu {
                        ClassicMenuOpen::None
                    } else {
                        menu
                    };
                    this.set_classic_menu(next, cx);
                }))
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    if let Some(next) = next_menu_on_hover(this.classic_menu, menu, *hovered) {
                        this.set_classic_menu(next, cx);
                    }
                }))
                .child(label);

            let wrapped = div().relative().child(trigger).when(is_open, |wrap| {
                let panel = render_classic_menu_panel(app, menu, is_rtl, palette, strings, cx);
                wrap.child(
                    div()
                        .absolute()
                        .top_full()
                        .when(is_rtl, |el| el.right_0())
                        .when(!is_rtl, |el| el.left_0())
                        .child(
                            deferred(
                                anchored()
                                    .anchor(if is_rtl {
                                        Corner::TopRight
                                    } else {
                                        Corner::TopLeft
                                    })
                                    .snap_to_window_with_margin(px(8.))
                                    .child(panel),
                            )
                            .with_priority(25),
                        ),
                )
            });

            menu_row = menu_row.child(wrapped);
        }

        left_group = left_group.child(menu_row);
    }

    let drag_spacer = div()
        .flex_1()
        .h_full()
        .window_control_area(WindowControlArea::Drag);

    rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .h(px(44.))
            .flex_shrink_0()
            .bg(palette.bg)
            .flex()
            .items_center(),
    )
    .child(left_group)
    .child(drag_spacer)
    .child(render_caption_buttons(is_rtl, palette, window, cx))
}

fn render_duplicate_modal(
    prompt: &DuplicatePromptState,
    is_rtl: bool,
    palette: &ThemePalette,
    strings: &'static Strings,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let lang = if is_rtl {
        Language::Arabic
    } else {
        Language::English
    };
    let total_dupes = prompt.duplicates.len();

    let mut urls_col = div().w_full().flex().flex_col().gap_1();
    for dupe in prompt.duplicates.iter().take(5) {
        urls_col = urls_col.child(
            div()
                .w_full()
                .px_2p5()
                .py_1p5()
                .rounded(px(6.))
                .bg(palette.surface_alt)
                .border_1()
                .border_color(palette.border)
                .overflow_hidden()
                .whitespace_nowrap()
                .text_xs()
                .child(rtl::ltr_chip(dupe.url.clone(), palette.text)),
        );
    }
    if total_dupes > 5 {
        urls_col = urls_col.child(
            div()
                .text_xs()
                .text_color(palette.muted)
                .child(rtl::ltr_chip(format!("+ {}", total_dupes - 5), palette.muted)),
        );
    }

    let badge = widgets::status_pill(
        duplicates_count_label(lang, total_dupes),
        palette.status_warning_fg,
        palette.status_warning_bg,
    )
    .into_any_element();

    let body = rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_3())
        .child(
            rtl::text_dir(is_rtl, div().w_full().text_sm().text_color(palette.muted))
                .child(strings.duplicate_message),
        )
        .child(urls_col)
        .into_any_element();

    let footer = rtl::row_dir(
        is_rtl,
        div().w_full().flex().items_center().gap_2(),
    )
    .child(
        widgets::primary_button(
            "duplicate-confirm-btn",
            strings.action_download_anyway,
            palette,
            true,
            cx.listener(|this, _, _, cx| {
                this.confirm_duplicate_downloads(cx);
            }),
        )
        .flex_1(),
    )
    .child(
        widgets::secondary_button(
            "duplicate-cancel-btn",
            strings.action_cancel,
            palette,
            true,
            cx.listener(|this, _, _, cx| {
                this.cancel_duplicate_downloads(cx);
            }),
        )
        .flex_1(),
    )
    .into_any_element();

    let card = widgets::winui_dialog_shell(
        480.0,
        560.0,
        strings.duplicate_title,
        Some(badge),
        "duplicate-close-btn",
        is_rtl,
        palette,
        cx.listener(|this, _, _, cx| {
            this.cancel_duplicate_downloads(cx);
        }),
        body,
        Some(footer),
    );

    widgets::modal_backdrop(
        "duplicate-modal-backdrop",
        palette,
        card,
        cx.listener(|this, _, _, cx| {
            this.cancel_duplicate_downloads(cx);
        }),
    )
}

fn render_add_download_modal_overlay(
    app: &BearDlApp,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let dialog_card =
        render_add_download_dialog_card(app, is_rtl, palette, strings, window, cx);

    widgets::modal_backdrop(
        "add-download-modal-backdrop",
        &palette,
        dialog_card,
        cx.listener(|this, _, _, cx| {
            this.close_add_download_modal(cx);
        }),
    )
}

pub fn render_shell(
    app: &BearDlApp,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let is_rtl = app.settings.language == Language::Arabic;
    let strings = Strings::for_lang(app.settings.language);
    let palette = ThemePalette::resolve(app.settings.theme, window.appearance());
    let counts = compute_queue_counts(&app.downloads);

    let base_view = match app.settings.layout_mode {
        LayoutMode::Modern => {
            render_modern_shell(app, counts, is_rtl, palette, strings, window, cx).into_any_element()
        }
        LayoutMode::Classic => {
            render_classic_shell(app, counts, is_rtl, palette, strings, window, cx).into_any_element()
        }
    };

    // Keep `track_focus(&app.root_focus)` on the content container below the titlebar,
    // NOT on `app-shell-root`: GPUI's `track_focus` calls `window.prevent_default()` on
    // every bubbled MouseDown, which causes Windows `handle_nc_mouse_down_msg` to swallow
    // WM_NCLBUTTONDOWN / WM_NCLBUTTONDBLCLK and break titlebar dragging and caption buttons.
    let mut root = div()
        .id("app-shell-root")
        .size_full()
        .relative()
        .flex()
        .flex_col()
        .bg(palette.bg)
        .text_color(palette.text)
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            this.handle_global_key_down(event, window, cx);
        }))
        .child(render_integrated_titlebar(
            app, is_rtl, &palette, strings, window, cx,
        ))
        .child(
            div()
                .id("app-shell-content")
                .track_focus(&app.root_focus)
                .w_full()
                .flex_1()
                .min_h(px(0.))
                .child(base_view),
        );

    if app.settings.layout_mode == LayoutMode::Classic
        && app.classic_menu != ClassicMenuOpen::None
    {
        root = root.child(
            div()
                .id("classic-menu-backdrop")
                .absolute()
                .top(px(44.))
                .left_0()
                .right_0()
                .bottom_0()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.set_classic_menu(ClassicMenuOpen::None, cx);
                    }),
                ),
        );
    }

    if app.settings.layout_mode == LayoutMode::Modern && app.modern_help_menu_open {
        root = root.child(
            div()
                .id("modern-help-menu-backdrop")
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.close_modern_help_menu(cx);
                    }),
                ),
        );
    }

    if app.history_open {
        root = root.child(render_history_dialog(
            &app.history_view,
            is_rtl,
            palette,
            strings,
            window,
            cx,
        ));
    }

    if app.keyring_open {
        root = root.child(render_keyring_dialog(
            &app.keyring_view,
            is_rtl,
            palette,
            strings,
            window,
            cx,
        ));
    }

    if app.about_open {
        root = root.child(render_about_dialog(app, is_rtl, palette, strings, cx));
    }

    if app.add_download.is_open {
        root = root.child(render_add_download_modal_overlay(
            app, is_rtl, palette, strings, window, cx,
        ));
    }

    if let Some(prompt) = &app.duplicate_prompt {
        root = root.child(render_duplicate_modal(
            prompt, is_rtl, &palette, strings, cx,
        ));
    }

    if let Some(toast) = &app.toast {
        root = root.child(
            div()
                .absolute()
                .bottom_4()
                .left_4()
                .right_4()
                .flex()
                .justify_center()
                .child(
                    div()
                        .w_full()
                        .max_w(px(560.))
                        .child(widgets::toast_bar(
                            "shell-toast-dismiss",
                            toast.text.clone(),
                            !toast.is_success,
                            is_rtl,
                            &palette,
                            strings.dismiss,
                            cx.listener(|this, _, _, cx| {
                                this.dismiss_toast(cx);
                            }),
                        )),
                ),
        );
    }

    let _ = APP_VERSION;
    root
}

#[cfg(test)]
mod tests {
    use super::*;
    use beardl_core::models::{DownloadFailureReason, DownloadId, DownloadProgress, QualityPreset};

    fn make_item(id: u64, status: DownloadStatus) -> UiDownloadItem {
        UiDownloadItem {
            id: DownloadId(id),
            request: DownloadRequest::basic(
                format!("https://example.com/{id}"),
                format!("Item {id}"),
                PathBuf::from("C:/Downloads"),
                QualityPreset::BestVideo,
            ),
            status,
            progress: DownloadProgress::default(),
        }
    }

    #[test]
    fn queue_counts_and_batch_action_predicates_match_statuses() {
        let empty: Vec<UiDownloadItem> = Vec::new();
        assert_eq!(compute_queue_counts(&empty), QueueCounts::default());
        assert!(!can_stop_all(&empty));
        assert!(!can_retry_all(&empty));
        assert!(!can_clear_queued(&empty));
        assert!(!can_clear_completed(&empty));

        let items = vec![
            make_item(1, DownloadStatus::Queued),
            make_item(2, DownloadStatus::Running),
            make_item(3, DownloadStatus::Paused),
            make_item(4, DownloadStatus::PostProcessing),
            make_item(5, DownloadStatus::Completed { output_path: None }),
            make_item(6, DownloadStatus::Cancelled),
            make_item(
                7,
                DownloadStatus::Failed {
                    reason: DownloadFailureReason::StartFailed("err".into()),
                    message: "err".into(),
                },
            ),
        ];

        let counts = compute_queue_counts(&items);
        assert_eq!(
            counts,
            QueueCounts {
                all: 7,
                running: 3,
                queued: 1,
                completed: 1,
                failed: 2,
            }
        );
        assert!(can_stop_all(&items));
        assert!(can_retry_all(&items));
        assert!(can_clear_queued(&items));
        assert!(can_clear_completed(&items));
    }

    #[test]
    fn clipboard_suggestion_filters_invalid_duplicate_and_dismissed_urls() {
        assert_eq!(
            extract_clipboard_http_url(Some("شاهد الرابط https://youtu.be/abc123")),
            Some("https://youtu.be/abc123".to_string())
        );
        assert_eq!(extract_clipboard_http_url(Some("plain text only")), None);
        assert_eq!(extract_clipboard_http_url(Some("ftp://example.com/a")), None);

        let url = Some("https://youtu.be/abc123");
        assert!(should_show_clipboard_suggestion(url, "", None));
        assert!(!should_show_clipboard_suggestion(
            url,
            "https://youtu.be/abc123",
            None
        ));
        assert!(!should_show_clipboard_suggestion(
            url,
            "",
            Some("https://youtu.be/abc123")
        ));
        assert!(should_show_clipboard_suggestion(
            Some("https://youtu.be/xyz"),
            "",
            Some("https://youtu.be/abc123")
        ));
    }

    #[test]
    fn caption_buttons_on_left_matches_rtl_and_ltr() {
        assert!(caption_buttons_on_left(true));
        assert!(!caption_buttons_on_left(false));
    }

    #[test]
    fn menu_bar_hover_switches_only_when_a_menu_is_already_open() {
        assert_eq!(
            next_menu_on_hover(ClassicMenuOpen::None, ClassicMenuOpen::File, true),
            None
        );
        assert_eq!(
            next_menu_on_hover(ClassicMenuOpen::File, ClassicMenuOpen::Edit, true),
            Some(ClassicMenuOpen::Edit)
        );
        assert_eq!(
            next_menu_on_hover(ClassicMenuOpen::File, ClassicMenuOpen::File, true),
            None
        );
        assert_eq!(
            next_menu_on_hover(ClassicMenuOpen::File, ClassicMenuOpen::Edit, false),
            None
        );
    }
}
