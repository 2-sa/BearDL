use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchFileEntry {
    pub url: String,
    pub suggested_save_folder: Option<PathBuf>,
    pub suggested_filename: Option<String>,
}

fn clean_field(s: &str) -> &str {
    s.trim().trim_matches('"').trim()
}

pub fn parse_batch_content(content: &str) -> Vec<BatchFileEntry> {
    let content = content.strip_prefix('\u{FEFF}').unwrap_or(content);
    let mut entries = Vec::new();

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let parts: Vec<&str> = trimmed.split('|').collect();
        if parts.len() > 3 {
            continue;
        }

        let raw_url = clean_field(parts[0]);
        let Ok(parsed) = url::Url::parse(raw_url) else {
            continue;
        };
        if !matches!(parsed.scheme(), "http" | "https")
            || parsed.host_str().is_none_or(str::is_empty)
        {
            continue;
        }

        let suggested_save_folder = parts
            .get(1)
            .map(|s| clean_field(s))
            .filter(|s| !s.is_empty())
            .map(expand_home_tilde)
            .filter(|p| p.is_absolute());

        let suggested_filename = parts
            .get(2)
            .map(|s| clean_field(s))
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        entries.push(BatchFileEntry {
            url: raw_url.to_string(),
            suggested_save_folder,
            suggested_filename,
        });
    }

    entries
}

fn expand_home_tilde(raw: &str) -> PathBuf {
    if raw == "~" {
        return dirs::home_dir().unwrap_or_else(|| PathBuf::from("~"));
    }
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\"))
        && let Some(home) = dirs::home_dir()
    {
        return home.join(rest);
    }
    PathBuf::from(raw)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct M3uFile {
    pub title: String,
    pub entries: Vec<String>,
}

impl M3uFile {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            entries: Vec::new(),
        }
    }

    pub fn add_path(&mut self, base_dir: Option<&Path>, file_path: &Path) {
        let resolved = match base_dir {
            Some(base) => compute_relative_path(base, file_path),
            None => file_path.to_path_buf(),
        };
        self.entries.push(resolved.to_string_lossy().into_owned());
    }

    pub fn build_content(&self) -> String {
        let mut out = String::from("#EXTM3U\n");
        if !self.title.is_empty() {
            out.push_str(&format!("#PLAYLIST:{}\n", self.title));
        }
        for entry in &self.entries {
            out.push_str(entry);
            out.push('\n');
        }
        out
    }

    pub fn write_to_path(&self, path: &Path) -> Result<PathBuf, CoreError> {
        let target = ensure_m3u_extension(path);
        if let Some(parent) = target.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&target, self.build_content())?;
        Ok(target)
    }
}

fn ensure_m3u_extension(path: &Path) -> PathBuf {
    let has_m3u = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("m3u"));
    if has_m3u {
        return path.to_path_buf();
    }
    let mut os: OsString = path.as_os_str().to_os_string();
    os.push(".m3u");
    PathBuf::from(os)
}

