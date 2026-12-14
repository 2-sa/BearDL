use crate::error::CoreError;
use crate::models::CredentialPair;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};
use url::Url;

static NEXT_CREDENTIAL_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CredentialEntry {
    pub id: String,
    pub name: String,
    pub url: String,
    pub username: String,
    pub password: String,
}

impl CredentialEntry {
    pub fn to_pair(&self) -> CredentialPair {
        CredentialPair {
            username: self.username.clone(),
            password: self.password.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredCredentialRecord {
    id: String,
    name: String,
    url: String,
    username: String,
    password_dpapi_b64: String,
}

pub struct KeyringStore {
    path: PathBuf,
    entries: Mutex<Vec<CredentialEntry>>,
}

impl KeyringStore {
    pub fn default_path() -> PathBuf {
        crate::config::default_data_dir().join("keyring.json")
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn open(path: impl AsRef<Path>) -> Result<Self, CoreError> {
        let path = path.as_ref().to_path_buf();
        let entries = if path.exists() {
            let raw = std::fs::read_to_string(&path)?;
            if raw.trim().is_empty() {
                Vec::new()
            } else {
                let records: Vec<StoredCredentialRecord> = serde_json::from_str(&raw)
                    .map_err(|err| CoreError::KeyringError(format!("Failed to parse keyring file: {err}")))?;
                let mut decoded = Vec::with_capacity(records.len());
                for record in records {
                    let password = decrypt_password(&record.password_dpapi_b64)?;
                    decoded.push(CredentialEntry {
                        id: record.id,
                        name: record.name,
                        url: record.url,
                        username: record.username,
                        password,
                    });
                }
                decoded
            }
        } else {
            Vec::new()
        };

        Ok(Self {
            path,
            entries: Mutex::new(entries),
        })
    }

    fn lock_entries(&self) -> MutexGuard<'_, Vec<CredentialEntry>> {
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn list(&self) -> Vec<CredentialEntry> {
        self.lock_entries().clone()
    }

    pub fn get(&self, id: &str) -> Option<CredentialEntry> {
        self.lock_entries()
            .iter()
            .find(|entry| entry.id == id)
            .cloned()
    }

    pub fn upsert(&self, mut entry: CredentialEntry) -> Result<CredentialEntry, CoreError> {
        let mut guard = self.lock_entries();
        if entry.id.trim().is_empty() {
            entry.id = generate_unique_id(&guard);
        }

        let mut updated = guard.clone();
        if let Some(existing) = updated.iter_mut().find(|e| e.id == entry.id) {
            *existing = entry.clone();
        } else {
            updated.push(entry.clone());
        }

        save_entries_atomic(&self.path, &updated)?;
        *guard = updated;
        Ok(entry)
    }

    pub fn remove(&self, id: &str) -> Result<bool, CoreError> {
        let mut guard = self.lock_entries();
        let Some(pos) = guard.iter().position(|entry| entry.id == id) else {
            return Ok(false);
        };

        let mut updated = guard.clone();
        updated.remove(pos);
        save_entries_atomic(&self.path, &updated)?;
        *guard = updated;
        Ok(true)
    }

    pub fn find_for_url(&self, raw_url: &str) -> Option<CredentialEntry> {
        let guard = self.lock_entries();
        find_matching_credential(&guard, raw_url).cloned()
    }
}

pub fn find_matching_credential<'a>(
    entries: &'a [CredentialEntry],
    raw_url: &str,
) -> Option<&'a CredentialEntry> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return None;
    }

    let target = parse_normalized_url(trimmed)?;

    let mut best: Option<((u8, u8, usize, usize), &'a CredentialEntry)> = None;
    for entry in entries {
        let Some(score) = match_score(&entry.url, &target) else {
            continue;
        };
        if best.as_ref().is_none_or(|(best_score, _)| score > *best_score) {
            best = Some((score, entry));
        }
    }

    best.map(|(_, entry)| entry)
}

fn generate_unique_id(existing: &[CredentialEntry]) -> String {
    loop {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = NEXT_CREDENTIAL_SEQ.fetch_add(1, Ordering::Relaxed);
        let candidate = format!("cred-{nanos:x}-{seq}");
        if !existing.iter().any(|entry| entry.id == candidate) {
            return candidate;
        }
    }
}

fn save_entries_atomic(path: &Path, entries: &[CredentialEntry]) -> Result<(), CoreError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }

