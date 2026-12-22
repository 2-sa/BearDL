use crate::rtl;
use crate::theme::ThemePalette;
use gpui::{
    AnyElement, AnyView, App, AppContext, ClickEvent, Context, Corner, Div, ElementId, FontWeight,
    InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Pixels, Render,
    Rgba, SharedString, Size, Stateful, StatefulInteractiveElement, Styled, Window, anchored,
    deferred, div, point, prelude::FluentBuilder, px, rgb, rgba,
};

#[allow(dead_code)]
pub mod icons {
    pub const FONT_FAMILY: &str = "Segoe Fluent Icons";

    pub const CHEVRON_DOWN: &str = "\u{E70D}";
    pub const CHEVRON_UP: &str = "\u{E70E}";
    pub const EDIT: &str = "\u{E70F}";
    pub const ADD: &str = "\u{E710}";
    pub const DISMISS: &str = "\u{E711}";
    pub const MORE: &str = "\u{E712}";
    pub const SETTINGS: &str = "\u{E713}";
    pub const VIDEO: &str = "\u{E714}";
    pub const PEOPLE: &str = "\u{E716}";
    pub const STOP: &str = "\u{E71A}";
    pub const LINK: &str = "\u{E71B}";
    pub const ALL_APPS: &str = "\u{E71D}";
    pub const SEARCH: &str = "\u{E721}";
    pub const FORWARD: &str = "\u{E72A}";
    pub const BACK: &str = "\u{E72B}";
    pub const REFRESH: &str = "\u{E72C}";
    pub const LOCK: &str = "\u{E72E}";
    pub const CHECKMARK: &str = "\u{E73E}";
    pub const DELETE: &str = "\u{E74D}";
    pub const TERMINAL: &str = "\u{E756}";
    pub const PLAY: &str = "\u{E768}";
    pub const PAUSE: &str = "\u{E769}";
    pub const GLOBE: &str = "\u{E774}";
    pub const USER: &str = "\u{E77B}";
    pub const PASTE: &str = "\u{E77F}";
    pub const ERROR_BADGE: &str = "\u{E783}";
    pub const COLOR_PALETTE: &str = "\u{E790}";
    pub const UNDO: &str = "\u{E7A7}";
    pub const WARNING: &str = "\u{E7BA}";
    pub const DRAG: &str = "\u{E7C9}";
    pub const HISTORY: &str = "\u{E81C}";
    pub const FOLDER_OPEN: &str = "\u{E838}";
    pub const CLEAR_EXIT: &str = "\u{E894}";
    pub const DOWNLOAD: &str = "\u{E896}";
    pub const HELP: &str = "\u{E897}";
    pub const DOCUMENT: &str = "\u{E8A5}";
    pub const OPEN_EXTERNAL: &str = "\u{E8A7}";
    pub const SELECT_ALL: &str = "\u{E8B3}";
    pub const FOLDER: &str = "\u{E8B7}";
    pub const CHROME_CLOSE: &str = "\u{E8BB}";
    pub const CAPTION: &str = "\u{E8C1}";
    pub const COPY: &str = "\u{E8C8}";
    pub const SORT: &str = "\u{E8CB}";
    pub const AUDIO: &str = "\u{E8D6}";
    pub const KEY: &str = "\u{E8D7}";
    pub const DESELECT_ALL: &str = "\u{E8E6}";
    pub const TAG: &str = "\u{E8EC}";
    pub const CHAT: &str = "\u{E8F2}";
    pub const LIST: &str = "\u{E8FD}";
    pub const CLOCK: &str = "\u{E917}";
    pub const IMAGE: &str = "\u{E91B}";
    pub const CHROME_MINIMIZE: &str = "\u{E921}";
    pub const CHROME_MAXIMIZE: &str = "\u{E922}";
    pub const CHROME_RESTORE: &str = "\u{E923}";
    pub const CODE: &str = "\u{E943}";
    pub const SPEED: &str = "\u{E945}";
    pub const INFO: &str = "\u{E946}";
    pub const CUSTOMIZE: &str = "\u{E9E9}";
    pub const SHIELD: &str = "\u{EA18}";
    pub const CLOUD_DOWNLOAD: &str = "\u{EBD3}";
    pub const BUG: &str = "\u{EBE8}";
}

pub fn text_caret(theme: &ThemePalette) -> Div {
    div()
        .w(px(2.))
        .h(px(16.))
        .rounded(px(1.))
        .bg(theme.text)
        .flex_shrink_0()
}

