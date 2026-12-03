use gpui::Keystroke;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKeyAction {
    Ignored,
    Changed,
    Cleared,
    Submit,
}

/// Applies a GPUI keystroke (including Ctrl/Cmd+V paste, Backspace, Escape, Enter, and AltGr)
/// to a single-line text buffer.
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
        }
        return TextKeyAction::Ignored;
    }

    if keystroke.modifiers.alt && !is_alt_gr {
        return TextKeyAction::Ignored;
    }

    match keystroke.key.as_str() {
        "enter" | "return" => {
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
        "backspace" => {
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
    }
}
