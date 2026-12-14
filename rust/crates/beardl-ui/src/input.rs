use gpui::Keystroke;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKeyAction {
    Ignored,
    Changed,
    Cleared,
    Submit,
}

fn delete_last_word(text: &mut String) -> bool {
    if text.is_empty() {
        return false;
    }
    while text.chars().next_back().is_some_and(char::is_whitespace) {
        text.pop();
    }
    while text
        .chars()
        .next_back()
        .is_some_and(|ch| !ch.is_whitespace())
    {
        text.pop();
    }
    true
}

/// Applies a GPUI keystroke (including typing, Backspace, Delete, Ctrl+Backspace word delete,
/// Ctrl/Cmd+V paste, Ctrl/Cmd+A/U clear, Escape, Enter, and AltGr) to a single-line text buffer.
pub fn apply_text_keystroke(
    text: &mut String,
    keystroke: &Keystroke,
    pasted: Option<&str>,
    allow_submit: bool,
) -> TextKeyAction {
    let is_alt_gr = keystroke.modifiers.control && keystroke.modifiers.alt;
    let is_command_mod =
        (keystroke.modifiers.control && !keystroke.modifiers.alt) || keystroke.modifiers.platform;

    if is_command_mod {
        if keystroke.key.eq_ignore_ascii_case("v")
            && let Some(raw) = pasted
        {
            let cleaned = raw.replace(['\r', '\n'], "");
            if !cleaned.is_empty() {
                text.push_str(&cleaned);
                return TextKeyAction::Changed;
            }
        } else if keystroke.key.eq_ignore_ascii_case("a")
            || keystroke.key.eq_ignore_ascii_case("u")
        {
            if !text.is_empty() {
                text.clear();
                return TextKeyAction::Cleared;
            }
        } else if keystroke.key.eq_ignore_ascii_case("backspace")
            || keystroke.key.eq_ignore_ascii_case("delete")
        {
            if delete_last_word(text) {
                return TextKeyAction::Changed;
            }
        }
        return TextKeyAction::Ignored;
    }

    if keystroke.modifiers.alt && !is_alt_gr {
        return TextKeyAction::Ignored;
    }

    match keystroke.key.as_str() {
        "enter" | "return" | "kp_enter" => {
            if allow_submit {
                TextKeyAction::Submit
            } else {
                TextKeyAction::Ignored
            }
        }
        "escape" => {
            if text.is_empty() {
                TextKeyAction::Ignored
            } else {
                text.clear();
                TextKeyAction::Cleared
            }
        }
        "backspace" | "delete" => {
            if text.pop().is_some() {
                TextKeyAction::Changed
            } else {
                TextKeyAction::Ignored
            }
        }
        "space" => {
            text.push(' ');
            TextKeyAction::Changed
        }
        _ => {
            if let Some(ch_str) = keystroke.key_char.as_deref() {
                let mut appended = false;
                for ch in ch_str.chars() {
                    if !ch.is_control() {
                        text.push(ch);
                        appended = true;
                    }
                }
                if appended {
                    TextKeyAction::Changed
                } else {
                    TextKeyAction::Ignored
                }
            } else {
                TextKeyAction::Ignored
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Modifiers;

    fn ks(key: &str, key_char: Option<&str>, modifiers: Modifiers) -> Keystroke {
        Keystroke {
            modifiers,
            key: key.to_string(),
            key_char: key_char.map(str::to_string),
        }
    }

    #[test]
    fn handles_altgr_paste_bare_alt_and_submit() {
        let mut text = String::new();
        let alt_gr = Modifiers {
            control: true,
            alt: true,
            ..Default::default()
        };
        assert_eq!(
            apply_text_keystroke(&mut text, &ks("@", Some("@"), alt_gr), None, true),
            TextKeyAction::Changed
        );
        assert_eq!(text, "@");

        let bare_alt = Modifiers {
            alt: true,
            ..Default::default()
        };
        assert_eq!(
            apply_text_keystroke(&mut text, &ks("f", Some("f"), bare_alt), None, true),
            TextKeyAction::Ignored
        );

        let ctrl = Modifiers {
            control: true,
            ..Default::default()
        };
        assert_eq!(
            apply_text_keystroke(
                &mut text,
                &ks("v", None, ctrl),
                Some("user\r\n"),
                true
            ),
            TextKeyAction::Changed
        );
        assert_eq!(text, "@user");

        assert_eq!(
            apply_text_keystroke(&mut text, &ks("enter", None, Modifiers::default()), None, true),
            TextKeyAction::Submit
        );
        assert_eq!(
            apply_text_keystroke(
                &mut text,
                &ks("escape", None, Modifiers::default()),
                None,
                true
            ),
            TextKeyAction::Cleared
        );
        assert!(text.is_empty());
        assert_eq!(
            apply_text_keystroke(
                &mut text,
                &ks("escape", None, Modifiers::default()),
                None,
                true
            ),
            TextKeyAction::Ignored
        );
    }

    #[test]
    fn handles_typing_arabic_backspace_delete_and_word_delete() {
        let mut text = String::new();
        let none = Modifiers::default();
        let ctrl = Modifiers {
            control: true,
            ..Default::default()
        };

        assert_eq!(
            apply_text_keystroke(&mut text, &ks("a", Some("مرحب"), none), None, false),
            TextKeyAction::Changed
        );
        assert_eq!(
            apply_text_keystroke(&mut text, &ks("a", Some("ا"), none), None, false),
            TextKeyAction::Changed
        );
        assert_eq!(text, "مرحبا");

        assert_eq!(
            apply_text_keystroke(&mut text, &ks("space", Some(" "), none), None, false),
            TextKeyAction::Changed
        );
        assert_eq!(
            apply_text_keystroke(&mut text, &ks("b", Some("بكم"), none), None, false),
            TextKeyAction::Changed
        );
        assert_eq!(text, "مرحبا بكم");

        // Delete removes last UTF-8 char cleanly.
        assert_eq!(
            apply_text_keystroke(&mut text, &ks("delete", None, none), None, false),
            TextKeyAction::Changed
        );
        assert_eq!(text, "مرحبا بك");

        // Backspace removes previous UTF-8 char.
        assert_eq!(
            apply_text_keystroke(&mut text, &ks("backspace", None, none), None, false),
            TextKeyAction::Changed
        );
        assert_eq!(text, "مرحبا ب");

        // Ctrl+Backspace deletes the last word.
        assert_eq!(
            apply_text_keystroke(&mut text, &ks("backspace", None, ctrl), None, false),
            TextKeyAction::Changed
        );
        assert_eq!(text, "مرحبا ");

        // Ctrl+Backspace with trailing space trims space + previous word.
        assert_eq!(
            apply_text_keystroke(&mut text, &ks("backspace", None, ctrl), None, false),
            TextKeyAction::Changed
        );
        assert!(text.is_empty());

        // Backspace / Delete on empty buffer are ignored.
        assert_eq!(
            apply_text_keystroke(&mut text, &ks("backspace", None, none), None, false),
            TextKeyAction::Ignored
        );
        assert_eq!(
            apply_text_keystroke(&mut text, &ks("delete", None, none), None, false),
            TextKeyAction::Ignored
        );
        assert_eq!(
            apply_text_keystroke(&mut text, &ks("backspace", None, ctrl), None, false),
            TextKeyAction::Ignored
        );
    }

    #[test]
    fn handles_ctrl_a_clear_and_enter_submit_flag() {
        let mut text = String::from("https://example.com");
        let ctrl = Modifiers {
            control: true,
            ..Default::default()
        };
        let none = Modifiers::default();

        assert_eq!(
            apply_text_keystroke(&mut text, &ks("enter", None, none), None, false),
            TextKeyAction::Ignored
        );
        assert_eq!(
            apply_text_keystroke(&mut text, &ks("kp_enter", None, none), None, true),
            TextKeyAction::Submit
        );

        assert_eq!(
            apply_text_keystroke(&mut text, &ks("a", None, ctrl), None, true),
            TextKeyAction::Cleared
        );
        assert!(text.is_empty());
        assert_eq!(
            apply_text_keystroke(&mut text, &ks("a", None, ctrl), None, true),
            TextKeyAction::Ignored
        );

        // Ctrl+C is ignored so the global clipboard handler can process it.
        text.push_str("abc");
        assert_eq!(
            apply_text_keystroke(&mut text, &ks("c", None, ctrl), None, true),
            TextKeyAction::Ignored
        );
        assert_eq!(text, "abc");
    }
}
