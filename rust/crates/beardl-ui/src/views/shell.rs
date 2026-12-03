use crate::app::{APP_VERSION, BearDlApp};
use crate::assets::bear_logo_image;
use crate::i18n::{Strings, duplicates_count_label, queued_count_label};
use crate::input::{TextKeyAction, apply_text_keystroke};
use crate::rtl;
use crate::theme::ThemePalette;
use crate::views::about::render_about_view;
use crate::views::add_download::render_add_download;
use crate::views::history::render_history_view;
use crate::views::keyring::render_keyring_view;
use crate::views::queue_list::{QueueFilter, UiDownloadItem, render_queue_section_with_details};
use crate::views::settings::render_settings_view;
use crate::widgets;
use beardl_core::duplicates::DuplicateDownload;
use beardl_core::models::{
    DownloadRequest, DownloadStatus, Language, LayoutMode, ThemeMode,
};
use beardl_core::url_extract::extract_http_url;
use gpui::{
    AnyElement, Context, CursorStyle, FontWeight, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, StatefulInteractiveElement, Styled, Window, div, img,
    prelude::FluentBuilder, px, rgb,
};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppPage {
    Downloads,
    History,
    Keyring,
    Settings,
    About,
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

fn theme_label(mode: ThemeMode, strings: &'static Strings) -> &'static str {
    match mode {
        ThemeMode::System => strings.theme_system,
        ThemeMode::Light => strings.theme_light,
        ThemeMode::Dark => strings.theme_dark,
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

fn sidebar_filter_row(
    id: &'static str,
    label: &'static str,
    count: usize,
    active: bool,
    is_rtl: bool,
    palette: &ThemePalette,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let hover_bg = palette.subtle_hover;
    let badge_bg = if active {
        palette.accent
    } else {
        palette.pill_neutral_bg
    };
    let badge_fg = if active {
        rgb(0xffffff)
    } else {
        palette.pill_neutral_fg
    };

    rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .px(px(10.))
            .py(px(7.))
            .rounded(px(8.))
            .border_1()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .bg(if active {
                palette.accent_subtle
            } else {
                gpui::rgba(0x00000000)
            })
            .border_color(if active {
                palette.accent_subtle_border
            } else {
                gpui::rgba(0x00000000)
            }),
    )
    .id(id)
    .cursor_pointer()
    .when(!active, |el| el.hover(move |s| s.bg(hover_bg)))
    .on_click(on_click)
    .child(
        rtl::text_dir(
            is_rtl,
            div()
                .flex_1()
                .min_w(px(0.))
                .text_sm()
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(if active {
                    palette.accent_fg
                } else {
                    palette.text
                }),
        )
        .child(label),
    )
    .child(
        div()
            .px(px(7.))
            .py(px(1.))
            .rounded_full()
            .bg(badge_bg)
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .child(rtl::ltr_chip(count.to_string(), badge_fg)),
    )
}

fn sidebar_nav_row(
    id: &'static str,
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
            .px(px(10.))
            .py(px(7.))
            .rounded(px(8.))
            .border_1()
            .flex()
            .items_center()
            .bg(if active {
                palette.accent_subtle
            } else {
                gpui::rgba(0x00000000)
            })
            .border_color(if active {
                palette.accent_subtle_border
            } else {
                gpui::rgba(0x00000000)
            }),
    )
    .id(id)
    .cursor_pointer()
    .when(!active, |el| el.hover(move |s| s.bg(hover_bg)))
    .on_click(on_click)
    .child(
        rtl::text_dir(
            is_rtl,
            div()
                .w_full()
                .text_sm()
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(if active {
                    palette.accent_fg
                } else {
                    palette.text
                }),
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
        .px_3()
        .py_1p5()
        .rounded(px(8.))
        .bg(palette.input_bg)
        .border_1()
        .border_color(if is_focused {
            palette.accent
        } else {
            palette.border
        })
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
        .child(if app.quick_url.is_empty() {
            rtl::text_dir(
                is_rtl,
                div()
                    .w_full()
                    .text_sm()
                    .text_color(palette.muted)
                    .overflow_hidden()
                    .whitespace_nowrap(),
            )
            .child(strings.quick_url_placeholder)
            .into_any_element()
        } else {
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_sm()
                .text_color(palette.text)
                .child(app.quick_url.clone())
                .into_any_element()
        });

    rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .p_2()
            .rounded(px(12.))
            .bg(palette.card_bg)
            .border_1()
            .border_color(palette.border),
    )
    .child(url_input)
    .when(!app.quick_url.is_empty(), |row| {
        row.child(widgets::icon_button(
            "quick-url-clear-btn",
            "×",
            palette,
            true,
            cx.listener(|this, _, _, cx| {
                this.quick_clear(cx);
            }),
        ))
    })
    .child(widgets::secondary_button(
        "quick-url-paste-btn",
        strings.action_paste,
        palette,
        true,
        cx.listener(|this, _, window, cx| {
            this.quick_paste(cx);
            window.focus(&this.quick_url_focus);
        }),
    ))
    .child(widgets::secondary_button(
        "quick-url-customize-btn",
        strings.action_customize,
        palette,
        has_text,
        cx.listener(|this, _, window, cx| {
            this.quick_customize(window, cx);
        }),
    ))
    .child(widgets::primary_button(
        "quick-url-download-btn",
        strings.action_download,
        palette,
        has_text,
        cx.listener(|this, _, _, cx| {
            this.quick_download(cx);
        }),
    ))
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
            .child(widgets::primary_button(
                "clipboard-use-btn",
                strings.action_use_url,
                palette,
                true,
                cx.listener(|this, _, window, cx| {
                    this.use_clipboard_suggestion(cx);
                    window.focus(&this.quick_url_focus);
                }),
            ))
            .child(widgets::icon_button(
                "clipboard-dismiss-btn",
                "×",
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
    rtl::row_dir(is_rtl, div().flex().flex_wrap().items_center().gap_1p5())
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
    let hint_tile = |badge: &'static str, text: &'static str| {
        rtl::align_start(
            is_rtl,
            div()
                .flex_1()
                .min_w(px(140.))
                .p_3()
                .rounded(px(10.))
                .bg(palette.surface_alt)
                .border_1()
                .border_color(palette.border)
                .flex()
                .flex_col()
                .gap_1(),
        )
        .child(
            div()
                .px_2()
                .py(px(2.))
                .rounded(px(6.))
                .bg(palette.pill_neutral_bg)
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .child(rtl::ltr_chip(badge, palette.accent_fg)),
        )
        .child(
            rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(palette.muted)).child(text),
        )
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
                .max_w(px(560.))
                .p_6()
                .rounded(px(16.))
                .bg(palette.card_bg)
                .border_1()
                .border_color(palette.border)
                .flex()
                .flex_col()
                .items_center()
                .gap_4()
                .child(img(bear_logo_image()).w(px(64.)).h(px(64.)).rounded(px(14.)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .text_lg()
                                .font_weight(FontWeight::BOLD)
                                .text_color(palette.text)
                                .child(strings.empty_downloads_title),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(palette.muted)
                                .child(strings.empty_downloads_subtitle),
                        ),
                )
                .child(
                    rtl::row_dir(
                        is_rtl,
                        div().w_full().flex().flex_wrap().gap_2(),
                    )
                    .child(hint_tile("Ctrl+V", strings.hint_paste_shortcut))
                    .child(hint_tile(".txt", strings.hint_batch_file))
                    .child(hint_tile("Enter", strings.hint_enter_submit)),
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
                      label: &'static str,
                      on_click: Box<dyn Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App)>| {
        let hover_bg = palette.subtle_hover;
        rtl::row_dir(
            is_rtl,
            div()
                .px_3()
                .py_2()
                .rounded(px(8.))
                .bg(palette.surface_alt)
                .border_1()
                .border_color(palette.border)
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(palette.accent_fg),
        )
        .id(id)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(move |ev, win, app| on_click(ev, win, app))
        .child(label)
    };

    rtl::align_start(
        is_rtl,
        div()
            .w_full()
            .max_w(px(620.))
            .p_6()
            .rounded(px(14.))
            .bg(palette.card_bg)
            .border_1()
            .border_color(palette.border)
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
                .text_xl()
                .font_weight(FontWeight::BOLD)
                .text_color(palette.text),
        )
        .child(strings.empty_downloads_title),
    )
    .child(
        rtl::text_dir(is_rtl, div().w_full().text_sm().text_color(palette.muted))
            .child(strings.empty_downloads_subtitle),
    )
    .child(
        rtl::align_start(is_rtl, div().pt_2().flex().flex_col().gap_2())
            .child(quick_link(
                "classic-home-add",
                strings.action_add_download,
                Box::new(cx.listener(|this, _, window, cx| {
                    this.open_add_download_modal(None, window, cx);
                })),
            ))
            .child(quick_link(
                "classic-home-keyring",
                strings.nav_keyring,
                Box::new(cx.listener(|this, _, _, cx| {
                    this.set_page(AppPage::Keyring, cx);
                })),
            ))
            .child(quick_link(
                "classic-home-settings",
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
        AppPage::History => {
            render_history_view(&app.history_view, is_rtl, palette, strings, window, cx)
                .into_any_element()
        }
        AppPage::Keyring => {
            render_keyring_view(&app.keyring_view, is_rtl, palette, strings, window, cx)
                .into_any_element()
        }
        AppPage::Settings => {
            render_settings_view(&app.settings_view, is_rtl, palette, strings, window, cx)
                .into_any_element()
        }
        AppPage::About => {
            render_about_view(&app.about_view, is_rtl, palette, strings, cx).into_any_element()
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
    let sidebar_base = div()
        .w(px(210.))
        .h_full()
        .flex_shrink_0()
        .bg(palette.sidebar_bg)
        .border_color(palette.border)
        .p_3()
        .flex()
        .flex_col()
        .gap_2();
    let sidebar = if is_rtl {
        sidebar_base.border_l_1()
    } else {
        sidebar_base.border_r_1()
    };

    let brand_row = rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .px_1()
            .pb_2()
            .flex()
            .items_center()
            .justify_between()
            .gap_2(),
    )
    .child(
        rtl::row_dir(is_rtl, div().flex().items_center().gap_2())
            .child(img(bear_logo_image()).w(px(28.)).h(px(28.)).rounded(px(6.)))
            .child(
                rtl::ltr_chip(strings.app_title, palette.text)
                    .text_base()
                    .font_weight(FontWeight::BOLD),
            ),
    )
    .child(
        div()
            .px(px(6.))
            .py(px(2.))
            .rounded_full()
            .bg(palette.pill_neutral_bg)
            .text_xs()
            .child(rtl::ltr_chip("2026.5", palette.muted)),
    );

    let on_downloads = app.active_page == AppPage::Downloads;
    let sidebar = sidebar
        .child(brand_row)
        .child(
            widgets::primary_button(
                "sidebar-add-download",
                format!("+ {}", strings.action_add_download),
                &palette,
                true,
                cx.listener(|this, _, window, cx| {
                    this.open_add_download_modal(None, window, cx);
                }),
            )
            .w_full(),
        )
        .child(div().h(px(4.)))
        .child(sidebar_filter_row(
            "nav-filter-all",
            strings.nav_all,
            counts.all,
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
            strings.nav_running,
            counts.running,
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
            strings.nav_queued,
            counts.queued,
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
            strings.nav_completed,
            counts.completed,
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
            strings.nav_failed,
            counts.failed,
            on_downloads && app.queue_filter == QueueFilter::Failed,
            is_rtl,
            &palette,
            cx.listener(|this, _, _, cx| {
                this.set_page(AppPage::Downloads, cx);
                this.set_queue_filter(QueueFilter::Failed, cx);
            }),
        ))
        .child(div().flex_1())
        .child(div().w_full().h(px(1.)).bg(palette.border))
        .child(sidebar_nav_row(
            "nav-save-folder",
            strings.nav_save_folder,
            false,
            is_rtl,
            &palette,
            cx.listener(|this, _, _, _| {
                this.open_settings_download_folder();
            }),
        ))
        .child(sidebar_nav_row(
            "nav-history",
            strings.nav_history,
            app.active_page == AppPage::History,
            is_rtl,
            &palette,
            cx.listener(|this, _, _, cx| {
                this.set_page(AppPage::History, cx);
            }),
        ))
        .child(sidebar_nav_row(
            "nav-keyring",
            strings.nav_keyring,
            app.active_page == AppPage::Keyring,
            is_rtl,
            &palette,
            cx.listener(|this, _, _, cx| {
                this.set_page(AppPage::Keyring, cx);
            }),
        ))
        .child(sidebar_nav_row(
            "nav-settings",
            strings.nav_settings,
            app.active_page == AppPage::Settings,
            is_rtl,
            &palette,
            cx.listener(|this, _, _, cx| {
                this.set_page(AppPage::Settings, cx);
            }),
        ))
        .child(sidebar_nav_row(
            "nav-about",
            strings.nav_about,
            app.active_page == AppPage::About,
            is_rtl,
            &palette,
            cx.listener(|this, _, _, cx| {
                this.set_page(AppPage::About, cx);
            }),
        ))
        .child(
            rtl::row_dir(
                is_rtl,
                div().w_full().pt_1().flex().flex_wrap().items_center().gap_1p5(),
            )
            .child(widgets::chip_button(
                "sidebar-theme-btn",
                theme_label(app.settings.theme, strings),
                false,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.cycle_theme(cx);
                }),
            ))
            .child(widgets::chip_button(
                "sidebar-lang-btn",
                strings.toggle_language_label,
                false,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.toggle_language(cx);
                }),
            ))
            .child(widgets::chip_button(
                "sidebar-layout-btn",
                strings.layout_classic,
                false,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.toggle_layout_mode(cx);
                }),
            )),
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

        ws = ws.child(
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
        );

        if app.downloads.is_empty() {
            ws = ws.child(render_modern_empty_state(is_rtl, &palette, strings));
        } else {
            ws = ws.child(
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
    let menu_trigger = |id: &'static str,
                        label: &'static str,
                        menu: ClassicMenuOpen,
                        active_menu: ClassicMenuOpen| {
        let is_open = active_menu == menu;
        let hover_bg = palette.subtle_hover;
        div()
            .id(id)
            .px_2p5()
            .py_1()
            .rounded(px(6.))
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .bg(if is_open {
                palette.accent_subtle
            } else {
                gpui::rgba(0x00000000)
            })
            .text_color(if is_open {
                palette.accent_fg
            } else {
                palette.text
            })
            .when(!is_open, |el| el.hover(move |s| s.bg(hover_bg)))
            .on_click(cx.listener(move |this, _, _, cx| {
                let next = if this.classic_menu == menu {
                    ClassicMenuOpen::None
                } else {
                    menu
                };
                this.set_classic_menu(next, cx);
            }))
            .child(label)
    };

    let header_bar = rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .px_4()
            .py_2()
            .bg(palette.sidebar_bg)
            .border_b_1()
            .border_color(palette.border)
            .flex()
            .items_center()
            .justify_between()
            .gap_3(),
    )
    .child(
        rtl::row_dir(is_rtl, div().flex().items_center().gap_2())
            .child(img(bear_logo_image()).w(px(22.)).h(px(22.)).rounded(px(5.)))
            .child(
                rtl::ltr_chip(strings.app_title, palette.text)
                    .text_sm()
                    .font_weight(FontWeight::BOLD),
            )
            .child(menu_trigger(
                "classic-menu-file",
                strings.menu_file,
                ClassicMenuOpen::File,
                app.classic_menu,
            ))
            .child(menu_trigger(
                "classic-menu-edit",
                strings.menu_edit,
                ClassicMenuOpen::Edit,
                app.classic_menu,
            ))
            .child(menu_trigger(
                "classic-menu-view",
                strings.menu_view,
                ClassicMenuOpen::View,
                app.classic_menu,
            ))
            .child(menu_trigger(
                "classic-menu-downloads",
                strings.menu_downloads,
                ClassicMenuOpen::Downloads,
                app.classic_menu,
            ))
            .child(menu_trigger(
                "classic-menu-help",
                strings.menu_help,
                ClassicMenuOpen::Help,
                app.classic_menu,
            )),
    )
    .child(
        rtl::row_dir(is_rtl, div().flex().items_center().gap_1p5())
            .child(widgets::chip_button(
                "classic-layout-btn",
                strings.layout_modern,
                false,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.toggle_layout_mode(cx);
                }),
            ))
            .child(widgets::chip_button(
                "classic-theme-btn",
                theme_label(app.settings.theme, strings),
                false,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.cycle_theme(cx);
                }),
            ))
            .child(widgets::chip_button(
                "classic-lang-btn",
                strings.toggle_language_label,
                false,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.toggle_language(cx);
                }),
            )),
    );

    let mut shell = div().size_full().flex().flex_col().child(header_bar);

    if app.active_page == AppPage::Downloads {
        let classic_filters = [
            (QueueFilter::All, "classic-filter-all", strings.nav_all, counts.all),
            (
                QueueFilter::Running,
                "classic-filter-running",
                strings.nav_running,
                counts.running,
            ),
            (
                QueueFilter::Queued,
                "classic-filter-queued",
                strings.nav_queued,
                counts.queued,
            ),
            (
                QueueFilter::Completed,
                "classic-filter-completed",
                strings.nav_completed,
                counts.completed,
            ),
            (
                QueueFilter::Failed,
                "classic-filter-failed",
                strings.nav_failed,
                counts.failed,
            ),
        ];

        let mut filter_row = rtl::row_dir(is_rtl, div().flex().flex_wrap().items_center().gap_1p5());
        for (filter, id, label, count) in classic_filters {
            let active = app.queue_filter == filter
                || (filter == QueueFilter::Running && app.queue_filter == QueueFilter::Active);
            let hover_bg = palette.subtle_hover;
            let text_color = if active { palette.accent_fg } else { palette.text };
            let count_color = if active { palette.accent_fg } else { palette.muted };
            filter_row = filter_row.child(
                div()
                    .id(id)
                    .px(px(12.))
                    .py(px(6.))
                    .rounded(px(8.))
                    .border_1()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .bg(if active {
                        palette.accent_subtle
                    } else {
                        palette.surface_alt
                    })
                    .border_color(if active {
                        palette.accent_subtle_border
                    } else {
                        palette.border
                    })
                    .when(!active, |el| el.hover(move |s| s.bg(hover_bg)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_queue_filter(filter, cx);
                    }))
                    .child(
                        rtl::row_dir(
                            is_rtl,
                            div().flex().items_center().gap_1().text_color(text_color),
                        )
                        .child(label)
                        .child(rtl::ltr_chip(format!("({count})"), count_color)),
                    ),
            );
        }

        let toolbar = rtl::row_dir(
            is_rtl,
            div()
                .w_full()
                .px_4()
                .py_2()
                .bg(palette.card_bg)
                .border_b_1()
                .border_color(palette.border)
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2(),
        )
        .child(
            rtl::row_dir(is_rtl, div().flex().flex_wrap().items_center().gap_2())
                .child(widgets::primary_button(
                    "classic-toolbar-add",
                    strings.action_add_download,
                    &palette,
                    true,
                    cx.listener(|this, _, window, cx| {
                        this.open_add_download_modal(None, window, cx);
                    }),
                ))
                .child(render_batch_actions_row(
                    &app.downloads,
                    is_rtl,
                    &palette,
                    strings,
                    cx,
                )),
        )
        .child(filter_row);

        shell = shell.child(toolbar);

        let mut body = div()
            .w_full()
            .flex_1()
            .min_h(px(0.))
            .p_4()
            .flex()
            .flex_col()
            .gap_3();

        if app.pending_recovery_count > 0 {
            body = body.child(render_recovery_banner(
                app.pending_recovery_count,
                is_rtl,
                &palette,
                strings,
                cx,
            ));
        }

        if app.downloads.is_empty() {
            body = body.child(
                div()
                    .w_full()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(render_classic_home_card(is_rtl, &palette, strings, cx)),
            );
        } else {
            body = body.child(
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

        shell = shell.child(body);
    } else {
        let mut sub_bar = rtl::row_dir(
            is_rtl,
            div()
                .w_full()
                .px_4()
                .py_2()
                .bg(palette.card_bg)
                .border_b_1()
                .border_color(palette.border)
                .flex()
                .items_center()
                .gap_2(),
        );
        sub_bar = sub_bar.child(widgets::secondary_button(
            "classic-back-downloads",
            strings.tab_downloads,
            &palette,
            true,
            cx.listener(|this, _, _, cx| {
                this.set_page(AppPage::Downloads, cx);
            }),
        ));

        shell = shell.child(sub_bar).child(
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
            .px_3()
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
        rtl::text_dir(is_rtl, div().text_sm().text_color(palette.text)).child(label),
    )
    .when_some(shortcut, |row, sc| {
        row.child(rtl::ltr_chip(sc, palette.muted).text_xs())
    })
}

fn render_classic_menu_overlay(
    app: &BearDlApp,
    is_rtl: bool,
    palette: &ThemePalette,
    strings: &'static Strings,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let mut panel = div()
        .w(px(230.))
        .p_1p5()
        .rounded(px(10.))
        .bg(palette.elevated_bg)
        .border_1()
        .border_color(palette.border)
        .flex()
        .flex_col()
        .gap(px(2.))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

    match app.classic_menu {
        ClassicMenuOpen::None => {}
        ClassicMenuOpen::File => {
            panel = panel
                .child(menu_dropdown_item(
                    "menu-item-add",
                    strings.action_add_download,
                    Some("Ctrl+N"),
                    true,
                    is_rtl,
                    palette,
                    cx.listener(|this, _, window, cx| {
                        this.open_add_download_modal(None, window, cx);
                    }),
                ))
                .child(div().w_full().h(px(1.)).bg(palette.border))
                .child(menu_dropdown_item(
                    "menu-item-quit",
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
                    strings.nav_keyring,
                    Some("Ctrl+K"),
                    true,
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_page(AppPage::Keyring, cx);
                    }),
                ))
                .child(menu_dropdown_item(
                    "menu-item-settings",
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
                    strings.nav_history,
                    Some("Ctrl+H"),
                    true,
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_page(AppPage::History, cx);
                    }),
                ))
                .child(div().w_full().h(px(1.)).bg(palette.border))
                .child(menu_dropdown_item(
                    "menu-item-layout",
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
                .child(div().w_full().h(px(1.)).bg(palette.border))
                .child(menu_dropdown_item(
                    "menu-item-clear-queued",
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
                    strings.check_for_updates,
                    None,
                    true,
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_page(AppPage::About, cx);
                        this.check_for_updates(cx);
                    }),
                ))
                .child(menu_dropdown_item(
                    "menu-item-github",
                    "GitHub",
                    None,
                    true,
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_classic_menu(ClassicMenuOpen::None, cx);
                        this.open_external_url("https://github.com/2-sa/BearDL");
                    }),
                ))
                .child(div().w_full().h(px(1.)).bg(palette.border))
                .child(menu_dropdown_item(
                    "menu-item-about",
                    strings.nav_about,
                    Some("F1"),
                    true,
                    is_rtl,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_page(AppPage::About, cx);
                    }),
                ));
        }
    }

    let positioned = div().absolute().top(px(48.));
    let positioned = if is_rtl {
        positioned.right(px(16.))
    } else {
        positioned.left(px(16.))
    };

    div()
        .id("classic-menu-backdrop")
        .absolute()
        .inset_0()
        .occlude()
        .on_click(cx.listener(|this, _, _, cx| {
            this.set_classic_menu(ClassicMenuOpen::None, cx);
        }))
        .child(positioned.child(panel))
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

    let card = rtl::align_start(
        is_rtl,
        div()
            .w(px(500.))
            .max_w(px(560.))
            .p_5()
            .rounded(px(14.))
            .bg(palette.elevated_bg)
            .border_1()
            .border_color(palette.border)
            .flex()
            .flex_col()
            .gap_3(),
    )
    .child(
        rtl::row_dir(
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
                    .text_base()
                    .font_weight(FontWeight::BOLD)
                    .text_color(palette.text),
            )
            .child(strings.duplicate_title),
        )
        .child(widgets::status_pill(
            duplicates_count_label(lang, total_dupes),
            palette.status_warning_fg,
            palette.status_warning_bg,
        )),
    )
    .child(
        rtl::text_dir(is_rtl, div().w_full().text_sm().text_color(palette.muted))
            .child(strings.duplicate_message),
    )
    .child(urls_col)
    .child(
        rtl::row_dir(
            is_rtl,
            div()
                .w_full()
                .pt_2()
                .flex()
                .items_center()
                .justify_end()
                .gap_2(),
        )
        .child(widgets::secondary_button(
            "duplicate-cancel-btn",
            strings.action_cancel,
            palette,
            true,
            cx.listener(|this, _, _, cx| {
                this.cancel_duplicate_downloads(cx);
            }),
        ))
        .child(widgets::primary_button(
            "duplicate-confirm-btn",
            strings.action_download_anyway,
            palette,
            true,
            cx.listener(|this, _, _, cx| {
                this.confirm_duplicate_downloads(cx);
            }),
        )),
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
    let header = rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap_3(),
    )
    .child(
        rtl::text_dir(
            is_rtl,
            div()
                .text_base()
                .font_weight(FontWeight::BOLD)
                .text_color(palette.text),
        )
        .child(strings.modal_add_download_title),
    )
    .child(widgets::icon_button(
        "add-download-modal-close",
        "×",
        &palette,
        true,
        cx.listener(|this, _, _, cx| {
            this.close_add_download_modal(cx);
        }),
    ));

    let modal_card = div()
        .id("add-download-modal-card")
        .w(px(680.))
        .max_w_full()
        .max_h(px(640.))
        .p_5()
        .rounded(px(14.))
        .bg(palette.elevated_bg)
        .border_1()
        .border_color(palette.border)
        .flex()
        .flex_col()
        .gap_3()
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(header)
        .child(
            div()
                .id("add-download-modal-scroll")
                .w_full()
                .flex_1()
                .min_h(px(0.))
                .overflow_y_scroll()
                .child(render_add_download(
                    &app.add_download,
                    &app.settings,
                    is_rtl,
                    palette,
                    strings,
                    window,
                    cx,
                )),
        );

    widgets::modal_backdrop(
        "add-download-modal-backdrop",
        &palette,
        modal_card,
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

    let mut root = div()
        .id("app-shell-root")
        .track_focus(&app.root_focus)
        .size_full()
        .relative()
        .bg(palette.bg)
        .text_color(palette.text)
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            this.handle_global_key_down(event, window, cx);
        }))
        .child(base_view);

    if app.settings.layout_mode == LayoutMode::Classic
        && app.classic_menu != ClassicMenuOpen::None
    {
        root = root.child(render_classic_menu_overlay(
            app, is_rtl, &palette, strings, cx,
        ));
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
}