fn text_caret_spacer() -> Div {
    div().w(px(2.)).h(px(16.)).flex_shrink_0()
}

pub fn should_show_caret(is_focused: bool, caret_visible: bool) -> bool {
    is_focused && caret_visible
}

pub fn caret_on_right_for_empty(is_ltr_content: bool, placeholder: &str, is_rtl_ui: bool) -> bool {
    let ltr_placeholder = is_ltr_content && !placeholder.is_empty() && placeholder.is_ascii();
    !ltr_placeholder && is_rtl_ui
}

#[allow(dead_code)]
pub fn text_input_box_style(el: Div, is_focused: bool, theme: &ThemePalette) -> Div {
    el.border_1()
        .border_color(if is_focused {
            theme.accent
        } else {
            theme.control_border
        })
        .when(is_focused, |d| d.border_b_2().border_color(theme.accent))
}

#[allow(clippy::too_many_arguments)]
pub fn text_input_content(
    value: &str,
    placeholder: &str,
    is_focused: bool,
    caret_visible: bool,
    is_ltr_content: bool,
    is_rtl_ui: bool,
    theme: &ThemePalette,
) -> Div {
    let show_caret = should_show_caret(is_focused, caret_visible);

    if value.is_empty() {
        let ltr_placeholder = is_ltr_content && !placeholder.is_empty() && placeholder.is_ascii();
        let caret_right = caret_on_right_for_empty(is_ltr_content, placeholder, is_rtl_ui);

        let placeholder_el = if ltr_placeholder {
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .overflow_hidden()
                .child(rtl::ltr_chip(placeholder.to_string(), theme.muted))
        } else {
            rtl::text_dir(
                is_rtl_ui,
                div()
                    .w_full()
                    .overflow_hidden()
                    .text_color(theme.muted),
            )
            .child(placeholder.to_string())
        };

        div()
            .w_full()
            .min_h(px(20.))
            .relative()
            .flex()
            .items_center()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_sm()
            .child(placeholder_el)
            .when(show_caret, |el| {
                el.child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .when(caret_right, |c| c.right_0())
                        .when(!caret_right, |c| c.left_0())
                        .flex()
                        .items_center()
                        .child(text_caret(theme)),
                )
            })
    } else if is_ltr_content {
        div()
            .w_full()
            .min_h(px(20.))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(1.))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_sm()
            .child(
                rtl::ltr_chip(value.to_string(), theme.text)
                    .min_w(px(0.))
                    .overflow_hidden(),
            )
            .when(is_focused, |row| {
                row.child(if show_caret {
                    text_caret(theme)
                } else {
                    text_caret_spacer()
                })
            })
    } else {
        rtl::row_dir(
            is_rtl_ui,
            div()
                .w_full()
                .min_h(px(20.))
                .flex()
                .items_center()
                .gap(px(1.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_sm()
                .text_color(theme.text),
        )
        .child(
            div()
                .min_w(px(0.))
                .overflow_hidden()
                .child(value.to_string()),
        )
        .when(is_focused, |row| {
            row.child(if show_caret {
                text_caret(theme)
            } else {
                text_caret_spacer()
            })
        })
    }
}

pub fn fluent_icon(glyph: &'static str, size_px: f32, color: Rgba) -> Div {
    div()
        .font_family(icons::FONT_FAMILY)
        .text_size(px(size_px))
        .line_height(px(size_px))
        .text_color(color)
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .child(glyph)
}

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

pub fn settings_card_with_icon(
    icon: Option<&'static str>,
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

    let mut left_group = rtl::row_dir(
        is_rtl,
        div().flex_1().min_w(px(0.)).flex().items_center().gap_3(),
    );
    if let Some(glyph) = icon {
        left_group = left_group.child(fluent_icon(glyph, 16.0, theme.muted));
    }
    left_group = left_group.child(text_col);

    rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .min_h(px(54.))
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
    .child(left_group)
    .child(div().flex_shrink_0().child(control))
}

pub fn settings_toggle_card_with_icon(
    id: impl Into<ElementId>,
    icon: Option<&'static str>,
    title: impl Into<SharedString>,
    subtitle: Option<&str>,
    is_on: bool,
    is_rtl: bool,
    enabled: bool,
    theme: &ThemePalette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    settings_card_with_icon(
        icon,
        title,
        subtitle,
        is_rtl,
        theme,
        toggle_pill(id, is_on, is_rtl, theme, enabled, on_click),
    )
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
    settings_toggle_card_with_icon(
        id, None, title, subtitle, is_on, is_rtl, enabled, theme, on_click,
    )
}

pub fn settings_expander_card(
    id: &'static str,
    icon: Option<&'static str>,
    title: impl Into<SharedString>,
    subtitle: Option<&str>,
    is_expanded: bool,
    is_rtl: bool,
    theme: &ThemePalette,
    header_control: Option<AnyElement>,
    on_toggle_expand: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    children: Vec<AnyElement>,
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

    let mut left_group = rtl::row_dir(
        is_rtl,
        div().flex_1().min_w(px(0.)).flex().items_center().gap_3(),
    );
    if let Some(glyph) = icon {
        left_group = left_group.child(fluent_icon(glyph, 16.0, theme.muted));
    }
    left_group = left_group.child(text_col);

    let hover_bg = theme.subtle_hover;
    let pressed_bg = theme.control_pressed_bg;
    let chevron = fluent_icon(
        if is_expanded {
            icons::CHEVRON_UP
        } else {
            icons::CHEVRON_DOWN
        },
        11.0,
        theme.muted,
    );
    let chevron_indicator = div()
        .w(px(28.))
        .h(px(28.))
        .rounded(px(6.))
        .flex()
        .items_center()
        .justify_center()
        .child(chevron);

    // Keep flex_row() for both LTR and RTL:
    // - LTR header (flex_row): [left_group] ... [header_control] [chevron] (chevron at far right)
    // - RTL header (flex_row_reverse): [header_control] [chevron] ... [left_group]
    //   (header_control at far left aligned with SettingsCard toggles, chevron immediately to its right)
    let mut right_group = div().flex().flex_row().items_center().gap_2().flex_shrink_0();
    if let Some(ctrl) = header_control {
        let ctrl_wrap = div()
            .id(ElementId::Name(format!("expander-ctrl-{id}").into()))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(ctrl);
        right_group = right_group.child(ctrl_wrap);
    }
    right_group = right_group.child(chevron_indicator);

    let header = div()
        .id(ElementId::Name(format!("expander-toggle-{id}").into()))
        .w_full()
        .min_h(px(54.))
        .flex()
        .when(is_rtl, |el| el.flex_row_reverse())
        .when(!is_rtl, |el| el.flex_row())
        .items_center()
        .justify_between()
        .gap_3()
        .px(px(16.))
        .py(px(12.))
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .active(move |s| s.bg(pressed_bg))
        .on_click(on_toggle_expand)
        .child(left_group)
        .child(right_group);

    let mut container = div()
        .w_full()
        .flex()
        .flex_col()
        .rounded(px(12.))
        .bg(theme.card_bg)
        .border_1()
        .border_color(theme.border)
        .overflow_hidden()
        .child(header);

    if is_expanded && !children.is_empty() {
        let mut body = div()
            .w_full()
            .flex()
            .flex_col()
            .bg(theme.surface_alt)
            .border_t_1()
            .border_color(theme.divider);

        for (idx, child) in children.into_iter().enumerate() {
            let mut item_wrap = div()
                .w_full()
                .px(px(16.))
                .py(px(10.))
                .when(idx > 0, |el| el.border_t_1().border_color(theme.divider));
            if is_rtl {
                item_wrap = item_wrap.pr(px(44.));
            } else {
                item_wrap = item_wrap.pl(px(44.));
            }
            body = body.child(item_wrap.child(child));
        }

        container = container.child(body);
    }

    container
}

pub fn expander_item_row(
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
            .gap_3(),
    )
    .child(text_col)
    .child(div().flex_shrink_0().child(control))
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
        .border_1()
        .border_color(theme.accent_border)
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
    let pressed_bg = theme.control_pressed_bg;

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
                .active(move |s| s.bg(pressed_bg))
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
    let pressed_bg = theme.control_pressed_bg;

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
                .active(move |s| s.bg(pressed_bg))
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
            .border_color(accent_color)
            .shadow_md(),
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

pub fn icon_button_glyph(
    id: impl Into<ElementId>,
    glyph: &'static str,
    size_px: f32,
    theme: &ThemePalette,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let hover_bg = theme.subtle_hover;
    let pressed_bg = theme.control_pressed_bg;

    div()
        .id(id)
        .w(px(32.))
        .h(px(32.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .justify_center()
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .active(move |s| s.bg(pressed_bg))
                .on_click(on_click)
        })
        .when(!enabled, |el| el.opacity(0.45))
        .child(fluent_icon(glyph, size_px, theme.text))
}

pub struct ComboItem {
    pub label: SharedString,
    pub on_select: Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
}

impl ComboItem {
    pub fn new(
        label: impl Into<SharedString>,
        on_select: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            on_select: Box::new(on_select),
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn combo_box(
    id: &'static str,
    selected_label: impl Into<SharedString>,
    items: Vec<ComboItem>,
    selected_idx: Option<usize>,
    is_open: bool,
    is_rtl: bool,
    enabled: bool,
    min_width: f32,
    viewport: Size<Pixels>,
    theme: &ThemePalette,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_dismiss: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let trigger_bg = theme.control_bg;
    let trigger_hover = theme.control_hover_bg;
    let trigger_pressed = theme.control_pressed_bg;
    let border_col = if is_open {
        theme.accent
    } else {
        theme.control_border
    };
    let label_str: SharedString = selected_label.into();

    let trigger = div()
        .id(ElementId::Name(format!("combo-trigger-{id}").into()))
        .min_w(px(min_width))
        .max_w(px(300.))
        .h(px(36.))
        .px(px(12.))
        .rounded(px(8.))
        .bg(trigger_bg)
        .border_1()
        .border_color(border_col)
        .flex()
        .items_center()
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(trigger_hover))
                .active(move |s| s.bg(trigger_pressed))
                .on_click(on_toggle)
        })
        .when(!enabled, |el| el.opacity(0.45))
        .child(
            rtl::row_dir(
                is_rtl,
                div().w_full().flex().items_center().justify_between().gap_2(),
            )
            .child(
                rtl::text_dir(
                    is_rtl,
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_sm()
                        .text_color(theme.text)
                        .whitespace_nowrap()
                        .overflow_hidden(),
                )
                .child(label_str),
            )
            .child(fluent_icon(
                if is_open {
                    icons::CHEVRON_UP
                } else {
                    icons::CHEVRON_DOWN
                },
                10.0,
                theme.muted,
            )),
        );

    let mut wrapper = div().relative().child(trigger);

    if is_open && enabled {
        let item_hover = theme.subtle_hover;
        let accent = theme.accent;
        let selected_bg = theme.accent_subtle;
        let text_color = theme.text;
        let accent_fg = theme.accent_fg;

        let dismiss_backdrop = deferred(
            anchored()
                .position(point(px(0.), px(0.)))
                .child(
                    div()
                        .id(ElementId::Name(format!("combo-dismiss-{id}").into()))
                        .w(viewport.width)
                        .h(viewport.height)
                        .occlude()
                        .on_mouse_down(MouseButton::Left, on_dismiss),
                ),
        )
        .with_priority(19);

        let menu_panel = div()
            .id(ElementId::Name(format!("combo-menu-{id}").into()))
            .mt(px(4.))
            .min_w(px(min_width))
            .max_w(px(340.))
            .max_h(px(260.))
            .overflow_y_scroll()
            .p(px(4.))
            .rounded(px(8.))
            .bg(theme.popup_bg)
            .border_1()
            .border_color(theme.popup_border)
            .shadow_lg()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(items.into_iter().enumerate().map(|(idx, item)| {
                let is_selected = selected_idx == Some(idx);
                let select_cb = item.on_select;
                div()
                    .id(ElementId::Name(format!("combo-opt-{id}-{idx}").into()))
                    .w_full()
                    .px(px(8.))
                    .py(px(7.))
                    .rounded(px(5.))
                    .flex()
                    .when(is_rtl, |el| el.flex_row_reverse())
                    .when(!is_rtl, |el| el.flex_row())
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .cursor_pointer()
                    .bg(if is_selected {
                        selected_bg
                    } else {
                        rgba(0x00000000)
                    })
                    .hover(move |s| s.bg(item_hover))
                    .on_click(move |ev, window, cx| select_cb(ev, window, cx))
                    .child(
                        div()
                            .w(px(3.))
                            .h(px(14.))
                            .rounded_full()
                            .flex_shrink_0()
                            .bg(if is_selected {
                                accent
                            } else {
                                rgba(0x00000000)
                            }),
                    )
                    .child(
                        rtl::text_dir(
                            is_rtl,
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_sm()
                                .font_weight(if is_selected {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(if is_selected { accent_fg } else { text_color }),
                        )
                        .child(item.label),
                    )
                    .child(if is_selected {
                        fluent_icon(icons::CHECKMARK, 11.0, accent).into_any_element()
                    } else {
                        div().w(px(11.)).h(px(11.)).into_any_element()
                    })
            }));

        let popup_anchor = div()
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
                        .child(menu_panel),
                )
                .with_priority(20),
            );

        wrapper = wrapper.child(dismiss_backdrop).child(popup_anchor);
    }

    wrapper
}