    let mut records = Vec::with_capacity(entries.len());
    for entry in entries {
        records.push(StoredCredentialRecord {
            id: entry.id.clone(),
            name: entry.name.clone(),
            url: entry.url.clone(),
            username: entry.username.clone(),
            password_dpapi_b64: encrypt_password(&entry.password)?,
        });
    }

    let json = serde_json::to_string_pretty(&records)
        .map_err(|err| CoreError::KeyringError(format!("Failed to serialize keyring records: {err}")))?;

    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, json)?;
    if std::fs::rename(&tmp_path, path).is_err() {
        if path.exists() {
            std::fs::remove_file(path)?;
        }
        std::fs::rename(&tmp_path, path)?;
    }
    Ok(())
}

fn parse_normalized_url(raw: &str) -> Option<Url> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parsed = match Url::parse(trimmed) {
        Ok(url) => url,
        Err(url::ParseError::RelativeUrlWithoutBase) => {
            Url::parse(&format!("https://{trimmed}")).ok()?
        }
        Err(_) => return None,
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let host = parsed.host_str()?;
    if host.is_empty() {
        return None;
    }
    Some(parsed)
}

fn normalized_host(url: &Url) -> Option<String> {
    let host = url.host_str()?.to_ascii_lowercase();
    let stripped = host.strip_prefix("www.").unwrap_or(&host);
    if stripped.is_empty() {
        None
    } else {
        Some(stripped.to_string())
    }
}

fn normalized_path(url: &Url) -> &str {
    url.path().trim_end_matches('/')
}

fn match_score(entry_raw_url: &str, target: &Url) -> Option<(u8, u8, usize, usize)> {
    let entry = parse_normalized_url(entry_raw_url)?;
    let entry_host = normalized_host(&entry)?;
    let target_host = normalized_host(target)?;

    let is_exact_host = entry_host == target_host;
    let is_subdomain = !is_exact_host
        && target_host
            .strip_suffix(entry_host.as_str())
            .is_some_and(|prefix| prefix.ends_with('.'));

    if !is_exact_host && !is_subdomain {
        return None;
    }

    let same_scheme = u8::from(entry.scheme() == target.scheme());
    let entry_path = normalized_path(&entry);
    let target_path = normalized_path(target);

    if is_exact_host {
        // Tier 5: exact normalized URL match (including scheme, port, host, path, and query)
        if same_scheme == 1
            && entry.port_or_known_default() == target.port_or_known_default()
            && entry_path == target_path
            && entry.query() == target.query()
        {
            return Some((5, same_scheme, entry_path.len(), entry_host.len()));
        }

        // Tier 4: same host + non-empty path prefix match (segment-boundary safe)
        if !entry_path.is_empty()
            && (target_path == entry_path || target_path.starts_with(&format!("{entry_path}/")))
            && (entry.query().is_none() || entry.query() == target.query())
        {
            return Some((4, same_scheme, entry_path.len(), entry_host.len()));
        }

        // Tier 3: same host with root path and no query
        if entry_path.is_empty() && entry.query().is_none() {
            return Some((3, same_scheme, entry_host.len(), 0));
        }

        // Tier 2: exact host fallback
        return Some((2, same_scheme, entry_host.len(), 0));
    }

    // Tier 1: subdomain match (strict .{host} boundary)
    Some((1, same_scheme, entry_host.len(), 0))
}

#[cfg(windows)]
struct LocalAllocGuard(*mut std::ffi::c_void);

#[cfg(windows)]
impl Drop for LocalAllocGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::LocalFree(self.0);
            }
        }
    }
}

#[cfg(windows)]
fn encrypt_password(plaintext: &str) -> Result<String, CoreError> {
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData,
    };

    let bytes = plaintext.as_bytes();
    let cb_data = u32::try_from(bytes.len()).map_err(|_| {
        CoreError::KeyringError("Password exceeds maximum DPAPI input length".to_string())
    })?;
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: cb_data,
        pbData: bytes.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };

    let ok = unsafe {
        CryptProtectData(
            &in_blob,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    let _guard = LocalAllocGuard(out_blob.pbData.cast());

    if ok == 0 {
        return Err(CoreError::KeyringError(format!(
            "CryptProtectData failed: {}",
            std::io::Error::last_os_error()
        )));
    }

    let protected = if out_blob.cbData == 0 || out_blob.pbData.is_null() {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) }
    };
    Ok(BASE64_STANDARD.encode(protected))
}

