use crate::app::{APP_VERSION, BearDlApp};
use crate::assets::bear_logo_image;
use crate::i18n::Strings;
use crate::rtl;
use crate::theme::ThemePalette;
use crate::widgets;
use beardl_core::updater::UpdateInfo;
use gpui::{
    Context, FontWeight, IntoElement, ParentElement, Styled, div, img, px,
};

pub const ABOUT_GITHUB_URL: &str = "https://github.com/2-sa/BearDL";
pub const ABOUT_ISSUES_URL: &str = "https://github.com/2-sa/BearDL/issues";
pub const ABOUT_DISCUSSIONS_URL: &str = "https://github.com/2-sa/BearDL/discussions";

#[derive(Debug, Clone, Default)]
pub struct AboutViewState {
    pub checking_updates: bool,
    pub update_result: Option<Result<Option<UpdateInfo>, String>>,
}

impl AboutViewState {
    pub fn new() -> Self {
        Self::default()
    }
}

pub fn render_about_view(
    state: &AboutViewState,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let mut card = rtl::align_start(
        is_rtl,
        div()
            .w_full()
            .max_w(px(640.))
            .p_6()
            .rounded(px(12.))
            .bg(palette.card_bg)
            .border_1()
            .border_color(palette.border)
            .flex()
            .flex_col()
            .gap_4(),
    )
    .child(
        rtl::row_dir(is_rtl, div().flex().items_center().gap_3())
            .child(img(bear_logo_image()).w(px(56.)).h(px(56.)).rounded(px(12.)))
            .child(
                rtl::align_start(is_rtl, div().flex().flex_col().gap_1())
                    .child(
                        rtl::text_dir(
                            is_rtl,
                            div()
                                .text_xl()
                                .font_weight(FontWeight::BOLD)
                                .text_color(palette.text),
                        )
                        .child(strings.about_title),
                    )
                    .child(
                        rtl::row_dir(is_rtl, div().flex().items_center().gap_2())
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(palette.muted)
                                    .child(strings.current_version_label),
                            )
                            .child(rtl::ltr_chip(APP_VERSION, palette.accent_fg).text_xs()),
                    ),
            ),
    )
    .child(
        rtl::text_dir(is_rtl, div().w_full().text_sm().text_color(palette.muted))
            .child(strings.about_description),
    )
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
                .gap_1p5()
                .child(widgets::fluent_icon(
                    widgets::icons::OPEN_EXTERNAL,
                    12.0,
                    palette.text,
                ))
                .child("GitHub"),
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
                .gap_1p5()
                .child(widgets::fluent_icon(
                    widgets::icons::OPEN_EXTERNAL,
                    12.0,
                    palette.text,
                ))
                .child(if is_rtl { "البلاغات" } else { "Issues" }),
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
                .gap_1p5()
                .child(widgets::fluent_icon(
                    widgets::icons::OPEN_EXTERNAL,
                    12.0,
                    palette.text,
                ))
                .child(if is_rtl { "النقاشات" } else { "Discussions" }),
            ),
    );

    if let Some(res) = &state.update_result {
        match res {
            Ok(Some(info)) => {
                let release_url = info.html_url.clone();
                card = card.child(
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
                card = card.child(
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
                card = card.child(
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

    card = card.child(
        rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(palette.muted))
            .child(strings.attribution_nickvision),
    );

    if !strings.translation_credits.is_empty() {
        card = card.child(
            rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(palette.muted))
                .child(strings.translation_credits),
        );
    }

    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .pt_4()
        .child(card)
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
}
