use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DuplicateReason {
    Active,
    Saved,
    RepeatedInRequest,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateDownload {
    pub url: String,
    pub reason: DuplicateReason,
    pub path: Option<PathBuf>,
}

pub fn find_duplicates<F>(
    urls: &[String],
    active_urls: &HashSet<String>,
    saved_files: &HashMap<String, PathBuf>,
    mut file_exists: F,
) -> Vec<DuplicateDownload>
where
    F: FnMut(&Path) -> bool,
{
    let mut seen: HashSet<&str> = HashSet::with_capacity(urls.len());
    let mut recorded: HashSet<&str> = HashSet::new();
    let mut duplicates = Vec::new();

    for url in urls {
        let key = url.as_str();
        if !seen.insert(key) {
            if recorded.insert(key) {
                duplicates.push(DuplicateDownload {
                    url: url.clone(),
                    reason: DuplicateReason::RepeatedInRequest,
                    path: None,
                });
            }
            continue;
        }

        if active_urls.contains(key) {
            recorded.insert(key);
            duplicates.push(DuplicateDownload {
                url: url.clone(),
                reason: DuplicateReason::Active,
                path: None,
            });
        } else if let Some(saved_path) = saved_files.get(key)
            && file_exists(saved_path)
        {
            recorded.insert(key);
            duplicates.push(DuplicateDownload {
                url: url.clone(),
                reason: DuplicateReason::Saved,
                path: Some(saved_path.clone()),
            });
        }
    }

    duplicates
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_active_saved_and_repeated_preserving_order() {
        let urls = vec![
            "https://example.com/active".to_string(),
            "https://example.com/saved-exists".to_string(),
            "https://example.com/saved-deleted".to_string(),
            "https://example.com/repeated".to_string(),
            "https://example.com/repeated".to_string(),
            "https://example.com/repeated".to_string(),
            "https://example.com/active".to_string(),
            "https://example.com/fresh".to_string(),
        ];

        let active_urls = HashSet::from(["https://example.com/active".to_string()]);
        let saved_files = HashMap::from([
            (
                "https://example.com/saved-exists".to_string(),
                PathBuf::from("C:/downloads/exists.mp4"),
            ),
            (
                "https://example.com/saved-deleted".to_string(),
                PathBuf::from("C:/downloads/deleted.mp4"),
            ),
            (
                "https://example.com/active".to_string(),
                PathBuf::from("C:/downloads/active.mp4"),
            ),
        ]);

        let mut checked_paths = Vec::new();
        let result = find_duplicates(&urls, &active_urls, &saved_files, |path| {
            checked_paths.push(path.to_path_buf());
            path == Path::new("C:/downloads/exists.mp4")
        });

        assert_eq!(
            result,
            vec![
                DuplicateDownload {
                    url: "https://example.com/active".to_string(),
                    reason: DuplicateReason::Active,
                    path: None,
                },
                DuplicateDownload {
                    url: "https://example.com/saved-exists".to_string(),
                    reason: DuplicateReason::Saved,
                    path: Some(PathBuf::from("C:/downloads/exists.mp4")),
                },
                DuplicateDownload {
                    url: "https://example.com/repeated".to_string(),
                    reason: DuplicateReason::RepeatedInRequest,
                    path: None,
                },
            ]
        );

        // Active URL should not trigger file_exists; each unique saved URL checked at most once.
        assert_eq!(
            checked_paths,
            vec![
                PathBuf::from("C:/downloads/exists.mp4"),
                PathBuf::from("C:/downloads/deleted.mp4"),
            ]
        );
    }

    #[test]
    fn empty_input_returns_empty() {
        let result = find_duplicates(&[], &HashSet::new(), &HashMap::new(), |_| true);
        assert!(result.is_empty());
    }
}