#[cfg(windows)]
fn decrypt_password(encoded: &str) -> Result<String, CoreError> {
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData,
    };

    let cipher = BASE64_STANDARD
        .decode(encoded)
        .map_err(|err| CoreError::KeyringError(format!("Invalid base64 credential payload: {err}")))?;
    let cb_data = u32::try_from(cipher.len()).map_err(|_| {
        CoreError::KeyringError("Encrypted credential exceeds maximum DPAPI length".to_string())
    })?;
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: cb_data,
        pbData: cipher.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };

    let ok = unsafe {
        CryptUnprotectData(
            &in_blob,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    let _guard = LocalAllocGuard(out_blob.pbData.cast());

    if ok == 0 {
        return Err(CoreError::KeyringError(format!(
            "CryptUnprotectData failed: {}",
            std::io::Error::last_os_error()
        )));
    }

    let plain_bytes = if out_blob.cbData == 0 || out_blob.pbData.is_null() {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) }.to_vec()
    };

    String::from_utf8(plain_bytes)
        .map_err(|err| CoreError::KeyringError(format!("Decrypted password is not valid UTF-8: {err}")))
}

#[cfg(not(windows))]
fn encrypt_password(plaintext: &str) -> Result<String, CoreError> {
    Ok(BASE64_STANDARD.encode(plaintext.as_bytes()))
}