#[allow(clippy::too_many_arguments)]
pub fn winui_dialog_shell(
    width_px: f32,
    max_height_px: f32,
    title: impl Into<SharedString>,
    header_extra: Option<AnyElement>,
    close_id: impl Into<ElementId>,
    is_rtl: bool,
    theme: &ThemePalette,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    body: AnyElement,
    footer: Option<AnyElement>,
) -> Div {
    let header = rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .px(px(22.))
            .pt(px(20.))
            .pb(px(12.))
            .flex()
            .items_center()
            .justify_between()
            .gap_3(),
    )
    .child(
        rtl::row_dir(
            is_rtl,
            div().flex_1().min_w(px(0.)).flex().items_center().gap_3(),
        )
        .child(
            rtl::text_dir(
                is_rtl,
                div()
                    .text_size(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text),
            )
            .child(title.into()),
        )
        .children(header_extra),
    )
    .child(icon_button_glyph(
        close_id,
        icons::DISMISS,
        12.0,
        theme,
        true,
        on_close,
    ));

    let body_wrap = div()
        .id("winui-dialog-body-scroll")
        .w_full()
        .flex_1()
        .min_h(px(0.))
        .overflow_y_scroll()
        .px(px(22.))
        .pb(px(18.))
        .child(body);

    let mut card = div()
        .w(px(width_px))
        .max_w_full()
        .max_h(px(max_height_px))
        .rounded(px(12.))
        .bg(theme.popup_bg)
        .border_1()
        .border_color(theme.popup_border)
        .shadow_lg()
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(header)
        .child(body_wrap);

    if let Some(footer_el) = footer {
        card = card.child(
            div()
                .w_full()
                .px(px(22.))
                .py(px(16.))
                .bg(theme.footer_bg)
                .border_t_1()
                .border_color(theme.divider)
                .child(footer_el),
        );
    }

    card
}

