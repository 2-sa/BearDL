use crate::rtl;
use crate::theme::ThemePalette;
use gpui::{
    App, ClickEvent, Div, ElementId, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Rgba, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px, rgb, rgba,
};

pub fn toggle_pill(
    id: impl Into<ElementId>,
    is_on: bool,
    is_rtl: bool,
    theme: &ThemePalette,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    rtl::toggle_track(is_on, is_rtl, id, theme)
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(|s| s.opacity(0.9))
                .on_click(on_click)
        })
        .when(!enabled, |el| el.opacity(0.45))
}

pub fn settings_card_row(
    title: impl Into<SharedString>,
    subtitle: Option<&str>,
    is_rtl: bool,
    theme: &ThemePalette,
    control: impl IntoElement,
) -> Div {
    let mut text_col = rtl::align_start(
        is_rtl,
        div().flex_1().min_w(px(0.)).flex().flex_col().gap(px(2.)),
    )
    .child(
        rtl::text_dir(
            is_rtl,
            div()
                .w_full()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text),
        )
        .child(title.into()),
    );

    if let Some(sub) = subtitle.filter(|s| !s.is_empty()) {
        text_col = text_col.child(
            rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(theme.muted))
                .child(sub.to_string()),
        );
    }

    rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .rounded(px(12.))
            .px(px(16.))
            .py(px(12.))
            .bg(theme.card_bg)
            .border_1()
            .border_color(theme.border),
    )
    .child(text_col)
    .child(div().flex_shrink_0().child(control))
}

pub fn settings_toggle_row(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    subtitle: Option<&str>,
    is_on: bool,
    is_rtl: bool,
    enabled: bool,
    theme: &ThemePalette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    settings_card_row(
        title,
        subtitle,
        is_rtl,
        theme,
        toggle_pill(id, is_on, is_rtl, theme, enabled, on_click),
    )
}

pub fn status_pill(label: impl Into<SharedString>, fg: Rgba, bg: Rgba) -> Div {
    div()
        .px(px(10.))
        .py(px(3.))
        .rounded_full()
        .bg(bg)
        .text_color(fg)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .flex_shrink_0()
        .whitespace_nowrap()
        .child(label.into())
}

pub fn primary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    theme: &ThemePalette,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let hover_bg = theme.accent_hover;
    let pressed_bg = theme.accent_pressed;

    div()
        .id(id)
        .min_h(px(36.))
        .px(px(14.))
        .py(px(6.))
        .rounded(px(8.))
        .bg(theme.accent)
        .text_color(rgb(0xffffff))
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .whitespace_nowrap()
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .active(move |s| s.bg(pressed_bg))
                .on_click(on_click)
        })
        .when(!enabled, |el| el.opacity(0.45))
        .child(label.into())
}

pub fn secondary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    theme: &ThemePalette,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let hover_bg = theme.subtle_hover;

    div()
        .id(id)
        .min_h(px(36.))
        .px(px(12.))
        .py(px(6.))
        .rounded(px(8.))
        .bg(theme.elevated_bg)
        .border_1()
        .border_color(theme.border)
        .text_color(theme.text)
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .whitespace_nowrap()
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_click(on_click)
        })
        .when(!enabled, |el| el.opacity(0.45))
        .child(label.into())
}

pub fn icon_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    theme: &ThemePalette,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let hover_bg = theme.subtle_hover;

    div()
        .id(id)
        .w(px(32.))
        .h(px(32.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .justify_center()
        .text_sm()
        .text_color(theme.text)
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_click(on_click)
        })
        .when(!enabled, |el| el.opacity(0.45))
        .child(label.into())
}

pub fn chip_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    theme: &ThemePalette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let hover_bg = theme.subtle_hover;

    div()
        .id(id)
        .px(px(12.))
        .py(px(6.))
        .rounded(px(8.))
        .border_1()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .flex_shrink_0()
        .whitespace_nowrap()
        .cursor_pointer()
        .bg(if active {
            theme.accent_subtle
        } else {
            theme.surface_alt
        })
        .border_color(if active {
            theme.accent_subtle_border
        } else {
            theme.border
        })
        .text_color(if active {
            theme.accent_fg
        } else {
            theme.text
        })
        .when(!active, |el| el.hover(move |s| s.bg(hover_bg)))
        .on_click(on_click)
        .child(label.into())
}

pub fn toast_bar(
    dismiss_id: impl Into<ElementId>,
    message: impl Into<SharedString>,
    is_error: bool,
    is_rtl: bool,
    theme: &ThemePalette,
    dismiss_label: impl Into<SharedString>,
    on_dismiss: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let accent_color = if is_error {
        theme.status_error_fg
    } else {
        theme.status_success_fg
    };
    let hover_bg = theme.subtle_hover;

    rtl::row_dir(
        is_rtl,
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .px(px(14.))
            .py(px(10.))
            .rounded(px(10.))
            .bg(theme.elevated_bg)
            .border_1()
            .border_color(accent_color),
    )
    .child(
        rtl::row_dir(is_rtl, div().flex_1().min_w(px(0.)).flex().items_center().gap_2())
            .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(accent_color).flex_shrink_0())
            .child(
                rtl::text_dir(
                    is_rtl,
                    div().flex_1().min_w(px(0.)).text_sm().text_color(theme.text),
                )
                .child(message.into()),
            ),
    )
    .child(
        div()
            .id(dismiss_id)
            .px(px(8.))
            .py(px(4.))
            .rounded(px(6.))
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.muted)
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg))
            .on_click(on_dismiss)
            .child(dismiss_label.into()),
    )
}

pub fn modal_backdrop(
    id: impl Into<ElementId>,
    theme: &ThemePalette,
    content: impl IntoElement,
    on_dismiss: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let overlay = if theme.is_dark {
        rgba(0x00000099)
    } else {
        rgba(0x00000066)
    };

    div()
        .id(id)
        .absolute()
        .inset_0()
        .bg(overlay)
        .flex()
        .items_center()
        .justify_center()
        .p_4()
        .occlude()
        .on_click(on_dismiss)
        .child(
            div()
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(content),
        )
}
