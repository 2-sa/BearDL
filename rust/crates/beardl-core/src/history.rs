use crate::error::CoreError;
use crate::models::HistoryLength;
use chrono::{DateTime, Duration, TimeZone, Utc};
use rusqlite::{Connection, params, params_from_iter};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

const GET_SAVED_FILES_CHUNK_SIZE: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoricDownload {
    pub url: String,
    pub title: String,
    pub path: PathBuf,
    pub downloaded_on: DateTime<Utc>,
}

impl HistoricDownload {
    pub fn exists_on_disk(&self) -> bool {
        self.path.exists()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum HistorySort {
    #[default]
    Newest,
    Oldest,
}

pub struct HistoryStore {
    conn: Mutex<Connection>,
    db_path: PathBuf,
}

impl HistoryStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, CoreError> {
        let db_path = path.as_ref().to_path_buf();
        if let Some(parent) = db_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }

        let conn = Connection::open(&db_path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA busy_timeout = 5000;
             CREATE TABLE IF NOT EXISTS history (
                 url TEXT PRIMARY KEY,
                 title TEXT NOT NULL,
                 path TEXT NOT NULL,
                 downloadedOn INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_history_url ON history(url);",
        )?;

        Ok(Self {
            conn: Mutex::new(conn),
            db_path,
        })
    }

    pub fn default_db_path() -> PathBuf {
        crate::config::default_data_dir().join("history.db")
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    fn lock_conn(&self) -> Result<MutexGuard<'_, Connection>, CoreError> {
        self.conn
            .lock()
            .map_err(|err| CoreError::DatabaseError(format!("History database lock poisoned: {err}")))
    }

    pub fn upsert(&self, item: &HistoricDownload) -> Result<(), CoreError> {
        let conn = self.lock_conn()?;
        let path_str = item.path.to_string_lossy();
        let ts_millis = item.downloaded_on.timestamp_millis();
        conn.execute(
            "INSERT OR REPLACE INTO history (url, title, path, downloadedOn) VALUES (?1, ?2, ?3, ?4)",
            params![item.url, item.title, path_str.as_ref(), ts_millis],
        )?;
        Ok(())
    }

    pub fn remove(&self, url: &str) -> Result<(), CoreError> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM history WHERE url = ?1", params![url])?;
        Ok(())
    }

