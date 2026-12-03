use crate::error::CoreError;
use crate::models::DownloadRequest;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoverableDownload {
    pub id: u64,
    pub request: DownloadRequest,
    pub credential_required: bool,
}

pub struct RecoveryStore {
    conn: Mutex<Connection>,
    db_path: PathBuf,
}

impl RecoveryStore {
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
             CREATE TABLE IF NOT EXISTS recovery_queue (
                 id INTEGER PRIMARY KEY,
                 options TEXT NOT NULL,
                 credentialRequired INTEGER NOT NULL DEFAULT 0
             );",
        )?;

        Ok(Self {
            conn: Mutex::new(conn),
            db_path,
        })
    }

    pub fn default_db_path() -> PathBuf {
        crate::config::default_data_dir().join("recovery.db")
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    fn lock_conn(&self) -> Result<MutexGuard<'_, Connection>, CoreError> {
        self.conn
            .lock()
            .map_err(|err| CoreError::DatabaseError(format!("Recovery database lock poisoned: {err}")))
    }

    fn id_to_i64(id: u64) -> Result<i64, CoreError> {
        i64::try_from(id)
            .map_err(|_| CoreError::DatabaseError(format!("Recovery download id {id} exceeds SQLite INTEGER range")))
    }

    pub fn count(&self) -> Result<usize, CoreError> {
        let conn = self.lock_conn()?;
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM recovery_queue", [], |row| row.get(0))?;
        Ok(usize::try_from(count).unwrap_or(0))
    }

    pub fn add(&self, item: &RecoverableDownload) -> Result<(), CoreError> {
        let id = Self::id_to_i64(item.id)?;
        let options_json = serde_json::to_string(&item.request)
            .map_err(|err| CoreError::DatabaseError(format!("Failed to serialize download request: {err}")))?;
        let cred_flag: i64 = if item.credential_required { 1 } else { 0 };

        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT OR REPLACE INTO recovery_queue (id, options, credentialRequired) VALUES (?1, ?2, ?3)",
            params![id, options_json, cred_flag],
        )?;
        Ok(())
    }

    pub fn add_batch(&self, items: &[RecoverableDownload]) -> Result<(), CoreError> {
        if items.is_empty() {
            return Ok(());
        }

        let mut serialized = Vec::with_capacity(items.len());
        for item in items {
            let id = Self::id_to_i64(item.id)?;
            let options_json = serde_json::to_string(&item.request).map_err(|err| {
                CoreError::DatabaseError(format!("Failed to serialize download request: {err}"))
            })?;
            let cred_flag: i64 = if item.credential_required { 1 } else { 0 };
            serialized.push((id, options_json, cred_flag));
        }

        let mut conn = self.lock_conn()?;
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT OR REPLACE INTO recovery_queue (id, options, credentialRequired) VALUES (?1, ?2, ?3)",
            )?;
            for (id, options_json, cred_flag) in serialized {
                stmt.execute(params![id, options_json, cred_flag])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn replace(&self, old_ids: &[u64], items: &[RecoverableDownload]) -> Result<(), CoreError> {
        let mut old_i64 = Vec::with_capacity(old_ids.len());
        for &id in old_ids {
            old_i64.push(Self::id_to_i64(id)?);
        }

        let mut serialized = Vec::with_capacity(items.len());
        for item in items {
            let id = Self::id_to_i64(item.id)?;
            let options_json = serde_json::to_string(&item.request).map_err(|err| {
                CoreError::DatabaseError(format!("Failed to serialize download request: {err}"))
            })?;
            let cred_flag: i64 = if item.credential_required { 1 } else { 0 };
            serialized.push((id, options_json, cred_flag));
        }

        let mut conn = self.lock_conn()?;
        let tx = conn.transaction()?;
        {
            let mut del_stmt = tx.prepare("DELETE FROM recovery_queue WHERE id = ?1")?;
            for id in old_i64 {
                del_stmt.execute(params![id])?;
            }
        }
        {
            let mut ins_stmt = tx.prepare(
                "INSERT OR REPLACE INTO recovery_queue (id, options, credentialRequired) VALUES (?1, ?2, ?3)",
            )?;
            for (id, options_json, cred_flag) in serialized {
                ins_stmt.execute(params![id, options_json, cred_flag])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn remove_ids(&self, ids: &[u64]) -> Result<(), CoreError> {
        if ids.is_empty() {
            return Ok(());
        }

        let mut ids_i64 = Vec::with_capacity(ids.len());
        for &id in ids {
            ids_i64.push(Self::id_to_i64(id)?);
        }

        let mut conn = self.lock_conn()?;
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare("DELETE FROM recovery_queue WHERE id = ?1")?;
            for id in ids_i64 {
                stmt.execute(params![id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn get_all(&self) -> Result<Vec<RecoverableDownload>, CoreError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, options, credentialRequired FROM recovery_queue ORDER BY id ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let id_i64: i64 = row.get(0)?;
            let options_json: String = row.get(1)?;
            let cred_int: i64 = row.get(2)?;
            Ok((id_i64, options_json, cred_int))
        })?;

        let mut items = Vec::new();
        for row in rows {
            let (id_i64, options_json, cred_int) = row?;
            let id = u64::try_from(id_i64).map_err(|_| {
                CoreError::DatabaseError(format!("Negative recovery download id in database: {id_i64}"))
            })?;
            let request: DownloadRequest = serde_json::from_str(&options_json).map_err(|err| {
                CoreError::DatabaseError(format!("Failed to deserialize recovery download {id}: {err}"))
            })?;
            items.push(RecoverableDownload {
                id,
                request,
                credential_required: cred_int != 0,
            });
        }
        Ok(items)
    }

    pub fn clear(&self) -> Result<(), CoreError> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM recovery_queue", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{MediaFileType, QualityPreset};
    use tempfile::tempdir;

    fn assert_send_sync<T: Send + Sync>() {}

    fn sample_item(id: u64, title: &str, cred: bool) -> RecoverableDownload {
        let mut request = DownloadRequest::basic(
            format!("https://example.com/watch?v={id}"),
            title,
            "C:/Downloads",
            QualityPreset::BestVideo,
        );
        request.file_type = MediaFileType::Mp4;
        RecoverableDownload {
            id,
            request,
            credential_required: cred,
        }
    }

    #[test]
    fn recovery_store_is_send_and_sync() {
        assert_send_sync::<RecoveryStore>();
    }

    #[test]
    fn transactional_add_batch_replace_remove_and_clear() {
        let dir = tempdir().unwrap();
        let store = RecoveryStore::open(dir.path().join("recovery.db")).unwrap();

        assert_eq!(store.count().unwrap(), 0);
        assert!(store.get_all().unwrap().is_empty());

        let item1 = sample_item(1, "First", false);
        store.add(&item1).unwrap();
        assert_eq!(store.count().unwrap(), 1);

        let batch = vec![
            sample_item(2, "Second", true),
            sample_item(3, "Third", false),
            sample_item(4, "Fourth", true),
        ];
        store.add_batch(&batch).unwrap();
        assert_eq!(store.count().unwrap(), 4);

        let all = store.get_all().unwrap();
        assert_eq!(all.len(), 4);
        assert_eq!(all[1].id, 2);
        assert!(all[1].credential_required);
        assert_eq!(all[2].request.title, "Third");

        // Replace ids 1 and 2 with 10 and 11 atomically
        let replacement = vec![
            sample_item(10, "Replacement A", false),
            sample_item(11, "Replacement B", true),
        ];
        store.replace(&[1, 2], &replacement).unwrap();
        let after_replace = store.get_all().unwrap();
        let ids: Vec<u64> = after_replace.iter().map(|i| i.id).collect();
        assert_eq!(ids, vec![3, 4, 10, 11]);

        // Remove ids 3 and 10
        store.remove_ids(&[3, 10]).unwrap();
        let after_remove = store.get_all().unwrap();
        let ids: Vec<u64> = after_remove.iter().map(|i| i.id).collect();
        assert_eq!(ids, vec![4, 11]);
        assert_eq!(store.count().unwrap(), 2);

        // Clear all
        store.clear().unwrap();
        assert_eq!(store.count().unwrap(), 0);
        assert!(store.get_all().unwrap().is_empty());
    }

    #[test]
    fn credentials_are_never_persisted_in_recovery_database() {
        use crate::models::CredentialPair;

        let dir = tempdir().unwrap();
        let db_path = dir.path().join("recovery_creds.db");
        let store = RecoveryStore::open(&db_path).unwrap();

        let secret_user = "top_secret_user_99";
        let secret_pass = "SuperSecretPassword!@#2026";
        let mut req = DownloadRequest::basic(
            "https://example.com/private-video",
            "Private Video",
            dir.path(),
            QualityPreset::BestVideo,
        );
        req.credential = Some(CredentialPair {
            username: secret_user.to_string(),
            password: secret_pass.to_string(),
        });

        store
            .add(&RecoverableDownload {
                id: 7,
                request: req,
                credential_required: true,
            })
            .unwrap();

        // Check raw JSON stored in SQLite options column and raw DB bytes
        let conn = Connection::open(&db_path).unwrap();
        let raw_options: String = conn
            .query_row(
                "SELECT options FROM recovery_queue WHERE id = 7",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(!raw_options.contains(secret_user));
        assert!(!raw_options.contains(secret_pass));
        assert!(!raw_options.contains("credential"));
        drop(conn);

        let raw_db_bytes = std::fs::read(&db_path).unwrap();
        let raw_db_lossy = String::from_utf8_lossy(&raw_db_bytes);
        assert!(!raw_db_lossy.contains(secret_user));
        assert!(!raw_db_lossy.contains(secret_pass));

        let reloaded = store.get_all().unwrap();
        assert_eq!(reloaded.len(), 1);
        assert!(reloaded[0].credential_required);
        assert_eq!(reloaded[0].request.credential, None);
    }
}
