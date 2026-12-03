use crate::app::BearDlApp;
use crate::i18n::{Strings, history_count_label};
use crate::input::{TextKeyAction, apply_text_keystroke};
use crate::rtl;
use crate::theme::ThemePalette;
use crate::widgets;
use beardl_core::history::{HistoricDownload, HistorySort};
use beardl_core::models::Language;
use gpui::{
    Context, CursorStyle, FocusHandle, FontWeight, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};

pub struct HistoryViewState {
    pub search: String,
    pub sort: HistorySort,
    pub items: Vec<HistoricDownload>,
    pub confirm_clear: bool,
    pub focus: FocusHandle,
}

impl HistoryViewState {
    pub fn new(sort_newest: bool, cx: &mut Context<BearDlApp>) -> Self {
        Self {
            search: String::new(),
            sort: if sort_newest {
                HistorySort::Newest
            } else {
                HistorySort::Oldest
            },
            items: Vec::new(),
            confirm_clear: false,
            focus: cx.focus_handle(),
        }
    }
}

pub fn render_history_view(
    state: &HistoryViewState,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let lang = if is_rtl {
        Language::Arabic
    } else {
        Language::English
    };
    let is_focused = state.focus.is_focused(window);

    let search_box = div()
        .id("history-search-input")
        .track_focus(&state.focus)
        .flex_1()
        .min_w(px(0.))
        .px_3()
        .py_2()
        .rounded(px(8.))
        .bg(palette.input_bg)
        .border_1()
        .border_color(if is_focused {
            palette.accent
        } else {
            palette.border
        })
        .cursor(CursorStyle::IBeam)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, window, cx| {
                window.focus(&this.history_view.focus);
                cx.notify();
            }),
        )
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
            let ks = &event.keystroke;
            let pasted = if ((ks.modifiers.control && !ks.modifiers.alt) || ks.modifiers.platform)
                && ks.key.eq_ignore_ascii_case("v")
            {
                cx.read_from_clipboard().and_then(|i| i.text())
            } else {
                None
            };
            match apply_text_keystroke(&mut this.history_view.search, ks, pasted.as_deref(), false) {
                TextKeyAction::Changed | TextKeyAction::Cleared => {
                    cx.stop_propagation();
                    this.refresh_history(cx);
                }
                _ => {}
            }
        }))
        .child(if state.search.is_empty() {
            rtl::text_dir(
                is_rtl,
                div().w_full().text_sm().text_color(palette.muted),
            )
            .child(strings.history_search_placeholder)
        } else {
            rtl::text_dir(is_rtl, div().w_full().text_sm().text_color(palette.text))
                .child(state.search.clone())
        });

    let header = rtl::row_dir(
        is_rtl,
        div().w_full().flex().flex_wrap().items_center().justify_between().gap_3(),
    )
    .child(
        rtl::row_dir(is_rtl, div().flex().items_center().gap_2p5())
            .child(widgets::fluent_icon(
                widgets::icons::HISTORY,
                18.0,
                palette.accent,
            ))
            .child(
                rtl::text_dir(
                    is_rtl,
                    div()
                        .text_lg()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.text),
                )
                .child(strings.history_title),
            )
            .child(widgets::status_pill(
                history_count_label(lang, state.items.len()),
                palette.pill_neutral_fg,
                palette.pill_neutral_bg,
            )),
    )
    .child(
        rtl::row_dir(is_rtl, div().flex().items_center().gap_2())
            .child(widgets::chip_button(
                "history-sort-newest",
                strings.history_sort_newest,
                state.sort == HistorySort::Newest,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.set_history_sort(HistorySort::Newest, cx);
                }),
            ))
            .child(widgets::chip_button(
                "history-sort-oldest",
                strings.history_sort_oldest,
                state.sort == HistorySort::Oldest,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.set_history_sort(HistorySort::Oldest, cx);
                }),
            ))
            .when(!state.items.is_empty(), |row| {
                if state.confirm_clear {
                    row.child(widgets::primary_button(
                        "history-clear-confirm",
                        strings.action_confirm,
                        &palette,
                        true,
                        cx.listener(|this, _, _, cx| {
                            this.clear_all_history(cx);
                        }),
                    ))
                    .child(widgets::secondary_button(
                        "history-clear-cancel",
                        strings.action_cancel,
                        &palette,
                        true,
                        cx.listener(|this, _, _, cx| {
                            this.history_view.confirm_clear = false;
                            cx.notify();
                        }),
                    ))
                } else {
                    row.child(widgets::secondary_button(
                        "history-clear-btn",
                        strings.history_clear_all,
                        &palette,
                        true,
                        cx.listener(|this, _, _, cx| {
                            this.history_view.confirm_clear = true;
                            cx.notify();
                        }),
                    ))
                }
            }),
    );

    let list_body = if state.items.is_empty() {
        rtl::align_start(
            is_rtl,
            div()
                .w_full()
                .p_6()
                .rounded(px(8.))
                .bg(palette.card_bg)
                .border_1()
                .border_color(palette.border)
                .flex()
                .flex_col()
                .gap_1(),
        )
        .child(
            rtl::text_dir(is_rtl, div().w_full().text_sm().text_color(palette.muted))
                .child(strings.history_empty),
        )
        .into_any_element()
    } else {
        let mut list = div().w_full().flex().flex_col().gap_2();
        for (ix, item) in state.items.iter().enumerate() {
            let url_for_redl = item.url.clone();
            let url_for_del = item.url.clone();
            let file_exists = item.exists_on_disk();
            let path_for_open = item.path.clone();
            list = list.child(
                rtl::row_dir(
                    is_rtl,
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .p_3()
                        .rounded(px(8.))
                        .bg(palette.card_bg)
                        .border_1()
                        .border_color(palette.border),
                )
                .id(("history-item", ix))
                .child(
                    rtl::align_start(
                        is_rtl,
                        div().flex_1().min_w(px(0.)).flex().flex_col().gap_1(),
                    )
                    .child(
                        rtl::text_dir(
                            is_rtl,
                            div()
                                .w_full()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(palette.text)
                                .overflow_hidden()
                                .whitespace_nowrap(),
                        )
                        .child(item.title.clone()),
                    )
                    .child(
                        rtl::ltr_chip(item.url.clone(), palette.muted)
                            .text_xs()
                            .overflow_hidden()
                            .whitespace_nowrap(),
                    ),
                )
                .child(
                    rtl::row_dir(is_rtl, div().flex().items_center().gap_2().flex_shrink_0())
                        .when(file_exists, |row| {
                            row.child(widgets::icon_button_glyph(
                                ("history-open", ix),
                                widgets::icons::PLAY,
                                13.0,
                                &palette,
                                true,
                                cx.listener(move |this, _, _, _| {
                                    this.open_download_file(&path_for_open);
                                }),
                            ))
                        })
                        .child(widgets::secondary_button(
                            ("history-redl", ix),
                            strings.history_download_again,
                            &palette,
                            true,
                            cx.listener(move |this, _, window, cx| {
                                this.redownload_from_history(url_for_redl.clone(), window, cx);
                            }),
                        ))
                        .child(widgets::icon_button_glyph(
                            ("history-del", ix),
                            widgets::icons::DELETE,
                            13.0,
                            &palette,
                            true,
                            cx.listener(move |this, _, _, cx| {
                                this.delete_history_item(&url_for_del, cx);
                            }),
                        )),
                ),
            );
        }

        div()
            .id("history-scroll")
            .w_full()
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .child(list)
            .into_any_element()
    };

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap_3()
        .child(header)
        .child(search_box)
        .child(list_body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn historic_download_exists_on_disk_reflects_filesystem() {
        let base = std::env::temp_dir().join(format!("beardl-history-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        let existing = base.join("clip.mp4");
        std::fs::write(&existing, b"video").unwrap();
        let missing = base.join("missing.mp4");

        let present_item = HistoricDownload {
            url: "https://example.com/1".to_string(),
            title: "Present".to_string(),
            path: existing,
            downloaded_on: std::time::SystemTime::now().into(),
        };
        let missing_item = HistoricDownload {
            url: "https://example.com/2".to_string(),
            title: "Missing".to_string(),
            path: missing,
            downloaded_on: std::time::SystemTime::now().into(),
        };

        assert!(present_item.exists_on_disk());
        assert!(!missing_item.exists_on_disk());

        let _ = std::fs::remove_dir_all(&base);
    }
}
