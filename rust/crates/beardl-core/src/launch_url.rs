use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchTarget {
    Url(String),
    BatchFile(PathBuf),
}

pub fn parse_launch_url(raw: &str) -> Option<String> {
    let mut value = raw.trim().trim_matches('"').trim().to_string();
    const PREFIX: &str = "parabolic://";
    if value
        .get(..PREFIX.len())
        .is_some_and(|p| p.eq_ignore_ascii_case(PREFIX))
    {
        let rest = &value[PREFIX.len()..];
        if rest
            .get(..5)
            .is_some_and(|p| p.eq_ignore_ascii_case("http/"))
        {
            value = format!("http://{}", &rest[5..]);
        } else if rest
            .get(..6)
            .is_some_and(|p| p.eq_ignore_ascii_case("https/"))
        {
            value = format!("https://{}", &rest[6..]);
        } else {
            value = format!("https://{rest}");
        }
    }

    let parsed = url::Url::parse(&value).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none_or(str::is_empty) {
        return None;
    }
    Some(parsed.to_string())
}

pub fn parse_launch_args<S: AsRef<str>>(args: &[S]) -> Option<LaunchTarget> {
    for raw_arg in args {
        let arg = raw_arg.as_ref().trim().trim_matches('"').trim();
        if arg.is_empty()
            || arg.starts_with("--")
            || arg.to_ascii_lowercase().ends_with(".exe")
        {
            continue;
        }

        if let Some(url) = parse_launch_url(arg) {
            return Some(LaunchTarget::Url(url));
        }

        if arg
            .get(..7)
            .is_some_and(|p| p.eq_ignore_ascii_case("file://"))
            && let Ok(file_url) = url::Url::parse(arg)
            && file_url.scheme() == "file"
            && let Ok(path) = file_url.to_file_path()
        {
            return Some(LaunchTarget::BatchFile(path));
        }

        if arg.to_ascii_lowercase().ends_with(".txt") {
            let path = Path::new(arg);
            let resolved = if path.is_absolute() {
                path.to_path_buf()
            } else {
                std::env::current_dir()
                    .map(|cwd| cwd.join(path))
                    .unwrap_or_else(|_| path.to_path_buf())
            };
            return Some(LaunchTarget::BatchFile(resolved));
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_parabolic_and_http_launch_urls() {
        assert_eq!(
            parse_launch_url("parabolic://https/www.youtube.com/watch?v=dQw4w9WgXcQ"),
            Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string())
        );
        assert_eq!(
            parse_launch_url("PARABOLIC://http/example.com/video"),
            Some("http://example.com/video".to_string())
        );
        assert_eq!(
            parse_launch_url("parabolic://vimeo.com/123456"),
            Some("https://vimeo.com/123456".to_string())
        );
        assert_eq!(
            parse_launch_url("  \"  https://example.org/clip  \"  "),
            Some("https://example.org/clip".to_string())
        );
        assert_eq!(parse_launch_url("ftp://example.com/file"), None);
        assert_eq!(parse_launch_url("parabolic://"), None);
        assert_eq!(parse_launch_url("not a url"), None);
    }

    #[test]
    fn parses_launch_args_skipping_exe_and_flags() {
        let args = vec![
            r"C:\Program Files\BearDL\beardl-ui.exe",
            "--minimized",
            "parabolic://https/www.youtube.com/watch?v=abc",
        ];
        assert_eq!(
            parse_launch_args(&args),
            Some(LaunchTarget::Url(
                "https://www.youtube.com/watch?v=abc".to_string()
            ))
        );

        let batch_args = vec![
            "beardl-ui.exe",
            "--background",
            r"C:\Users\Test\links.txt",
        ];
        assert_eq!(
            parse_launch_args(&batch_args),
            Some(LaunchTarget::BatchFile(PathBuf::from(
                r"C:\Users\Test\links.txt"
            )))
        );

        let file_uri_args = vec!["file:///C:/Users/Test/batch.txt"];
        assert_eq!(
            parse_launch_args(&file_uri_args),
            Some(LaunchTarget::BatchFile(PathBuf::from(
                r"C:\Users\Test\batch.txt"
            )))
        );

        let spaced_txt_args = vec![
            "beardl-ui.exe",
            "\"  C:\\Users\\My User\\links.txt  \"",
        ];
        assert_eq!(
            parse_launch_args(&spaced_txt_args),
            Some(LaunchTarget::BatchFile(PathBuf::from(
                r"C:\Users\My User\links.txt"
            )))
        );

        let spaced_file_uri_args = vec!["file:///C:/Users/My%20User/batch.txt"];
        assert_eq!(
            parse_launch_args(&spaced_file_uri_args),
            Some(LaunchTarget::BatchFile(PathBuf::from(
                r"C:\Users\My User\batch.txt"
            )))
        );

        let none_args = vec!["beardl-ui.exe", "--help"];
        assert_eq!(parse_launch_args(&none_args), None);
    }
}
