use crate::theme::ThemePalette;
use gpui::{Div, ElementId, InteractiveElement, ParentElement, Rgba, SharedString, Stateful, Styled, div, px, rgb};

pub fn row_dir(is_rtl: bool, el: Div) -> Div {
    if is_rtl {
        el.flex_row_reverse()
    } else {
        el.flex_row()
    }
}

pub fn align_start(is_rtl: bool, el: Div) -> Div {
    if is_rtl {
        el.items_end()
    } else {
        el.items_start()
    }
}

pub fn text_dir(is_rtl: bool, el: Div) -> Div {
    if is_rtl {
        el.text_right()
    } else {
        el.text_left()
    }
}

pub fn ltr_chip(text: impl Into<SharedString>, color: Rgba) -> Div {
    let raw: SharedString = text.into();
    let isolated = if raw.starts_with('\u{200E}') {
        raw
    } else {
        SharedString::from(format!("\u{200E}{raw}"))
    };
    div()
        .flex()
        .flex_row()
        .text_color(color)
        .child(isolated)
}

pub fn toggle_justify_on_right(is_rtl: bool, is_on: bool) -> bool {
    if is_rtl { !is_on } else { is_on }
}

pub fn toggle_track(
    is_on: bool,
    is_rtl: bool,
    id: impl Into<ElementId>,
    theme: &ThemePalette,
) -> Stateful<Div> {
    let track = div()
        .id(id)
        .w(px(40.))
        .h(px(20.))
        .rounded_full()
        .px(px(3.))
        .flex()
        .flex_row()
        .items_center()
        .border_1()
        .border_color(if is_on {
            theme.accent
        } else {
            theme.control_border
        })
        .bg(if is_on { theme.accent } else { theme.track_bg });

    let track = if toggle_justify_on_right(is_rtl, is_on) {
        track.justify_end()
    } else {
        track.justify_start()
    };

    track.child(
        div()
            .w(px(14.))
            .h(px(14.))
            .rounded_full()
            .bg(rgb(0xffffff)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_knob_direction_matches_arabic_rtl_and_english_ltr() {
        // Arabic RTL: OFF -> right (true), ON -> left (false)
        assert!(toggle_justify_on_right(true, false));
        assert!(!toggle_justify_on_right(true, true));

        // English LTR: OFF -> left (false), ON -> right (true)
        assert!(!toggle_justify_on_right(false, false));
        assert!(toggle_justify_on_right(false, true));
    }
}
