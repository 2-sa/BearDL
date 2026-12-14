use crate::app::BearDlApp;
use crate::i18n::Strings;
use crate::input::{TextKeyAction, apply_text_keystroke};
use crate::rtl;
use crate::theme::ThemePalette;
use crate::widgets;
use beardl_core::keyring::CredentialEntry;
use gpui::{
    Context, CursorStyle, FocusHandle, FontWeight, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, Styled, Window, div, prelude::FluentBuilder, px,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeyringField {
    Search,
    #[default]
    Name,
    Url,
    Username,
    Password,
}

pub struct KeyringViewState {
    pub search: String,
    pub entries: Vec<CredentialEntry>,
    pub editing_id: Option<String>,
    pub name_input: String,
    pub url_input: String,
    pub username_input: String,
    pub password_input: String,
    pub show_form: bool,
    pub active_field: KeyringField,
    pub focus: FocusHandle,
    pub caret_visible: bool,
}

impl KeyringViewState {
    pub fn new(cx: &mut Context<BearDlApp>) -> Self {
        Self {
            search: String::new(),
            entries: Vec::new(),
            editing_id: None,
            name_input: String::new(),
            url_input: String::new(),
            username_input: String::new(),
            password_input: String::new(),
            show_form: false,
            active_field: KeyringField::Name,
            focus: cx.focus_handle(),
            caret_visible: true,
        }
    }

    pub fn open_new_form(&mut self) {
        self.editing_id = None;
        self.name_input.clear();
        self.url_input.clear();
        self.username_input.clear();
        self.password_input.clear();
        self.active_field = KeyringField::Name;
        self.show_form = true;
    }

    pub fn open_edit_form(&mut self, entry: &CredentialEntry) {
        self.editing_id = Some(entry.id.clone());
        self.name_input = entry.name.clone();
        self.url_input = entry.url.clone();
        self.username_input = entry.username.clone();
        self.password_input = entry.password.clone();
        self.active_field = KeyringField::Name;
        self.show_form = true;
    }
}

fn render_keyring_field_box(
    id: &'static str,
    field: KeyringField,
    label: &'static str,
    value: &str,
    placeholder: &'static str,
    is_ltr: bool,
    is_secret: bool,
    state: &KeyringViewState,
    is_rtl: bool,
    palette: ThemePalette,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let active = state.focus.is_focused(window) && state.active_field == field;
    let display_text = if is_secret && !value.is_empty() {
        "•".repeat(value.chars().count())
    } else {
        value.to_string()
    };

    rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_1())
        .child(
            rtl::text_dir(
                is_rtl,
                div()
                    .w_full()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.muted),
            )
            .child(label),
        )
        .child(
            div()
                .id(id)
                .w_full()
                .px_3()
                .py_2()
                .rounded(px(8.))
                .bg(palette.input_bg)
                .border_1()
                .border_color(if active { palette.accent } else { palette.border })
                .cursor(CursorStyle::IBeam)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.keyring_view.active_field = field;
                        window.focus(&this.keyring_view.focus);
                        cx.notify();
                    }),
                )
                .child(widgets::text_input_content(
                    &display_text,
                    placeholder,
                    active,
                    state.caret_visible,
                    is_ltr,
                    is_rtl,
                    &palette,
                )),
        )
}

pub fn filter_credentials<'a>(
    entries: &'a [CredentialEntry],
    search: &str,
) -> Vec<&'a CredentialEntry> {
    let query = search.trim().to_lowercase();
    entries
        .iter()
        .filter(|e| {
            query.is_empty()
                || e.name.to_lowercase().contains(&query)
                || e.url.to_lowercase().contains(&query)
                || e.username.to_lowercase().contains(&query)
        })
        .collect()
}

