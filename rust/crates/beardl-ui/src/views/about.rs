use crate::app::{APP_VERSION, BearDlApp};
use crate::assets::bear_logo_image;
use crate::i18n::Strings;
use crate::rtl;
use crate::theme::ThemePalette;
use crate::widgets;
use beardl_core::updater::UpdateInfo;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, img, px, rgba,
};

pub const ABOUT_GITHUB_URL: &str = "https://github.com/2-sa/BearDL";
pub const ABOUT_ISSUES_URL: &str = "https://github.com/2-sa/BearDL/issues";
pub const ABOUT_DISCUSSIONS_URL: &str = "https://github.com/2-sa/BearDL/discussions";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AboutTab {
    #[default]
    General,
    Changelog,
    Debugging,
    Credits,
}

#[derive(Debug, Clone, Default)]
pub struct AboutViewState {
    pub active_tab: AboutTab,
    pub checking_updates: bool,
    pub update_result: Option<Result<Option<UpdateInfo>, String>>,
}

impl AboutViewState {
    pub fn new() -> Self {
        Self::default()
    }
}

pub fn build_debug_info_text(app: &BearDlApp) -> String {
    let tools = &app.settings_view.availability;
    format!(
        "BearDL {APP_VERSION}\nOS: {} ({})\nLayout: {:?}\nTheme: {:?}\nLanguage: {:?}\nyt-dlp: {}\nffmpeg: {}\ndeno: {}\naria2c: {}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        app.settings.layout_mode,
        app.settings.theme,
        app.settings.language,
        if tools.ytdlp_found { "OK" } else { "Missing" },
        if tools.ffmpeg_found { "OK" } else { "Missing" },
        if tools.deno_found { "OK" } else { "Missing" },
        if tools.aria2c_found { "OK" } else { "Missing" },
    )
}