#[cfg(not(windows))]
fn decrypt_password(encoded: &str) -> Result<String, CoreError> {
    let bytes = BASE64_STANDARD
        .decode(encoded)
        .map_err(|err| CoreError::KeyringError(format!("Invalid base64 credential payload: {err}")))?;
    String::from_utf8(bytes)
        .map_err(|err| CoreError::KeyringError(format!("Decoded password is not valid UTF-8: {err}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn dpapi_round_trip_and_no_plaintext_on_disk() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("keyring.json");

        let secret = "Sup3rS3cret!Pass#2026_كلمة";
        let store = KeyringStore::open(&path).unwrap();
        assert!(store.list().is_empty());

        let created = store
            .upsert(CredentialEntry {
                id: String::new(),
                name: "Primary Account".to_string(),
                url: "https://example.com/videos".to_string(),
                username: "alice".to_string(),
                password: secret.to_string(),
            })
            .unwrap();
        assert!(!created.id.is_empty());
        assert_eq!(created.password, secret);

        // Also verify empty password works cleanly
        let empty_pw = store
            .upsert(CredentialEntry {
                id: "empty-pw".to_string(),
                name: "Empty Password".to_string(),
                url: "https://empty.example.com".to_string(),
                username: "bob".to_string(),
                password: String::new(),
            })
            .unwrap();
        assert_eq!(empty_pw.password, "");

        // Verify disk JSON does NOT contain the plaintext password
        let disk_json = std::fs::read_to_string(&path).unwrap();
        assert!(!disk_json.contains(secret));
        assert!(disk_json.contains("password_dpapi_b64"));

        // Re-open store from disk and confirm decryption + helper
        let reopened = KeyringStore::open(&path).unwrap();
        let fetched = reopened.get(&created.id).unwrap();
        assert_eq!(fetched.password, secret);
        assert_eq!(
            fetched.to_pair(),
            CredentialPair {
                username: "alice".to_string(),
                password: secret.to_string(),
            }
        );
        assert_eq!(reopened.get("empty-pw").unwrap().password, "");

        // Update existing entry
        let updated = reopened
            .upsert(CredentialEntry {
                password: "NewPassword999".to_string(),
                ..fetched.clone()
            })
            .unwrap();
        assert_eq!(updated.id, created.id);
        assert_eq!(reopened.list().len(), 2);

        // Remove
        assert!(reopened.remove(&created.id).unwrap());
        assert!(!reopened.remove(&created.id).unwrap());
        assert_eq!(reopened.list().len(), 1);
    }

    #[test]
    fn find_for_url_prefers_exact_then_longest_prefix_then_host() {
        let dir = tempdir().unwrap();
        let store = KeyringStore::open(dir.path().join("keyring.json")).unwrap();

        store
            .upsert(CredentialEntry {
                id: "host-only".to_string(),
                name: "Host".to_string(),
                url: "https://example.com".to_string(),
                username: "host_user".to_string(),
                password: "p1".to_string(),
            })
            .unwrap();
        store
            .upsert(CredentialEntry {
                id: "short-prefix".to_string(),
                name: "Short".to_string(),
                url: "https://example.com/channels".to_string(),
                username: "short_user".to_string(),
                password: "p2".to_string(),
            })
            .unwrap();
        store
            .upsert(CredentialEntry {
                id: "long-prefix".to_string(),
                name: "Long".to_string(),
                url: "https://example.com/channels/vip".to_string(),
                username: "long_user".to_string(),
                password: "p3".to_string(),
            })
            .unwrap();
        store
            .upsert(CredentialEntry {
                id: "exact".to_string(),
                name: "Exact".to_string(),
                url: "https://example.com/channels/vip/watch?v=42".to_string(),
                username: "exact_user".to_string(),
                password: "p4".to_string(),
            })
            .unwrap();

        assert_eq!(
            store
                .find_for_url("https://example.com/channels/vip/watch?v=42")
                .unwrap()
                .id,
            "exact"
        );
        assert_eq!(
            store
                .find_for_url("https://example.com/channels/vip/other")
                .unwrap()
                .id,
            "long-prefix"
        );
        assert_eq!(
            store
                .find_for_url("https://example.com/channels/free")
                .unwrap()
                .id,
            "short-prefix"
        );
        // Must not prefix-match "/channels2" against "/channels"; falls back to host-only
        assert_eq!(
            store
                .find_for_url("https://EXAMPLE.COM/channels2/item")
                .unwrap()
                .id,
            "host-only"
        );
        assert!(store.find_for_url("https://unrelated.org/channels").is_none());
    }

    #[test]
    fn find_matching_credential_rejects_empty_and_non_http_urls() {
        let entries = vec![
            CredentialEntry {
                id: "empty".to_string(),
                name: "Blank".to_string(),
                url: "".to_string(),
                username: "u1".to_string(),
                password: "p1".to_string(),
            },
            CredentialEntry {
                id: "whitespace".to_string(),
                name: "Spaces".to_string(),
                url: "   ".to_string(),
                username: "u2".to_string(),
                password: "p2".to_string(),
            },
            CredentialEntry {
                id: "ftp".to_string(),
                name: "FTP".to_string(),
                url: "ftp://example.com/file".to_string(),
                username: "u3".to_string(),
                password: "p3".to_string(),
            },
            CredentialEntry {
                id: "file".to_string(),
                name: "File".to_string(),
                url: "file:///C:/videos/test.mp4".to_string(),
                username: "u4".to_string(),
                password: "p4".to_string(),
            },
        ];

        assert!(find_matching_credential(&entries, "https://example.com/watch").is_none());
        assert!(find_matching_credential(&entries, "ftp://example.com/file").is_none());
        assert!(find_matching_credential(&entries, "").is_none());
    }

    #[test]
    fn find_matching_credential_handles_www_subdomain_boundary_and_ties() {
        let entries = vec![
            CredentialEntry {
                id: "first-example".to_string(),
                name: "First Example".to_string(),
                url: "https://example.com".to_string(),
                username: "u1".to_string(),
                password: "p1".to_string(),
            },
            CredentialEntry {
                id: "second-example".to_string(),
                name: "Second Example".to_string(),
                url: "https://www.example.com".to_string(),
                username: "u2".to_string(),
                password: "p2".to_string(),
            },
            CredentialEntry {
                id: "vimeo".to_string(),
                name: "Vimeo".to_string(),
                url: "vimeo.com".to_string(),
                username: "v_user".to_string(),
                password: "v_pass".to_string(),
            },
        ];

        // www. is stripped and ties keep first entry
        assert_eq!(
            find_matching_credential(&entries, "https://www.example.com/watch")
                .unwrap()
                .id,
            "first-example"
        );
        // Subdomain matches strict .{host} boundary
        assert_eq!(
            find_matching_credential(&entries, "https://sub.example.com/v")
                .unwrap()
                .id,
            "first-example"
        );
        assert_eq!(
            find_matching_credential(&entries, "https://www.vimeo.com/123")
                .unwrap()
                .id,
            "vimeo"
        );
        // Must NEVER match notexample.com against example.com
        assert!(find_matching_credential(&entries, "https://notexample.com/v").is_none());
    }
}