pub fn render_keyring_dialog(
    state: &KeyringViewState,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let mut root = div()
        .id("keyring-root")
        .track_focus(&state.focus)
        .w_full()
        .flex()
        .flex_col()
        .gap_3()
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
            let is_search = this.keyring_view.active_field == KeyringField::Search;
            if !is_search && !this.keyring_view.show_form {
                return;
            }
            let ks = &event.keystroke;
            let pasted = if ((ks.modifiers.control && !ks.modifiers.alt) || ks.modifiers.platform)
                && ks.key.eq_ignore_ascii_case("v")
            {
                cx.read_from_clipboard().and_then(|i| i.text())
            } else {
                None
            };
            let target = match this.keyring_view.active_field {
                KeyringField::Search => &mut this.keyring_view.search,
                KeyringField::Name => &mut this.keyring_view.name_input,
                KeyringField::Url => &mut this.keyring_view.url_input,
                KeyringField::Username => &mut this.keyring_view.username_input,
                KeyringField::Password => &mut this.keyring_view.password_input,
            };
            match apply_text_keystroke(target, ks, pasted.as_deref(), false) {
                TextKeyAction::Changed | TextKeyAction::Cleared => {
                    cx.stop_propagation();
                    cx.notify();
                }
                _ => {}
            }
        }));

    let search_focused = state.focus.is_focused(window) && state.active_field == KeyringField::Search;
    let search_box = rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .min_h(px(36.))
            .px_3()
            .py_1p5()
            .rounded(px(8.))
            .bg(palette.input_bg)
            .border_1()
            .border_color(if search_focused {
                palette.accent
            } else {
                palette.border
            })
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .cursor(CursorStyle::IBeam),
    )
    .id("keyring-search-input")
    .on_mouse_down(
        MouseButton::Left,
        cx.listener(|this, _, window, cx| {
            this.keyring_view.active_field = KeyringField::Search;
            window.focus(&this.keyring_view.focus);
            cx.notify();
        }),
    )
    .child(widgets::fluent_icon(
        widgets::icons::SEARCH,
        13.0,
        palette.muted,
    ))
    .child(
        div().flex_1().min_w(px(0.)).child(widgets::text_input_content(
            &state.search,
            strings.keyring_search_placeholder,
            search_focused,
            state.caret_visible,
            false,
            is_rtl,
            &palette,
        )),
    )
    .when(!state.search.is_empty(), |row| {
        row.child(widgets::icon_button_glyph(
            "keyring-search-clear",
            widgets::icons::DISMISS,
            12.0,
            &palette,
            true,
            cx.listener(|this, _, _, cx| {
                this.keyring_view.search.clear();
                cx.notify();
            }),
        ))
    });

    root = root.child(
        rtl::align_start(
            is_rtl,
            div()
                .w_full()
                .p_3()
                .rounded(px(12.))
                .bg(palette.elevated_bg)
                .border_1()
                .border_color(palette.border)
                .flex()
                .flex_col()
                .gap_3(),
        )
        .child(search_box)
        .child(
            widgets::secondary_button(
                "keyring-add-btn",
                "",
                &palette,
                true,
                cx.listener(|this, _, window, cx| {
                    this.keyring_view.open_new_form();
                    window.focus(&this.keyring_view.focus);
                    cx.notify();
                }),
            )
            .child(
                rtl::row_dir(is_rtl, div().flex().items_center().gap_1p5())
                    .child(widgets::fluent_icon(
                        widgets::icons::ADD,
                        14.0,
                        palette.text,
                    ))
                    .child(strings.keyring_add),
            ),
        ),
    );

    if state.show_form {
        let can_save = !state.name_input.trim().is_empty() || !state.username_input.trim().is_empty();
        root = root.child(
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
                    .gap_3(),
            )
            .child(render_keyring_field_box(
                "keyring-name-input",
                KeyringField::Name,
                strings.keyring_name_label,
                &state.name_input,
                strings.keyring_name_placeholder,
                false,
                false,
                state,
                is_rtl,
                palette,
                window,
                cx,
            ))
            .child(render_keyring_field_box(
                "keyring-url-input",
                KeyringField::Url,
                strings.keyring_url_label,
                &state.url_input,
                strings.keyring_url_placeholder,
                true,
                false,
                state,
                is_rtl,
                palette,
                window,
                cx,
            ))
            .child(render_keyring_field_box(
                "keyring-user-input",
                KeyringField::Username,
                strings.username_label,
                &state.username_input,
                strings.username_placeholder,
                true,
                false,
                state,
                is_rtl,
                palette,
                window,
                cx,
            ))
            .child(render_keyring_field_box(
                "keyring-pass-input",
                KeyringField::Password,
                strings.password_label,
                &state.password_input,
                strings.password_placeholder,
                true,
                true,
                state,
                is_rtl,
                palette,
                window,
                cx,
            ))
            .child(
                rtl::row_dir(is_rtl, div().w_full().flex().items_center().gap_2())
                    .child(widgets::primary_button(
                        "keyring-save-btn",
                        strings.action_save,
                        &palette,
                        can_save,
                        cx.listener(|this, _, _, cx| {
                            let entry = CredentialEntry {
                                id: this.keyring_view.editing_id.clone().unwrap_or_default(),
                                name: this.keyring_view.name_input.trim().to_string(),
                                url: this.keyring_view.url_input.trim().to_string(),
                                username: this.keyring_view.username_input.trim().to_string(),
                                password: this.keyring_view.password_input.clone(),
                            };
                            this.save_credential(entry, cx);
                        }),
                    ))
                    .child(widgets::secondary_button(
                        "keyring-cancel-btn",
                        strings.action_cancel,
                        &palette,
                        true,
                        cx.listener(|this, _, _, cx| {
                            this.keyring_view.show_form = false;
                            cx.notify();
                        }),
                    )),
            ),
        );
    }

    let filtered = filter_credentials(&state.entries, &state.search);

    if filtered.is_empty() {
        let is_search_empty = !state.search.trim().is_empty();
        let (empty_glyph, empty_label) = if is_search_empty {
            (widgets::icons::SEARCH, strings.no_search_results)
        } else {
            (widgets::icons::KEY, strings.keyring_empty)
        };
        root = root.child(
            div()
                .w_full()
                .p_6()
                .rounded(px(12.))
                .bg(palette.card_bg)
                .border_1()
                .border_color(palette.border)
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .child(widgets::fluent_icon(empty_glyph, 24.0, palette.muted))
                .child(
                    div()
                        .text_sm()
                        .text_center()
                        .text_color(palette.muted)
                        .child(empty_label),
                ),
        );
    } else {
        let mut list = div().w_full().flex().flex_col().gap_2();
        for (ix, entry) in filtered.iter().enumerate() {
            let entry_for_edit = (*entry).clone();
            let id_for_del = entry.id.clone();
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
                        .rounded(px(10.))
                        .bg(palette.card_bg)
                        .border_1()
                        .border_color(palette.border),
                )
                .id(("keyring-entry", ix))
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
                                .text_color(palette.text),
                        )
                        .child(entry.name.clone()),
                    )
                    .when(!entry.url.is_empty(), |col| {
                        col.child(rtl::ltr_chip(entry.url.clone(), palette.muted).text_xs())
                    }),
                )
                .child(
                    rtl::row_dir(is_rtl, div().flex().items_center().gap_1().flex_shrink_0())
                        .child(widgets::icon_button_glyph(
                            ("keyring-edit", ix),
                            widgets::icons::EDIT,
                            13.0,
                            &palette,
                            true,
                            cx.listener(move |this, _, window, cx| {
                                this.keyring_view.open_edit_form(&entry_for_edit);
                                window.focus(&this.keyring_view.focus);
                                cx.notify();
                            }),
                        ))
                        .child(widgets::icon_button_glyph(
                            ("keyring-del", ix),
                            widgets::icons::DELETE,
                            13.0,
                            &palette,
                            true,
                            cx.listener(move |this, _, _, cx| {
                                this.delete_credential(&id_for_del, cx);
                            }),
                        )),
                ),
            );
        }
        root = root.child(list);
    }

    let card = widgets::winui_dialog_shell(
        498.0,
        620.0,
        strings.keyring_title,
        None,
        "keyring-dialog-close-btn",
        is_rtl,
        &palette,
        cx.listener(|this, _, _, cx| {
            this.close_info_modals(cx);
        }),
        root.into_any_element(),
        None,
    );

    widgets::modal_backdrop(
        "keyring-modal-backdrop",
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
    use gpui::{Keystroke, Modifiers};

    #[test]
    fn filter_credentials_matches_name_url_and_username_case_insensitively() {
        let entries = vec![
            CredentialEntry {
                id: "1".to_string(),
                name: "YouTube Premium".to_string(),
                url: "https://youtube.com".to_string(),
                username: "alice@example.com".to_string(),
                password: "secret".to_string(),
            },
            CredentialEntry {
                id: "2".to_string(),
                name: "Vimeo Pro".to_string(),
                url: "https://vimeo.com".to_string(),
                username: "bob".to_string(),
                password: "secret".to_string(),
            },
        ];

        assert_eq!(filter_credentials(&entries, "").len(), 2);
        assert_eq!(filter_credentials(&entries, "YOUTUBE").len(), 1);
        assert_eq!(filter_credentials(&entries, "vimeo.com")[0].id, "2");
        assert_eq!(filter_credentials(&entries, "ALICE")[0].id, "1");
        assert!(filter_credentials(&entries, "nonexistent").is_empty());

        let mut search = String::new();
        let ks = Keystroke {
            modifiers: Modifiers::none(),
            key: "y".to_string(),
            key_char: Some("y".to_string()),
        };
        assert_eq!(
            apply_text_keystroke(&mut search, &ks, None, false),
            TextKeyAction::Changed
        );
        assert_eq!(search, "y");
    }
}