pub fn render_about_dialog(
    app: &BearDlApp,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let state = &app.about_view;
    let hover_bg = palette.subtle_hover;

    let app_header = rtl::align_start(
        is_rtl,
        div()
            .w_full()
            .p_4()
            .rounded(px(12.))
            .bg(palette.card_bg)
            .border_1()
            .border_color(palette.border)
            .flex()
            .flex_col()
            .gap_4(),
    )
    .child(
        rtl::row_dir(is_rtl, div().w_full().flex().items_center().gap_4())
            .child(img(bear_logo_image()).w(px(64.)).h(px(64.)).rounded(px(14.)))
            .child(
                rtl::align_start(
                    is_rtl,
                    div().flex_1().min_w(px(0.)).flex().flex_col().gap_2(),
                )
                .child(
                    rtl::ltr_chip(strings.app_title, palette.text)
                        .text_size(px(24.))
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .rounded(px(8.))
                        .bg(palette.elevated_bg)
                        .border_1()
                        .border_color(palette.border)
                        .text_xs()
                        .child(rtl::ltr_chip(APP_VERSION, palette.text)),
                ),
            ),
    )
    .child(
        rtl::text_dir(is_rtl, div().w_full().text_sm().text_color(palette.text))
            .child(strings.about_description),
    )
    .child(
        rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(palette.muted))
            .child(strings.attribution_nickvision),
    );

    let tabs: [(&'static str, &'static str, &'static str, AboutTab); 4] = [
        (
            "about-tab-general",
            widgets::icons::INFO,
            strings.tab_general,
            AboutTab::General,
        ),
        (
            "about-tab-changelog",
            widgets::icons::LIST,
            strings.about_tab_changelog,
            AboutTab::Changelog,
        ),
        (
            "about-tab-debugging",
            widgets::icons::TERMINAL,
            strings.about_tab_debugging,
            AboutTab::Debugging,
        ),
        (
            "about-tab-credits",
            widgets::icons::PEOPLE,
            strings.about_tab_credits,
            AboutTab::Credits,
        ),
    ];

    let mut selector_bar = rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .p_1()
            .rounded(px(12.))
            .bg(palette.elevated_bg)
            .border_1()
            .border_color(palette.border)
            .flex()
            .items_center()
            .gap_1(),
    );
    for (id, icon, label, tab) in tabs {
        let active = state.active_tab == tab;
        selector_bar = selector_bar.child(
            div()
                .id(id)
                .px_2p5()
                .py_2()
                .cursor_pointer()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .hover(move |s| s.bg(hover_bg))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.about_view.active_tab = tab;
                    cx.notify();
                }))
                .child(
                    rtl::row_dir(is_rtl, div().flex().items_center().gap_1p5())
                        .child(widgets::fluent_icon(
                            icon,
                            12.0,
                            if active { palette.accent } else { palette.muted },
                        ))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(if active { palette.text } else { palette.muted })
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
                            rgba(0x00000000)
                        }),
                ),
        );
    }

    let tab_content = match state.active_tab {
        AboutTab::General => {
            let mut col = rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_3())
                .child(app_header)
                .child(
                    rtl::row_dir(is_rtl, div().w_full().flex().flex_wrap().items_center().gap_2())
                        .child(widgets::primary_button(
                            "about-check-updates-btn",
                            if state.checking_updates {
                                strings.checking_updates
                            } else {
                                strings.check_for_updates
                            },
                            &palette,
                            !state.checking_updates,
                            cx.listener(|this, _, _, cx| {
                                this.check_for_updates(cx);
                            }),
                        ))
                        .child(
                            widgets::secondary_button(
                                "about-github-btn",
                                "",
                                &palette,
                                true,
                                cx.listener(|this, _, _, _| {
                                    this.open_external_url(ABOUT_GITHUB_URL);
                                }),
                            )
                            .child(
                                rtl::row_dir(is_rtl, div().flex().items_center().gap_1p5())
                                    .child(widgets::fluent_icon(
                                        widgets::icons::OPEN_EXTERNAL,
                                        12.0,
                                        palette.text,
                                    ))
                                    .child("GitHub"),
                            ),
                        )
                        .child(
                            widgets::secondary_button(
                                "about-issues-btn",
                                "",
                                &palette,
                                true,
                                cx.listener(|this, _, _, _| {
                                    this.open_external_url(ABOUT_ISSUES_URL);
                                }),
                            )
                            .child(
                                rtl::row_dir(is_rtl, div().flex().items_center().gap_1p5())
                                    .child(widgets::fluent_icon(
                                        widgets::icons::OPEN_EXTERNAL,
                                        12.0,
                                        palette.text,
                                    ))
                                    .child(strings.about_issues),
                            ),
                        )
                        .child(
                            widgets::secondary_button(
                                "about-discussions-btn",
                                "",
                                &palette,
                                true,
                                cx.listener(|this, _, _, _| {
                                    this.open_external_url(ABOUT_DISCUSSIONS_URL);
                                }),
                            )
                            .child(
                                rtl::row_dir(is_rtl, div().flex().items_center().gap_1p5())
                                    .child(widgets::fluent_icon(
                                        widgets::icons::OPEN_EXTERNAL,
                                        12.0,
                                        palette.text,
                                    ))
                                    .child(strings.menu_discussions),
                            ),
                        ),
                );

            if let Some(res) = &state.update_result {
                match res {
                    Ok(Some(info)) => {
                        let release_url = info.html_url.clone();
                        col = col.child(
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
                                    .bg(palette.accent_subtle)
                                    .border_1()
                                    .border_color(palette.accent_subtle_border),
                            )
                            .child(
                                rtl::row_dir(is_rtl, div().flex().items_center().gap_2())
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(palette.accent_fg)
                                            .child(strings.update_available_label),
                                    )
                                    .child(rtl::ltr_chip(info.version.clone(), palette.text).text_sm()),
                            )
                            .child(widgets::primary_button(
                                "about-open-release-btn",
                                strings.open_release_page,
                                &palette,
                                true,
                                cx.listener(move |this, _, _, _| {
                                    this.open_external_url(&release_url);
                                }),
                            )),
                        );
                    }
                    Ok(None) => {
                        col = col.child(
                            rtl::text_dir(
                                is_rtl,
                                div()
                                    .w_full()
                                    .p_3()
                                    .rounded(px(8.))
                                    .bg(palette.status_success_bg)
                                    .text_sm()
                                    .text_color(palette.status_success_fg),
                            )
                            .child(strings.up_to_date_label),
                        );
                    }
                    Err(err) => {
                        col = col.child(
                            rtl::text_dir(
                                is_rtl,
                                div()
                                    .w_full()
                                    .p_3()
                                    .rounded(px(8.))
                                    .bg(palette.status_error_bg)
                                    .text_sm()
                                    .text_color(palette.status_error_fg),
                            )
                            .child(format!("{}: {err}", strings.update_check_failed)),
                        );
                    }
                }
            }

            col.into_any_element()
        }
        AboutTab::Changelog => {
            rtl::align_start(
                is_rtl,
                div()
                    .w_full()
                    .p_4()
                    .rounded(px(12.))
                    .bg(palette.card_bg)
                    .border_1()
                    .border_color(palette.border)
                    .flex()
                    .flex_col()
                    .gap_2(),
            )
            .child(
                rtl::ltr_chip(format!("BearDL {APP_VERSION}"), palette.accent_fg)
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(palette.text))
                    .child(strings.about_changelog_notes),
            )
            .into_any_element()
        }
        AboutTab::Debugging => {
            let debug_text = build_debug_info_text(app);
            rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_3())
                .child(
                    widgets::secondary_button(
                        "about-copy-debug-btn",
                        "",
                        &palette,
                        true,
                        cx.listener(|this, _, _, cx| {
                            this.copy_debug_info(cx);
                        }),
                    )
                    .child(
                        rtl::row_dir(is_rtl, div().flex().items_center().gap_1p5())
                            .child(widgets::fluent_icon(
                                widgets::icons::COPY,
                                13.0,
                                palette.text,
                            ))
                            .child(strings.about_copy_debug_info),
                    ),
                )
                .child(
                    div()
                        .w_full()
                        .p_3()
                        .rounded(px(12.))
                        .bg(palette.elevated_bg)
                        .border_1()
                        .border_color(palette.border)
                        .text_left()
                        .font_family("Consolas")
                        .text_xs()
                        .text_color(palette.text)
                        .child(format!("\u{200E}{debug_text}")),
                )
                .into_any_element()
        }
        AboutTab::Credits => {
            let mut col = rtl::align_start(
                is_rtl,
                div()
                    .w_full()
                    .p_3()
                    .rounded(px(10.))
                    .bg(palette.surface_alt)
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
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.text),
                )
                .child("BearDL (2-sa/BearDL)"),
            )
            .child(
                rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(palette.muted))
                    .child(strings.attribution_nickvision),
            );
            if !strings.translation_credits.is_empty() {
                col = col.child(
                    rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(palette.muted))
                        .child(strings.translation_credits),
                );
            }
            col.into_any_element()
        }
    };

    let body = rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_3())
        .child(selector_bar)
        .child(tab_content)
        .into_any_element();

    let card = widgets::winui_dialog_shell(
        498.0,
        620.0,
        strings.about_title,
        None,
        "about-dialog-close-btn",
        is_rtl,
        &palette,
        cx.listener(|this, _, _, cx| {
            this.close_info_modals(cx);
        }),
        body,
        None,
    );

    widgets::modal_backdrop(
        "about-modal-backdrop",
        &palette,
        card,
        cx.listener(|this, _, _, cx| {
            this.close_info_modals(cx);
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_links_point_to_2sa_beardl_repo() {
        assert_eq!(ABOUT_GITHUB_URL, "https://github.com/2-sa/BearDL");
        assert_eq!(ABOUT_ISSUES_URL, "https://github.com/2-sa/BearDL/issues");
        assert_eq!(
            ABOUT_DISCUSSIONS_URL,
            "https://github.com/2-sa/BearDL/discussions"
        );
    }

    #[test]
    fn about_view_defaults_to_general_tab_and_switches() {
        let mut state = AboutViewState::new();
        assert_eq!(state.active_tab, AboutTab::General);
        state.active_tab = AboutTab::Debugging;
        assert_eq!(state.active_tab, AboutTab::Debugging);
    }
}
