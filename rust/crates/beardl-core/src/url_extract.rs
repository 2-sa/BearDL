/// Extracts the first `http://` or `https://` URL from arbitrary pasted or shared text,
/// stripping Unicode BiDi isolates/markers and trailing sentence punctuation while keeping
/// balanced parentheses (e.g., Wikipedia links).
pub fn extract_http_url(input: &str) -> Option<String> {
    let cleaned: String = input.chars().filter(|c| !is_bidi_control(*c)).collect();

    for token in cleaned.split_whitespace() {
        let lower = token.to_ascii_lowercase();
        let Some(idx) = lower.find("https://").or_else(|| lower.find("http://")) else {
            continue;
        };

        let trimmed = trim_url_boundaries_preserving_parens(&token[idx..]);
        if is_valid_http_url(trimmed) {
            return Some(trimmed.to_string());
        }
    }

    None
}

fn is_bidi_control(ch: char) -> bool {
    matches!(
        ch,
        '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}'
    )
}

fn trim_url_boundaries_preserving_parens(mut s: &str) -> &str {
    if let Some(stop) = s.find(['"', '\'', '<', '>', '\r', '\n']) {
        s = &s[..stop];
    }

    loop {
        let before = s;
        s = s.trim_end_matches(['.', ',', ';', '!', '?', ':', '،', '؛', '»', '«', ']', '}']);
        if s.ends_with(')') {
            let open = s.chars().filter(|&c| c == '(').count();
            let close = s.chars().filter(|&c| c == ')').count();
            if close > open {
                s = &s[..s.len() - 1];
            }
        }
        if s == before {
            break;
        }
    }
    s
}

fn is_valid_http_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let rest = if lower.starts_with("https://") {
        &url[8..]
    } else if lower.starts_with("http://") {
        &url[7..]
    } else {
        return false;
    };

    let host_port = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host_port
        .rsplit('@')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("");
    !host.is_empty() && !host.contains(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_plain_url() {
        assert_eq!(
            extract_http_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
            Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string())
        );
    }

    #[test]
    fn extracts_url_from_arabic_share_text_with_bidi_and_punctuation() {
        let shared =
            "شاهد هذا المقطع الرائع: \u{2066}https://vt.tiktok.com/ZSN12345/\u{2069}، يعجبك!";
        assert_eq!(
            extract_http_url(shared),
            Some("https://vt.tiktok.com/ZSN12345/".to_string())
        );
    }

    #[test]
    fn preserves_balanced_parentheses_and_trims_unmatched() {
        let wiki = "(انظر https://en.wikipedia.org/wiki/Rust_(programming_language)).";
        assert_eq!(
            extract_http_url(wiki),
            Some("https://en.wikipedia.org/wiki/Rust_(programming_language)".to_string())
        );
    }

    #[test]
    fn rejects_non_url_text() {
        assert_eq!(extract_http_url("مرحبا بك في البرنامج"), None);
        assert_eq!(extract_http_url("https://"), None);
    }
}