    pub fn clear(&self) -> Result<(), CoreError> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM history", [])?;
        Ok(())
    }

    pub fn list(&self, query: &str, sort: HistorySort) -> Result<Vec<HistoricDownload>, CoreError> {
        let conn = self.lock_conn()?;
        let order_sql = match sort {
            HistorySort::Newest => "DESC",
            HistorySort::Oldest => "ASC",
        };
        let sql = format!(
            "SELECT url, title, path, downloadedOn FROM history ORDER BY downloadedOn {order_sql}"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map([], |row| {
            let url: String = row.get(0)?;
            let title: String = row.get(1)?;
            let path: String = row.get(2)?;
            let ts_millis: i64 = row.get(3)?;
            let downloaded_on = Utc
                .timestamp_millis_opt(ts_millis)
                .single()
                .unwrap_or(DateTime::<Utc>::UNIX_EPOCH);
            Ok(HistoricDownload {
                url,
                title,
                path: PathBuf::from(path),
                downloaded_on,
            })
        })?;

        let needle = query.trim().to_lowercase();
        let mut items = Vec::new();
        for row in rows {
            let item = row?;
            if needle.is_empty()
                || item.title.to_lowercase().contains(&needle)
                || item.url.to_lowercase().contains(&needle)
            {
                items.push(item);
            }
        }
        Ok(items)
    }

    pub fn prune(&self, retention: HistoryLength) -> Result<usize, CoreError> {
        let conn = self.lock_conn()?;
        let deleted = match retention {
            HistoryLength::Never => conn.execute("DELETE FROM history", [])?,
            HistoryLength::Forever => 0,
            _ => {
                let days = retention.days().unwrap_or(0);
                let cutoff_millis = (Utc::now() - Duration::days(days)).timestamp_millis();
                conn.execute(
                    "DELETE FROM history WHERE downloadedOn < ?1",
                    params![cutoff_millis],
                )?
            }
        };
        Ok(deleted)
    }

    pub fn get_saved_files(&self, urls: &[String]) -> Result<HashMap<String, PathBuf>, CoreError> {
        let mut seen = HashSet::new();
        let unique_urls: Vec<&str> = urls
            .iter()
            .map(String::as_str)
            .filter(|u| !u.is_empty() && seen.insert(*u))
            .collect();

        if unique_urls.is_empty() {
            return Ok(HashMap::new());
        }

        let conn = self.lock_conn()?;
        let mut saved = HashMap::new();

        for chunk in unique_urls.chunks(GET_SAVED_FILES_CHUNK_SIZE) {
            let placeholders = (1..=chunk.len())
                .map(|i| format!("?{i}"))
                .collect::<Vec<_>>()
                .join(", ");
            let sql = format!("SELECT url, path FROM history WHERE url IN ({placeholders})");
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map(params_from_iter(chunk.iter().copied()), |row| {
                let url: String = row.get(0)?;
                let path: String = row.get(1)?;
                Ok((url, PathBuf::from(path)))
            })?;
            for row in rows {
                let (url, path) = row?;
                saved.insert(url, path);
            }
        }

        Ok(saved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn history_store_is_send_and_sync() {
        assert_send_sync::<HistoryStore>();
    }

    #[test]
    fn upsert_list_sort_search_remove_clear() {
        let dir = tempdir().unwrap();
        let store = HistoryStore::open(dir.path().join("nested").join("history.db")).unwrap();

        let t1 = Utc::now() - Duration::hours(3);
        let t2 = Utc::now() - Duration::hours(2);
        let t3 = Utc::now() - Duration::hours(1);

        let file_on_disk = dir.path().join("video1.mp4");
        std::fs::write(&file_on_disk, b"data").unwrap();

        let item1 = HistoricDownload {
            url: "https://example.com/1".to_string(),
            title: "First Video".to_string(),
            path: file_on_disk.clone(),
            downloaded_on: t1,
        };
        let item2 = HistoricDownload {
            url: "https://example.com/2".to_string(),
            title: "درس برمجة Rust".to_string(),
            path: dir.path().join("missing.mp4"),
            downloaded_on: t2,
        };
        let item3 = HistoricDownload {
            url: "https://example.com/special-clip".to_string(),
            title: "Third Clip".to_string(),
            path: dir.path().join("clip.mp4"),
            downloaded_on: t3,
        };

        store.upsert(&item1).unwrap();
        store.upsert(&item2).unwrap();
        store.upsert(&item3).unwrap();

        assert!(item1.exists_on_disk());
        assert!(!item2.exists_on_disk());

        let newest = store.list("", HistorySort::Newest).unwrap();
        assert_eq!(newest.len(), 3);
        assert_eq!(newest[0].url, item3.url);
        assert_eq!(newest[1].url, item2.url);
        assert_eq!(newest[2].url, item1.url);

        let oldest = store.list("", HistorySort::Oldest).unwrap();
        assert_eq!(oldest[0].url, item1.url);
        assert_eq!(oldest[1].url, item2.url);
        assert_eq!(oldest[2].url, item3.url);

        // Case-insensitive title & url search
        let by_title = store.list("RUST", HistorySort::Newest).unwrap();
        assert_eq!(by_title.len(), 1);
        assert_eq!(by_title[0].url, item2.url);

        let by_url = store.list("SPECIAL-CLIP", HistorySort::Newest).unwrap();
        assert_eq!(by_url.len(), 1);
        assert_eq!(by_url[0].url, item3.url);

        // Upsert replaces existing row by url
        let updated_item1 = HistoricDownload {
            title: "Updated First Video".to_string(),
            downloaded_on: Utc::now(),
            ..item1.clone()
        };
        store.upsert(&updated_item1).unwrap();
        let after_upsert = store.list("Updated First", HistorySort::Newest).unwrap();
        assert_eq!(after_upsert.len(), 1);
        assert_eq!(after_upsert[0].url, item1.url);
        assert_eq!(store.list("", HistorySort::Newest).unwrap().len(), 3);

        // Remove & Clear
        store.remove(&item2.url).unwrap();
        assert_eq!(store.list("", HistorySort::Newest).unwrap().len(), 2);

        store.clear().unwrap();
        assert!(store.list("", HistorySort::Newest).unwrap().is_empty());
    }

    #[test]
    fn prune_respects_retention_modes() {
        let dir = tempdir().unwrap();
        let store = HistoryStore::open(dir.path().join("history.db")).unwrap();

        let recent = HistoricDownload {
            url: "https://example.com/recent".to_string(),
            title: "Recent".to_string(),
            path: dir.path().join("recent.mp4"),
            downloaded_on: Utc::now() - Duration::days(2),
        };
        let old = HistoricDownload {
            url: "https://example.com/old".to_string(),
            title: "Old".to_string(),
            path: dir.path().join("old.mp4"),
            downloaded_on: Utc::now() - Duration::days(10),
        };

        store.upsert(&recent).unwrap();
        store.upsert(&old).unwrap();

        // Forever deletes nothing
        assert_eq!(store.prune(HistoryLength::Forever).unwrap(), 0);
        assert_eq!(store.list("", HistorySort::Newest).unwrap().len(), 2);

        // OneWeek removes only the 10-day-old item
        assert_eq!(store.prune(HistoryLength::OneWeek).unwrap(), 1);
        let remaining = store.list("", HistorySort::Newest).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].url, recent.url);

        // Never clears everything
        assert_eq!(store.prune(HistoryLength::Never).unwrap(), 1);
        assert!(store.list("", HistorySort::Newest).unwrap().is_empty());
    }

    #[test]
    fn get_saved_files_batches_more_than_256_urls() {
        let dir = tempdir().unwrap();
        let store = HistoryStore::open(dir.path().join("history.db")).unwrap();

        let now = Utc::now();
        let mut query_urls = Vec::new();
        for i in 0..320 {
            let url = format!("https://example.com/watch?v={i}");
            if i % 3 == 0 {
                store
                    .upsert(&HistoricDownload {
                        url: url.clone(),
                        title: format!("Video {i}"),
                        path: dir.path().join(format!("video_{i}.mp4")),
                        downloaded_on: now,
                    })
                    .unwrap();
            }
            query_urls.push(url.clone());
            // Inject duplicates and empty URLs to test deduplication
            if i % 10 == 0 {
                query_urls.push(url);
                query_urls.push(String::new());
            }
        }

        let saved = store.get_saved_files(&query_urls).unwrap();
        let expected_count = (0..320).filter(|i| i % 3 == 0).count();
        assert_eq!(saved.len(), expected_count);
        assert_eq!(
            saved.get("https://example.com/watch?v=0"),
            Some(&dir.path().join("video_0.mp4"))
        );
        assert_eq!(
            saved.get("https://example.com/watch?v=318"),
            Some(&dir.path().join("video_318.mp4"))
        );
        assert!(!saved.contains_key("https://example.com/watch?v=1"));
    }
}