fn compute_relative_path(base: &Path, target: &Path) -> PathBuf {
    if let Ok(stripped) = target.strip_prefix(base) {
        return stripped.to_path_buf();
    }

    let base_components: Vec<Component<'_>> = base.components().collect();
    let target_components: Vec<Component<'_>> = target.components().collect();

    let mut common = 0;
    while common < base_components.len()
        && common < target_components.len()
        && base_components[common] == target_components[common]
    {
        common += 1;
    }

    if common == 0 {
        return target.to_path_buf();
    }

    let mut rel = PathBuf::new();
    for comp in &base_components[common..] {
        if matches!(comp, Component::Normal(_)) {
            rel.push("..");
        } else if matches!(comp, Component::ParentDir) {
            return target.to_path_buf();
        }
    }
    for comp in &target_components[common..] {
        rel.push(comp.as_os_str());
    }
    rel
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn parses_batch_content_with_bom_comments_and_columns() {
        let content = "\u{FEFF}# Batch downloads\n\n  https://www.youtube.com/watch?v=abc123  \nhttps://example.com/v1 | C:\\Videos | custom_name\nhttps://example.com/v2 |   | only_name\nhttps://example.com/v3 | C:\\DirOnly\nnot-a-url | C:\\Bad\nftp://example.com/file\nhttps://too.many/cols | a | b | c\n";
        let entries = parse_batch_content(content);
        assert_eq!(entries.len(), 4);

        assert_eq!(
            entries[0],
            BatchFileEntry {
                url: "https://www.youtube.com/watch?v=abc123".to_string(),
                suggested_save_folder: None,
                suggested_filename: None,
            }
        );
        assert_eq!(
            entries[1],
            BatchFileEntry {
                url: "https://example.com/v1".to_string(),
                suggested_save_folder: Some(PathBuf::from(r"C:\Videos")),
                suggested_filename: Some("custom_name".to_string()),
            }
        );
        assert_eq!(
            entries[2],
            BatchFileEntry {
                url: "https://example.com/v2".to_string(),
                suggested_save_folder: None,
                suggested_filename: Some("only_name".to_string()),
            }
        );
        assert_eq!(
            entries[3],
            BatchFileEntry {
                url: "https://example.com/v3".to_string(),
                suggested_save_folder: Some(PathBuf::from(r"C:\DirOnly")),
                suggested_filename: None,
            }
        );
    }

    #[test]
    fn parses_quoted_fields_spaces_tilde_and_rejects_relative_folders() {
        let content = concat!(
            "\"  https://example.com/quoted  \" | \"  C:\\Users\\My User\\Saved Videos  \" | \"  my clip  \"\n",
            "https://example.com/rel | relative\\folder | kept_name\n",
            "https://example.com/home-only | ~\n",
            "https://example.com/home-slash | ~/Videos/Clips\n",
            "https://example.com/home-backslash | ~\\Downloads\\Sub\n",
        );

        let entries = parse_batch_content(content);
        assert_eq!(entries.len(), 5);

        assert_eq!(
            entries[0],
            BatchFileEntry {
                url: "https://example.com/quoted".to_string(),
                suggested_save_folder: Some(PathBuf::from(r"C:\Users\My User\Saved Videos")),
                suggested_filename: Some("my clip".to_string()),
            }
        );

        assert_eq!(
            entries[1],
            BatchFileEntry {
                url: "https://example.com/rel".to_string(),
                suggested_save_folder: None,
                suggested_filename: Some("kept_name".to_string()),
            }
        );

        if let Some(home) = dirs::home_dir() {
            assert_eq!(entries[2].suggested_save_folder, Some(home.clone()));
            assert_eq!(
                entries[3].suggested_save_folder,
                Some(home.join("Videos/Clips"))
            );
            assert_eq!(
                entries[4].suggested_save_folder,
                Some(home.join(r"Downloads\Sub"))
            );
        }
    }

    #[test]
    fn m3u_builds_relative_and_absolute_paths_and_writes_extension() {
        let mut m3u = M3uFile::new("قائمة التشغيل");
        let base = Path::new(r"C:\Downloads");
        m3u.add_path(Some(base), Path::new(r"C:\Downloads\track01.mp3"));
        m3u.add_path(None, Path::new(r"D:\Music\track02.mp3"));

        assert_eq!(
            m3u.build_content(),
            "#EXTM3U\n#PLAYLIST:قائمة التشغيل\ntrack01.mp3\nD:\\Music\\track02.mp3\n"
        );

        let dir = tempdir().unwrap();
        let target_no_ext = dir.path().join("playlist.v1");
        let written_path = m3u.write_to_path(&target_no_ext).unwrap();
        assert_eq!(written_path, dir.path().join("playlist.v1.m3u"));
        let disk_content = std::fs::read_to_string(&written_path).unwrap();
        assert_eq!(disk_content, m3u.build_content());

        let target_with_ext = dir.path().join("existing.M3U");
        let written_existing = m3u.write_to_path(&target_with_ext).unwrap();
        assert_eq!(written_existing, target_with_ext);
    }
}