#[allow(dead_code)]
pub struct TextTooltip {
    text: SharedString,
    is_rtl: bool,
    palette: ThemePalette,
}

impl Render for TextTooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        rtl::text_dir(
            self.is_rtl,
            div()
                .px_2p5()
                .py_1()
                .rounded(px(6.))
                .bg(self.palette.popup_bg)
                .border_1()
                .border_color(self.palette.popup_border)
                .text_xs()
                .text_color(self.palette.text)
                .shadow_md(),
        )
        .child(self.text.clone())
    }
}

pub fn text_tooltip(
    text: impl Into<SharedString>,
    is_rtl: bool,
    palette: ThemePalette,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text: SharedString = text.into();
    move |_window, cx| {
        let text = text.clone();
        cx.new(move |_| TextTooltip {
            text,
            is_rtl,
            palette,
        })
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_caret_visibility_requires_both_focus_and_blink_on() {
        assert!(should_show_caret(true, true));
        assert!(!should_show_caret(true, false));
        assert!(!should_show_caret(false, true));
        assert!(!should_show_caret(false, false));
    }

    #[test]
    fn empty_input_caret_placement_respects_rtl_and_ltr_placeholders() {
        // Arabic UI + Arabic placeholder -> caret on right
        assert!(caret_on_right_for_empty(true, "الصق رابطاً هنا...", true));
        assert!(caret_on_right_for_empty(false, "ابحث في السجل...", true));
        // Arabic UI + empty placeholder -> caret on right
        assert!(caret_on_right_for_empty(true, "", true));
        // Arabic UI + ASCII LTR URL/path placeholder -> caret on left
        assert!(!caret_on_right_for_empty(true, "https://example.com", true));
        assert!(!caret_on_right_for_empty(true, "C:\\Downloads", true));
        // English LTR UI -> caret always on left
        assert!(!caret_on_right_for_empty(true, "Paste a URL...", false));
        assert!(!caret_on_right_for_empty(false, "Search history...", false));
        assert!(!caret_on_right_for_empty(true, "", false));
    }
}
