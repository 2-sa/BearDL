use crate::duplicates::DuplicateDownload;
use crate::error::CoreError;
use crate::history::{HistoricDownload, HistoryStore};
use crate::models::{
    AppSettings, DownloadEvent, DownloadFailureReason, DownloadId, DownloadRequest, DownloadStatus,
};
use crate::power::PreventSuspendGuard;
use crate::process::{
    ResolvedTools, configure_background_command, kill_process_tree, resolve_all_tools,
    resolve_bundled_plugin_dirs, resume_process_tree, suspend_process_tree,
};
use crate::recovery::{RecoverableDownload, RecoveryStore};
use crate::ytdlp::{build_download_args, parse_final_path_line, parse_progress_line};
use chrono::Utc;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::{Mutex as AsyncMutex, Notify, mpsc};

pub const MAX_LOG_BYTES: usize = 64 * 1024;
const PROGRESS_THROTTLE: Duration = Duration::from_millis(200);
const LOG_EVENT_THROTTLE: Duration = Duration::from_millis(200);

#[derive(Debug, Default)]
pub struct BoundedLog {
    buf: VecDeque<u8>,
    max_bytes: usize,
}

impl BoundedLog {
    pub fn new(max_bytes: usize) -> Self {
        Self {
            buf: VecDeque::with_capacity(max_bytes.min(4096)),
            max_bytes,
        }
    }

    pub fn push_line(&mut self, line: &str) {
        if self.max_bytes == 0 {
            return;
        }
        let mut bytes = line.as_bytes().to_vec();
        bytes.push(b'\n');

        if bytes.len() >= self.max_bytes {
            self.buf.clear();
            let start = bytes.len() - self.max_bytes;
            self.buf.extend(&bytes[start..]);
            return;
        }

        let needed = self.buf.len() + bytes.len();
        if needed > self.max_bytes {
            let to_drain = needed - self.max_bytes;
            self.buf.drain(..to_drain);
        }
        self.buf.extend(bytes);
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    pub fn to_string_lossy(&self) -> String {
        let (front, back) = self.buf.as_slices();
        let mut combined = Vec::with_capacity(self.buf.len());
        combined.extend_from_slice(front);
        combined.extend_from_slice(back);
        String::from_utf8_lossy(&combined).into_owned()
    }
}

async fn read_lossy_line<R: AsyncBufRead + Unpin>(
    reader: &mut R,
    buf: &mut Vec<u8>,
) -> std::io::Result<Option<String>> {
    buf.clear();
    let n = reader.read_until(b'\n', buf).await?;
    if n == 0 {
        return Ok(None);
    }
    while matches!(buf.last(), Some(b'\n' | b'\r')) {
        buf.pop();
    }
    Ok(Some(String::from_utf8_lossy(buf).into_owned()))
}

type CommandBuilder =
    Arc<dyn Fn(&DownloadRequest, Option<&Path>, Option<&Path>) -> Result<Command, CoreError> + Send + Sync>;

#[derive(Debug, Default)]
struct ProcessControlState {
    pid: Option<u32>,
    desired_paused: bool,
    suspended_pid: Option<u32>,
}

struct RunningHandle {
    request: DownloadRequest,
    status: DownloadStatus,
    active_status: DownloadStatus,
    ctrl: Arc<Mutex<ProcessControlState>>,
    cancel_flag: Arc<AtomicBool>,
    cancel_notify: Arc<Notify>,
}

struct FinishedEntry {
    request: DownloadRequest,
    status: DownloadStatus,
}

struct QueueState {
    waiting: VecDeque<(DownloadId, DownloadRequest)>,
    running: HashMap<DownloadId, RunningHandle>,
    finished: HashMap<DownloadId, FinishedEntry>,
}

struct InnerState {
    next_id: AtomicU64,
    max_concurrent: AtomicUsize,
    tool_paths: Mutex<ResolvedTools>,
    settings: Mutex<AppSettings>,
    plugin_dirs: Vec<PathBuf>,
    queue: AsyncMutex<QueueState>,
    logs: Mutex<HashMap<DownloadId, Arc<Mutex<BoundedLog>>>>,
    history: Mutex<Option<Arc<HistoryStore>>>,
    recovery: Mutex<Option<Arc<RecoveryStore>>>,
    suspend_guard: Mutex<PreventSuspendGuard>,
    events_tx: mpsc::UnboundedSender<DownloadEvent>,
    command_builder: Option<CommandBuilder>,
}

pub struct DownloadManager {
    inner: Arc<InnerState>,
}

impl DownloadManager {
    pub fn new(
        ytdlp_bin: Option<PathBuf>,
        ffmpeg_bin: Option<PathBuf>,
        max_concurrent: usize,
    ) -> (Arc<Self>, mpsc::UnboundedReceiver<DownloadEvent>) {
        let mut settings = AppSettings::default();
        settings.max_concurrent_downloads = max_concurrent.clamp(1, 10);
        let mut tools = resolve_all_tools(&settings);
        if ytdlp_bin.is_some() {
            tools.ytdlp = ytdlp_bin;
        }
        if ffmpeg_bin.is_some() {
            tools.ffmpeg = ffmpeg_bin;
        }
        Self::with_settings_and_tools(settings, tools)
    }

    pub fn with_settings_and_tools(
        settings: AppSettings,
        tools: ResolvedTools,
    ) -> (Arc<Self>, mpsc::UnboundedReceiver<DownloadEvent>) {
        let (events_tx, events_rx) = mpsc::unbounded_channel();
        let max_concurrent = settings.max_concurrent_downloads.clamp(1, 10);
        let inner = Arc::new(InnerState {
            next_id: AtomicU64::new(1),
            max_concurrent: AtomicUsize::new(max_concurrent),
            tool_paths: Mutex::new(tools),
            settings: Mutex::new(settings),
            plugin_dirs: resolve_bundled_plugin_dirs(),
            queue: AsyncMutex::new(QueueState {
                waiting: VecDeque::new(),
                running: HashMap::new(),
                finished: HashMap::new(),
            }),
            logs: Mutex::new(HashMap::new()),
            history: Mutex::new(None),
            recovery: Mutex::new(None),
            suspend_guard: Mutex::new(PreventSuspendGuard::new()),
            events_tx,
            command_builder: None,
        });
        (Arc::new(Self { inner }), events_rx)
    }

    pub fn with_command_builder(
        ytdlp_bin: Option<PathBuf>,
        ffmpeg_bin: Option<PathBuf>,
        max_concurrent: usize,
        command_builder: CommandBuilder,
    ) -> (Arc<Self>, mpsc::UnboundedReceiver<DownloadEvent>) {
        let (events_tx, events_rx) = mpsc::unbounded_channel();
        let inner = Arc::new(InnerState {
            next_id: AtomicU64::new(1),
            max_concurrent: AtomicUsize::new(max_concurrent.clamp(1, 10)),
            tool_paths: Mutex::new(ResolvedTools {
                ytdlp: ytdlp_bin,
                ffmpeg: ffmpeg_bin,
                deno: None,
                aria2c: None,
            }),
            settings: Mutex::new(AppSettings::default()),
            plugin_dirs: Vec::new(),
            queue: AsyncMutex::new(QueueState {
                waiting: VecDeque::new(),
                running: HashMap::new(),
                finished: HashMap::new(),
            }),
            logs: Mutex::new(HashMap::new()),
            history: Mutex::new(None),
            recovery: Mutex::new(None),
            suspend_guard: Mutex::new(PreventSuspendGuard::new()),
            events_tx,
            command_builder: Some(command_builder),
        });
        (Arc::new(Self { inner }), events_rx)
    }

    /// Attaches optional persistent history and recovery stores to this manager.
    pub fn with_stores(
        self: Arc<Self>,
        history: Option<Arc<HistoryStore>>,
        recovery: Option<Arc<RecoveryStore>>,
    ) -> Arc<Self> {
        self.attach_stores(history, recovery);
        self
    }

    /// Attaches or replaces optional persistent history and recovery stores.
    pub fn attach_stores(
        &self,
        history: Option<Arc<HistoryStore>>,
        recovery: Option<Arc<RecoveryStore>>,
    ) {
        if let Some(ref rec) = recovery
            && let Ok(existing) = rec.get_all()
            && let Some(max_id) = existing.iter().map(|r| r.id).max()
        {
            self.inner
                .next_id
                .fetch_max(max_id.saturating_add(1), Ordering::SeqCst);
        }
        *self.inner.history.lock().unwrap() = history;
        *self.inner.recovery.lock().unwrap() = recovery;
    }

    pub fn update_tool_paths(&self, ytdlp_bin: Option<PathBuf>, ffmpeg_bin: Option<PathBuf>) {
        if let Ok(mut guard) = self.inner.tool_paths.lock() {
            guard.ytdlp = ytdlp_bin;
            guard.ffmpeg = ffmpeg_bin;
        }
    }

    pub async fn update_settings(&self, settings: AppSettings) {
        let normalized = settings.normalized();
        let max_concurrent = normalized.max_concurrent_downloads;
        let tools = resolve_all_tools(&normalized);

        self.inner
            .max_concurrent
            .store(max_concurrent, Ordering::SeqCst);
        if let Ok(mut guard) = self.inner.tool_paths.lock() {
            *guard = tools;
        }
        if let Ok(mut guard) = self.inner.settings.lock() {
            *guard = normalized;
        }
        {
            let q = self.inner.queue.lock().await;
            Self::refresh_suspend_guard(&self.inner, &q);
        }
        Self::promote_waiting(Arc::clone(&self.inner)).await;
    }

    pub fn is_prevent_suspend_active(&self) -> bool {
        self.inner
            .suspend_guard
            .lock()
            .map(|g| g.is_active())
            .unwrap_or(false)
    }

    pub async fn set_max_concurrent(&self, max_concurrent: usize) {
        self.inner
            .max_concurrent
            .store(max_concurrent.clamp(1, 10), Ordering::SeqCst);
        Self::promote_waiting(Arc::clone(&self.inner)).await;
    }

    pub async fn enqueue(&self, request: DownloadRequest) -> DownloadId {
        match self.try_enqueue(request.clone()).await {
            Ok(id) => id,
            Err(_) => {
                // Fallback for compatibility when recovery persistence fails unexpectedly.
                let id = DownloadId(self.inner.next_id.fetch_add(1, Ordering::SeqCst));
                Self::ensure_log_entry(&self.inner, id);
                let _ = self.inner.events_tx.send(DownloadEvent::Added {
                    id,
                    request: request.clone(),
                });
                {
                    let mut q = self.inner.queue.lock().await;
                    q.waiting.push_back((id, request));
                }
                Self::promote_waiting(Arc::clone(&self.inner)).await;
                id
            }
        }
    }

    pub async fn try_enqueue(&self, request: DownloadRequest) -> Result<DownloadId, CoreError> {
        let id = {
            let mut q = self.inner.queue.lock().await;
            let id = DownloadId(self.inner.next_id.fetch_add(1, Ordering::SeqCst));
            let recoverable = RecoverableDownload {
                id: id.0,
                credential_required: request.credential.is_some(),
                request: request.clone(),
            };

            if let Some(recovery) = self.inner.recovery.lock().unwrap().clone() {
                recovery.add(&recoverable)?;
            }

            Self::ensure_log_entry(&self.inner, id);
            let _ = self.inner.events_tx.send(DownloadEvent::Added {
                id,
                request: request.clone(),
            });
            q.waiting.push_back((id, request));
            id
        };

        Self::promote_waiting(Arc::clone(&self.inner)).await;
        Ok(id)
    }

    pub async fn enqueue_batch(
        &self,
        requests: impl IntoIterator<Item = DownloadRequest>,
    ) -> Result<Vec<DownloadId>, CoreError> {
        let reqs: Vec<DownloadRequest> = requests.into_iter().collect();
        if reqs.is_empty() {
            return Ok(Vec::new());
        }

        let ids = {
            let mut q = self.inner.queue.lock().await;
            let mut ids = Vec::with_capacity(reqs.len());
            let mut records = Vec::with_capacity(reqs.len());
            for request in &reqs {
                let id = DownloadId(self.inner.next_id.fetch_add(1, Ordering::SeqCst));
                ids.push(id);
                records.push(RecoverableDownload {
                    id: id.0,
                    request: request.clone(),
                    credential_required: request.credential.is_some(),
                });
            }

            if let Some(recovery) = self.inner.recovery.lock().unwrap().clone() {
                recovery.add_batch(&records)?;
            }

            for (id, request) in ids.iter().copied().zip(reqs) {
                Self::ensure_log_entry(&self.inner, id);
                let _ = self.inner.events_tx.send(DownloadEvent::Added {
                    id,
                    request: request.clone(),
                });
                q.waiting.push_back((id, request));
            }
            ids
        };

        Self::promote_waiting(Arc::clone(&self.inner)).await;
        Ok(ids)
    }

    pub async fn pause(&self, id: DownloadId) -> bool {
        let mut q = self.inner.queue.lock().await;
        let Some(entry) = q.running.get_mut(&id) else {
            return false;
        };
        if !matches!(
            entry.status,
            DownloadStatus::Running | DownloadStatus::PostProcessing
        ) {
            return false;
        }

        {
            let mut ctrl = entry.ctrl.lock().unwrap();
            ctrl.desired_paused = true;
            if let Some(pid) = ctrl.pid
                && ctrl.suspended_pid != Some(pid)
            {
                if suspend_process_tree(pid).is_err() {
                    ctrl.desired_paused = false;
                    return false;
                }
                ctrl.suspended_pid = Some(pid);
            }
        }

        entry.status = DownloadStatus::Paused;
        let _ = self.inner.events_tx.send(DownloadEvent::StatusChanged {
            id,
            status: DownloadStatus::Paused,
        });
        Self::refresh_suspend_guard(&self.inner, &q);
        true
    }

    pub async fn resume(&self, id: DownloadId) -> bool {
        let mut q = self.inner.queue.lock().await;
        let Some(entry) = q.running.get_mut(&id) else {
            return false;
        };
        if entry.status != DownloadStatus::Paused {
            return false;
        }

        {
            let mut ctrl = entry.ctrl.lock().unwrap();
            ctrl.desired_paused = false;
            if let Some(pid) = ctrl.suspended_pid.take() {
                let _ = resume_process_tree(pid);
            }
        }

        let restored = entry.active_status.clone();
        entry.status = restored.clone();
        let _ = self.inner.events_tx.send(DownloadEvent::StatusChanged {
            id,
            status: restored,
        });
        Self::refresh_suspend_guard(&self.inner, &q);
        true
    }

    pub async fn cancel(&self, id: DownloadId) {
        let mut removed_from_waiting = false;
        let mut notify_running: Option<Arc<Notify>> = None;

        {
            let mut q = self.inner.queue.lock().await;
            if let Some(pos) = q.waiting.iter().position(|(wid, _)| *wid == id) {
                let (_, req) = q.waiting.remove(pos).unwrap();
                q.finished.insert(
                    id,
                    FinishedEntry {
                        request: req,
                        status: DownloadStatus::Cancelled,
                    },
                );
                removed_from_waiting = true;
            } else if let Some(handle) = q.running.get(&id) {
                handle.cancel_flag.store(true, Ordering::SeqCst);
                {
                    let mut ctrl = handle.ctrl.lock().unwrap();
                    ctrl.desired_paused = false;
                    if let Some(pid) = ctrl.suspended_pid.take() {
                        let _ = resume_process_tree(pid);
                    }
                }
                notify_running = Some(Arc::clone(&handle.cancel_notify));
            }
        }

        if removed_from_waiting {
            Self::remove_recovery_ids(&self.inner, &[id.0]);
            let _ = self.inner.events_tx.send(DownloadEvent::StatusChanged {
                id,
                status: DownloadStatus::Cancelled,
            });
        } else if let Some(notify) = notify_running {
            notify.notify_one();
        }
    }

    pub async fn stop_all(&self) {
        let waiting_ids: Vec<DownloadId>;
        let running_handles: Vec<(Arc<AtomicBool>, Arc<Mutex<ProcessControlState>>, Arc<Notify>)>;

        {
            let mut q = self.inner.queue.lock().await;
            let drained: Vec<(DownloadId, DownloadRequest)> = q.waiting.drain(..).collect();
            waiting_ids = drained.iter().map(|(id, _)| *id).collect();
            for (id, req) in drained {
                q.finished.insert(
                    id,
                    FinishedEntry {
                        request: req,
                        status: DownloadStatus::Cancelled,
                    },
                );
            }

            running_handles = q
                .running
                .values()
                .map(|h| {
                    (
                        Arc::clone(&h.cancel_flag),
                        Arc::clone(&h.ctrl),
                        Arc::clone(&h.cancel_notify),
                    )
                })
                .collect();
        }

        if !waiting_ids.is_empty() {
            let raw_ids: Vec<u64> = waiting_ids.iter().map(|id| id.0).collect();
            Self::remove_recovery_ids(&self.inner, &raw_ids);
            for id in waiting_ids {
                let _ = self.inner.events_tx.send(DownloadEvent::StatusChanged {
                    id,
                    status: DownloadStatus::Cancelled,
                });
            }
        }

        for (cancel_flag, ctrl_arc, notify) in running_handles {
            cancel_flag.store(true, Ordering::SeqCst);
            {
                let mut ctrl = ctrl_arc.lock().unwrap();
                ctrl.desired_paused = false;
                if let Some(pid) = ctrl.suspended_pid.take() {
                    let _ = resume_process_tree(pid);
                }
            }
            notify.notify_one();
        }

        let _ = tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                {
                    let q = self.inner.queue.lock().await;
                    if q.running.is_empty() {
                        break;
                    }
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await;

        let q = self.inner.queue.lock().await;
        Self::refresh_suspend_guard(&self.inner, &q);
    }

    pub async fn retry(&self, id: DownloadId) -> Result<Option<DownloadId>, CoreError> {
        let entry = {
            let mut q = self.inner.queue.lock().await;
            q.finished.remove(&id)
        };
        let Some(entry) = entry else {
            return Ok(None);
        };

        self.inner.logs.lock().unwrap().remove(&id);
        let _ = self.inner.events_tx.send(DownloadEvent::Removed { id });
        let new_id = self.try_enqueue(entry.request).await?;
        Ok(Some(new_id))
    }

    pub async fn retry_all_failed(&self) -> Result<Vec<DownloadId>, CoreError> {
        let mut failed_ids: Vec<DownloadId> = {
            let q = self.inner.queue.lock().await;
            q.finished
                .iter()
                .filter_map(|(&id, entry)| {
                    matches!(entry.status, DownloadStatus::Failed { .. }).then_some(id)
                })
                .collect()
        };
        failed_ids.sort();

        let mut new_ids = Vec::with_capacity(failed_ids.len());
        for id in failed_ids {
            if let Some(new_id) = self.retry(id).await? {
                new_ids.push(new_id);
            }
        }
        Ok(new_ids)
    }

    pub async fn clear_queued(&self) -> Vec<DownloadId> {
        let ids: Vec<DownloadId> = {
            let mut q = self.inner.queue.lock().await;
            q.waiting.drain(..).map(|(id, _)| id).collect()
        };

        if !ids.is_empty() {
            let raw_ids: Vec<u64> = ids.iter().map(|id| id.0).collect();
            Self::remove_recovery_ids(&self.inner, &raw_ids);
            {
                let mut logs = self.inner.logs.lock().unwrap();
                for id in &ids {
                    logs.remove(id);
                }
            }
            for &id in &ids {
                let _ = self.inner.events_tx.send(DownloadEvent::Removed { id });
            }
        }

        ids
    }

    pub async fn clear_completed(&self) -> Vec<DownloadId> {
        let mut ids: Vec<DownloadId> = {
            let mut q = self.inner.queue.lock().await;
            let removed: Vec<DownloadId> = q.finished.keys().copied().collect();
            q.finished.clear();
            removed
        };
        ids.sort();

        if !ids.is_empty() {
            {
                let mut logs = self.inner.logs.lock().unwrap();
                for id in &ids {
                    logs.remove(id);
                }
            }
            for &id in &ids {
                let _ = self.inner.events_tx.send(DownloadEvent::Removed { id });
            }
        }

        ids
    }

    pub async fn check_duplicates(
        &self,
        requests: &[DownloadRequest],
    ) -> Result<Vec<DuplicateDownload>, CoreError> {
        if requests.is_empty() {
            return Ok(Vec::new());
        }

        let urls: Vec<String> = requests.iter().map(|r| r.url.clone()).collect();
        let url_set: HashSet<&str> = urls.iter().map(String::as_str).collect();

        let mut saved_files = if let Some(history) = self.inner.history.lock().unwrap().clone() {
            history.get_saved_files(&urls)?
        } else {
            HashMap::new()
        };

        let active_urls: HashSet<String> = {
            let q = self.inner.queue.lock().await;
            for entry in q.finished.values() {
                if let DownloadStatus::Completed {
                    output_path: Some(ref path),
                } = entry.status
                    && url_set.contains(entry.request.url.as_str())
                {
                    saved_files.insert(entry.request.url.clone(), path.clone());
                }
            }

            q.waiting
                .iter()
                .map(|(_, req)| req.url.clone())
                .chain(q.running.values().map(|h| h.request.url.clone()))
                .filter(|u| url_set.contains(u.as_str()))
                .collect()
        };

        Ok(crate::duplicates::find_duplicates(
            &urls,
            &active_urls,
            &saved_files,
            |path| path.exists(),
        ))
    }

    pub async fn pending_recovery_count(&self) -> usize {
        let Some(recovery) = self.inner.recovery.lock().unwrap().clone() else {
            return 0;
        };
        let Ok(records) = recovery.get_all() else {
            return 0;
        };
        let q = self.inner.queue.lock().await;
        records
            .iter()
            .filter(|rec| {
                let id = DownloadId(rec.id);
                !q.running.contains_key(&id) && !q.waiting.iter().any(|(wid, _)| *wid == id)
            })
            .count()
    }

    pub async fn recover_all(&self) -> Result<Vec<DownloadId>, CoreError> {
        let Some(recovery) = self.inner.recovery.lock().unwrap().clone() else {
            return Ok(Vec::new());
        };

        let new_ids = {
            let mut q = self.inner.queue.lock().await;
            let records = recovery.get_all()?;
            if records.is_empty() {
                return Ok(Vec::new());
            }

            let pending: Vec<RecoverableDownload> = records
                .into_iter()
                .filter(|rec| {
                    let id = DownloadId(rec.id);
                    !q.running.contains_key(&id) && !q.waiting.iter().any(|(wid, _)| *wid == id)
                })
                .collect();

            if pending.is_empty() {
                return Ok(Vec::new());
            }

            if let Some(max_id) = pending.iter().map(|r| r.id).max() {
                self.inner
                    .next_id
                    .fetch_max(max_id.saturating_add(1), Ordering::SeqCst);
            }

            let old_ids: Vec<u64> = pending.iter().map(|r| r.id).collect();
            let mut new_ids = Vec::with_capacity(pending.len());
            let mut replacements = Vec::with_capacity(pending.len());
            let mut added_items = Vec::with_capacity(pending.len());

            for item in pending {
                let new_id = DownloadId(self.inner.next_id.fetch_add(1, Ordering::SeqCst));
                new_ids.push(new_id);
                replacements.push(RecoverableDownload {
                    id: new_id.0,
                    request: item.request.clone(),
                    credential_required: item.credential_required,
                });
                added_items.push((new_id, item.request));
            }

            recovery.replace(&old_ids, &replacements)?;

            for (id, request) in added_items {
                Self::ensure_log_entry(&self.inner, id);
                let _ = self.inner.events_tx.send(DownloadEvent::Added {
                    id,
                    request: request.clone(),
                });
                q.waiting.push_back((id, request));
            }
            new_ids
        };

        Self::promote_waiting(Arc::clone(&self.inner)).await;
        Ok(new_ids)
    }

    pub async fn discard_recovery(&self) -> Result<(), CoreError> {
        if let Some(recovery) = self.inner.recovery.lock().unwrap().clone() {
            recovery.clear()?;
        }
        Ok(())
    }

    pub async fn get_log(&self, id: DownloadId) -> String {
        let log_arc = self.inner.logs.lock().unwrap().get(&id).cloned();
        match log_arc {
            Some(arc) => arc.lock().unwrap().to_string_lossy(),
            None => String::new(),
        }
    }

    /// Returns `(running_or_paused, queued, completed, failed)` counts.
    pub async fn counts(&self) -> (usize, usize, usize, usize) {
        let q = self.inner.queue.lock().await;
        let running_or_paused = q.running.len();
        let queued = q.waiting.len();
        let completed = q
            .finished
            .values()
            .filter(|e| matches!(e.status, DownloadStatus::Completed { .. }))
            .count();
        let failed = q
            .finished
            .values()
            .filter(|e| matches!(e.status, DownloadStatus::Failed { .. }))
            .count();
        (running_or_paused, queued, completed, failed)
    }

    pub async fn shutdown(&self) {
        self.stop_all().await;
        if let Ok(mut guard) = self.inner.suspend_guard.lock() {
            guard.set_active(false);
        }
    }

    fn ensure_log_entry(inner: &InnerState, id: DownloadId) -> Arc<Mutex<BoundedLog>> {
        let mut logs = inner.logs.lock().unwrap();
        Arc::clone(
            logs.entry(id)
                .or_insert_with(|| Arc::new(Mutex::new(BoundedLog::new(MAX_LOG_BYTES)))),
        )
    }

    fn record_log_line(
        inner: &InnerState,
        id: DownloadId,
        log_tail: &Arc<Mutex<BoundedLog>>,
        log_dirty: &Arc<AtomicBool>,
        last_log_emit: &Arc<Mutex<Instant>>,
        line: &str,
    ) {
        if let Ok(mut guard) = log_tail.lock() {
            guard.push_line(line);
        }
        let now = Instant::now();
        let should_emit = if let Ok(mut last) = last_log_emit.lock() {
            if now.duration_since(*last) >= LOG_EVENT_THROTTLE {
                *last = now;
                true
            } else {
                false
            }
        } else {
            false
        };
        if should_emit {
            log_dirty.store(false, Ordering::SeqCst);
            let _ = inner.events_tx.send(DownloadEvent::LogUpdated { id });
        } else {
            log_dirty.store(true, Ordering::SeqCst);
        }
    }

    fn remove_recovery_ids(inner: &InnerState, ids: &[u64]) {
        if ids.is_empty() {
            return;
        }
        if let Some(recovery) = inner.recovery.lock().unwrap().clone() {
            let _ = recovery.remove_ids(ids);
        }
    }

    fn refresh_suspend_guard(inner: &InnerState, q: &QueueState) {
        let prevent_suspend = inner
            .settings
            .lock()
            .map(|s| s.prevent_suspend)
            .unwrap_or(false);
        let has_active_unpaused = q
            .running
            .values()
            .any(|h| !matches!(h.status, DownloadStatus::Paused));
        if let Ok(mut guard) = inner.suspend_guard.lock() {
            guard.set_active(prevent_suspend && has_active_unpaused);
        }
    }

    fn promote_waiting(
        inner: Arc<InnerState>,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
        Box::pin(async move {
            loop {
                let next_job = {
                    let max_concurrent = inner.max_concurrent.load(Ordering::SeqCst);
                    let mut q = inner.queue.lock().await;
                    if q.running.len() >= max_concurrent {
                        None
                    } else if let Some((id, req)) = q.waiting.pop_front() {
                        let ctrl = Arc::new(Mutex::new(ProcessControlState::default()));
                        let cancel_flag = Arc::new(AtomicBool::new(false));
                        let cancel_notify = Arc::new(Notify::new());
                        q.running.insert(
                            id,
                            RunningHandle {
                                request: req.clone(),
                                status: DownloadStatus::Running,
                                active_status: DownloadStatus::Running,
                                ctrl: Arc::clone(&ctrl),
                                cancel_flag: Arc::clone(&cancel_flag),
                                cancel_notify: Arc::clone(&cancel_notify),
                            },
                        );
                        Self::refresh_suspend_guard(&inner, &q);
                        Some((id, req, ctrl, cancel_flag, cancel_notify))
                    } else {
                        None
                    }
                };

                let Some((id, req, ctrl, cancel_flag, cancel_notify)) = next_job else {
                    break;
                };

                let inner_clone = Arc::clone(&inner);
                tokio::spawn(async move {
                    Self::run_download_task(
                        inner_clone,
                        id,
                        req,
                        ctrl,
                        cancel_flag,
                        cancel_notify,
                    )
                    .await;
                });
            }
        })
    }

    async fn finish_early_failure(
        inner: Arc<InnerState>,
        id: DownloadId,
        request: DownloadRequest,
        reason: DownloadFailureReason,
        message: String,
    ) {
        let status = DownloadStatus::Failed { reason, message };
        {
            let mut q = inner.queue.lock().await;
            q.running.remove(&id);
            q.finished.insert(
                id,
                FinishedEntry {
                    request,
                    status: status.clone(),
                },
            );
            Self::refresh_suspend_guard(&inner, &q);
        }
        Self::remove_recovery_ids(&inner, &[id.0]);
        let _ = inner
            .events_tx
            .send(DownloadEvent::StatusChanged { id, status });
        Self::promote_waiting(inner).await;
    }

    async fn run_download_task(
        inner: Arc<InnerState>,
        id: DownloadId,
        request: DownloadRequest,
        ctrl: Arc<Mutex<ProcessControlState>>,
        cancel_flag: Arc<AtomicBool>,
        cancel_notify: Arc<Notify>,
    ) {
        if cancel_flag.load(Ordering::SeqCst) {
            {
                let mut q = inner.queue.lock().await;
                q.running.remove(&id);
                q.finished.insert(
                    id,
                    FinishedEntry {
                        request,
                        status: DownloadStatus::Cancelled,
                    },
                );
                Self::refresh_suspend_guard(&inner, &q);
            }
            Self::remove_recovery_ids(&inner, &[id.0]);
            let _ = inner.events_tx.send(DownloadEvent::StatusChanged {
                id,
                status: DownloadStatus::Cancelled,
            });
            Self::promote_waiting(inner).await;
            return;
        }

        let _ = inner.events_tx.send(DownloadEvent::StatusChanged {
            id,
            status: DownloadStatus::Running,
        });

        let tools = inner.tool_paths.lock().unwrap().clone();
        let settings = inner.settings.lock().unwrap().clone();

        let build_res = if let Some(custom_builder) = &inner.command_builder {
            custom_builder(&request, tools.ytdlp.as_deref(), tools.ffmpeg.as_deref())
        } else {
            match tools.ytdlp.as_deref() {
                None => Err(CoreError::ExecutableNotFound {
                    tool: "yt-dlp".into(),
                    path: String::new(),
                }),
                Some(ytdlp) if !ytdlp.is_file() => Err(CoreError::ExecutableNotFound {
                    tool: "yt-dlp".into(),
                    path: ytdlp.display().to_string(),
                }),
                Some(ytdlp) => {
                    let args = build_download_args(
                        &request,
                        &settings,
                        tools.ffmpeg.as_deref(),
                        tools.deno.as_deref(),
                        tools.aria2c.as_deref(),
                        &inner.plugin_dirs,
                    );
                    let mut cmd = Command::new(ytdlp);
                    cmd.args(args)
                        .env("PYTHONIOENCODING", "utf-8")
                        .env("PYTHONUTF8", "1")
                        .stdin(Stdio::null())
                        .stdout(Stdio::piped())
                        .stderr(Stdio::piped());
                    configure_background_command(&mut cmd);
                    Ok(cmd)
                }
            }
        };

        let mut cmd = match build_res {
            Ok(cmd) => cmd,
            Err(err) => {
                let reason = match &err {
                    CoreError::ExecutableNotFound { tool, path } => {
                        DownloadFailureReason::ToolMissing {
                            tool: tool.clone(),
                            path: path.clone(),
                        }
                    }
                    _ => DownloadFailureReason::StartFailed(err.to_string()),
                };
                Self::finish_early_failure(inner, id, request, reason, err.to_string()).await;
                return;
            }
        };

        let mut child = match cmd.spawn() {
            Ok(child) => child,
            Err(err) => {
                let detail = err.to_string();
                let msg = format!("Failed to start download process: {detail}");
                Self::finish_early_failure(
                    inner,
                    id,
                    request,
                    DownloadFailureReason::StartFailed(detail),
                    msg,
                )
                .await;
                return;
            }
        };

        let pid = child.id();
        {
            let mut ctrl_guard = ctrl.lock().unwrap();
            ctrl_guard.pid = pid;
            if ctrl_guard.desired_paused
                && !cancel_flag.load(Ordering::SeqCst)
                && let Some(p) = pid
                && ctrl_guard.suspended_pid != Some(p)
                && suspend_process_tree(p).is_ok()
            {
                ctrl_guard.suspended_pid = Some(p);
            }
        }

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let final_path = Arc::new(Mutex::new(None::<PathBuf>));
        let log_tail = Self::ensure_log_entry(&inner, id);
        let log_dirty = Arc::new(AtomicBool::new(false));
        let last_log_emit = Arc::new(Mutex::new(Instant::now() - LOG_EVENT_THROTTLE));

        let stdout_task = stdout.map(|out| {
            let inner_out = Arc::clone(&inner);
            let final_path_out = Arc::clone(&final_path);
            let log_out = Arc::clone(&log_tail);
            let dirty_out = Arc::clone(&log_dirty);
            let emit_out = Arc::clone(&last_log_emit);
            tokio::spawn(async move {
                let mut reader = BufReader::new(out);
                let mut buf = Vec::with_capacity(512);
                let mut last_emit = Instant::now() - PROGRESS_THROTTLE;
                let mut entered_post_processing = false;

                loop {
                    match read_lossy_line(&mut reader, &mut buf).await {
                        Ok(Some(line)) => {
                            if let Some(progress) = parse_progress_line(&line) {
                                let now = Instant::now();
                                let should_emit = progress.percent <= 0.0
                                    || progress.percent >= 100.0
                                    || now.duration_since(last_emit) >= PROGRESS_THROTTLE;
                                if should_emit {
                                    last_emit = now;
                                    let _ = inner_out
                                        .events_tx
                                        .send(DownloadEvent::Progress { id, progress });
                                }
                                continue;
                            }

                            if let Some(path) = parse_final_path_line(&line) {
                                *final_path_out.lock().unwrap() = Some(path);
                                continue;
                            }

                            if !entered_post_processing
                                && (line.contains("[Merger]")
                                    || line.contains("[ExtractAudio]")
                                    || line.contains("[ffmpeg]"))
                            {
                                entered_post_processing = true;
                                let should_notify = {
                                    let mut q = inner_out.queue.lock().await;
                                    if let Some(entry) = q.running.get_mut(&id) {
                                        entry.active_status = DownloadStatus::PostProcessing;
                                        if entry.status != DownloadStatus::Paused {
                                            entry.status = DownloadStatus::PostProcessing;
                                            true
                                        } else {
                                            false
                                        }
                                    } else {
                                        false
                                    }
                                };
                                if should_notify {
                                    let _ =
                                        inner_out.events_tx.send(DownloadEvent::StatusChanged {
                                            id,
                                            status: DownloadStatus::PostProcessing,
                                        });
                                }
                            }

                            Self::record_log_line(
                                &inner_out,
                                id,
                                &log_out,
                                &dirty_out,
                                &emit_out,
                                &line,
                            );
                        }
                        Ok(None) => break,
                        Err(err) => {
                            if let Ok(mut guard) = log_out.lock() {
                                guard.push_line(&format!("stdout read error: {err}"));
                            }
                            dirty_out.store(true, Ordering::SeqCst);
                            break;
                        }
                    }
                }
            })
        });

        let stderr_task = stderr.map(|err_stream| {
            let inner_err = Arc::clone(&inner);
            let log_err = Arc::clone(&log_tail);
            let dirty_err = Arc::clone(&log_dirty);
            let emit_err = Arc::clone(&last_log_emit);
            tokio::spawn(async move {
                let mut reader = BufReader::new(err_stream);
                let mut buf = Vec::with_capacity(512);
                loop {
                    match read_lossy_line(&mut reader, &mut buf).await {
                        Ok(Some(line)) => {
                            Self::record_log_line(
                                &inner_err,
                                id,
                                &log_err,
                                &dirty_err,
                                &emit_err,
                                &line,
                            );
                        }
                        Ok(None) => break,
                        Err(err) => {
                            if let Ok(mut guard) = log_err.lock() {
                                guard.push_line(&format!("stderr read error: {err}"));
                            }
                            dirty_err.store(true, Ordering::SeqCst);
                            break;
                        }
                    }
                }
            })
        });

        let wait_result = tokio::select! {
            res = child.wait() => Some(res),
            _ = cancel_notify.notified() => {
                let (suspended_p, cur_pid) = {
                    let mut ctrl_guard = ctrl.lock().unwrap();
                    ctrl_guard.desired_paused = false;
                    (ctrl_guard.suspended_pid.take(), ctrl_guard.pid)
                };
                if let Some(p) = suspended_p {
                    let _ = resume_process_tree(p);
                }
                if let Some(p) = cur_pid.or(pid) {
                    kill_process_tree(p).await;
                }
                let _ = child.kill().await;
                let _ = child.wait().await;
                None
            }
        };

        {
            let mut ctrl_guard = ctrl.lock().unwrap();
            ctrl_guard.pid = None;
            ctrl_guard.suspended_pid = None;
            ctrl_guard.desired_paused = false;
        }

        if let Some(handle) = stdout_task {
            if wait_result.is_none() {
                handle.abort();
            } else {
                let _ = handle.await;
            }
        }
        if let Some(handle) = stderr_task {
            if wait_result.is_none() {
                handle.abort();
            } else {
                let _ = handle.await;
            }
        }

        if log_dirty.swap(false, Ordering::SeqCst) {
            let _ = inner.events_tx.send(DownloadEvent::LogUpdated { id });
        }

        let final_status = if cancel_flag.load(Ordering::SeqCst) || wait_result.is_none() {
            DownloadStatus::Cancelled
        } else {
            match wait_result.unwrap() {
                Ok(status) if status.success() => DownloadStatus::Completed {
                    output_path: final_path.lock().unwrap().clone(),
                },
                Ok(status) => {
                    let tail = log_tail.lock().unwrap().to_string_lossy();
                    let last_line = tail
                        .lines()
                        .rev()
                        .find(|l| !l.trim().is_empty())
                        .unwrap_or("")
                        .to_string();
                    let detail = if last_line.is_empty() {
                        format!("exit code {:?}", status.code())
                    } else {
                        last_line
                    };
                    DownloadStatus::Failed {
                        reason: DownloadFailureReason::ProcessExited {
                            code: status.code(),
                            detail: detail.clone(),
                        },
                        message: format!("Exit code {:?}: {}", status.code(), detail),
                    }
                }
                Err(err) => {
                    let msg = err.to_string();
                    DownloadStatus::Failed {
                        reason: DownloadFailureReason::IoError(msg.clone()),
                        message: msg,
                    }
                }
            }
        };

        if let DownloadStatus::Completed { ref output_path } = final_status
            && !request.exclude_from_history
            && let Some(history) = inner.history.lock().unwrap().clone()
        {
            let path = output_path
                .clone()
                .unwrap_or_else(|| request.save_dir.clone());
            let title = if request.title.trim().is_empty() {
                path.file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&request.url)
                    .to_string()
            } else {
                request.title.clone()
            };
            let _ = history.upsert(&HistoricDownload {
                url: request.url.clone(),
                title,
                path,
                downloaded_on: Utc::now(),
            });
            let retention = inner.settings.lock().unwrap().history_length;
            let _ = history.prune(retention);
        }

        {
            let mut q = inner.queue.lock().await;
            q.running.remove(&id);
            q.finished.insert(
                id,
                FinishedEntry {
                    request,
                    status: final_status.clone(),
                },
            );
            Self::refresh_suspend_guard(&inner, &q);
        }

        Self::remove_recovery_ids(&inner, &[id.0]);

        let _ = inner.events_tx.send(DownloadEvent::StatusChanged {
            id,
            status: final_status,
        });

        Self::promote_waiting(inner).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duplicates::DuplicateReason;
    use crate::history::HistorySort;
    use crate::models::QualityPreset;
    use tempfile::tempdir;
    use tokio::time::timeout;

    fn mock_request(name: &str) -> DownloadRequest {
        DownloadRequest::basic(
            format!("https://example.com/{name}"),
            name.to_string(),
            PathBuf::from("."),
            QualityPreset::BestVideo,
        )
    }

    fn shell_command(script_win: &str, script_unix: &str) -> Command {
        #[cfg(windows)]
        {
            let _ = script_unix;
            let mut cmd = Command::new("cmd.exe");
            cmd.args(["/C", script_win])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            configure_background_command(&mut cmd);
            cmd
        }
        #[cfg(not(windows))]
        {
            let _ = script_win;
            let mut cmd = Command::new("sh");
            cmd.args(["-c", script_unix])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            configure_background_command(&mut cmd);
            cmd
        }
    }

    async fn wait_for_status(
        rx: &mut mpsc::UnboundedReceiver<DownloadEvent>,
        target_id: DownloadId,
        predicate: impl Fn(&DownloadStatus) -> bool,
    ) -> DownloadStatus {
        timeout(Duration::from_secs(10), async {
            while let Some(ev) = rx.recv().await {
                if let DownloadEvent::StatusChanged { id, status } = ev
                    && id == target_id
                    && predicate(&status)
                {
                    return status;
                }
            }
            panic!("Event channel closed before expected status");
        })
        .await
        .expect("Timed out waiting for download status")
    }

    async fn wait_for_terminal_all(
        rx: &mut mpsc::UnboundedReceiver<DownloadEvent>,
        targets: &[DownloadId],
    ) -> HashMap<DownloadId, DownloadStatus> {
        let mut remaining: HashSet<DownloadId> = targets.iter().copied().collect();
        let mut results = HashMap::new();
        timeout(Duration::from_secs(10), async {
            while !remaining.is_empty() {
                let Some(ev) = rx.recv().await else {
                    panic!("Event channel closed before all targets reached terminal status");
                };
                if let DownloadEvent::StatusChanged { id, status } = ev
                    && remaining.contains(&id)
                    && matches!(
                        status,
                        DownloadStatus::Completed { .. }
                            | DownloadStatus::Cancelled
                            | DownloadStatus::Failed { .. }
                    )
                {
                    remaining.remove(&id);
                    results.insert(id, status);
                }
            }
        })
        .await
        .expect("Timed out waiting for all downloads to finish");
        results
    }

    #[test]
    fn bounded_log_caps_at_max_bytes_and_preserves_tail() {
        let mut log = BoundedLog::new(MAX_LOG_BYTES);
        let chunk = "A".repeat(1024);
        for _ in 0..100 {
            log.push_line(&chunk);
        }
        log.push_line("FINAL_TAIL_MARKER");

        assert!(log.len() <= MAX_LOG_BYTES);
        assert!(log.to_string_lossy().contains("FINAL_TAIL_MARKER"));
    }

    #[tokio::test]
    async fn read_lossy_line_handles_non_utf8_bytes_without_aborting() {
        let payload = b"prefix \xff\xfe bad bytes\r\n[BearDL:Progress]|75%|5MiB/s|00:10|75|100|100\n[BearDL:AfterMove]C:\\Out\\clip.mp4\n";
        let mut reader = BufReader::new(&payload[..]);
        let mut buf = Vec::new();

        let first = read_lossy_line(&mut reader, &mut buf).await.unwrap().unwrap();
        assert!(first.contains("prefix"));
        let second = read_lossy_line(&mut reader, &mut buf).await.unwrap().unwrap();
        let prog = parse_progress_line(&second).unwrap();
        assert!((prog.percent - 75.0).abs() < 0.01);
        let third = read_lossy_line(&mut reader, &mut buf).await.unwrap().unwrap();
        assert_eq!(
            parse_final_path_line(&third),
            Some(PathBuf::from(r"C:\Out\clip.mp4"))
        );
        assert!(read_lossy_line(&mut reader, &mut buf).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn single_download_completes_with_progress_and_final_path() {
        let builder: CommandBuilder = Arc::new(|_, _, _| {
            Ok(shell_command(
                "echo [BearDL:Progress]^|100%^|10MiB/s^|00:00^|100^|100^|100 & echo [BearDL:AfterMove]C:\\Out\\video.mp4",
                "echo '[BearDL:Progress]|100%|10MiB/s|00:00|100|100|100' && echo '[BearDL:AfterMove]/tmp/video.mp4'",
            ))
        });

        let (mgr, mut rx) = DownloadManager::with_command_builder(None, None, 2, builder);
        let id = mgr.enqueue(mock_request("single")).await;

        let mut saw_progress = false;
        let final_status = timeout(Duration::from_secs(10), async {
            while let Some(ev) = rx.recv().await {
                match ev {
                    DownloadEvent::Progress { id: ev_id, progress } if ev_id == id => {
                        if progress.percent >= 99.9 {
                            saw_progress = true;
                        }
                    }
                    DownloadEvent::StatusChanged {
                        id: ev_id,
                        status: status @ DownloadStatus::Completed { .. },
                    } if ev_id == id => {
                        return status;
                    }
                    _ => {}
                }
            }
            panic!("Channel closed");
        })
        .await
        .unwrap();

        assert!(saw_progress);
        assert!(matches!(
            final_status,
            DownloadStatus::Completed {
                output_path: Some(_)
            }
        ));
    }

    #[tokio::test]
    async fn respects_max_concurrency_and_promotes_waiting() {
        let active = Arc::new(AtomicU64::new(0));
        let max_seen = Arc::new(AtomicU64::new(0));

        let active_clone = Arc::clone(&active);
        let max_seen_clone = Arc::clone(&max_seen);

        let builder: CommandBuilder = Arc::new(move |_, _, _| {
            let cur = active_clone.fetch_add(1, Ordering::SeqCst) + 1;
            max_seen_clone.fetch_max(cur, Ordering::SeqCst);
            Ok(shell_command(
                "ping -n 2 127.0.0.1 >nul & echo [BearDL:AfterMove]done.mp4",
                "sleep 0.2 && echo '[BearDL:AfterMove]done.mp4'",
            ))
        });

        let (mgr, mut rx) = DownloadManager::with_command_builder(None, None, 1, builder);
        let id1 = mgr.enqueue(mock_request("one")).await;
        let id2 = mgr.enqueue(mock_request("two")).await;

        let mut running_count = 0usize;
        let mut max_concurrent_running = 0usize;
        let mut completed = 0usize;

        timeout(Duration::from_secs(15), async {
            while let Some(ev) = rx.recv().await {
                if let DownloadEvent::StatusChanged { id, status } = ev
                    && (id == id1 || id == id2)
                {
                    match status {
                        DownloadStatus::Running => {
                            running_count += 1;
                            max_concurrent_running = max_concurrent_running.max(running_count);
                        }
                        DownloadStatus::Completed { .. } => {
                            running_count = running_count.saturating_sub(1);
                            completed += 1;
                            if completed == 2 {
                                break;
                            }
                        }
                        _ => {}
                    }
                }
            }
        })
        .await
        .unwrap();

        assert_eq!(completed, 2);
        assert_eq!(max_concurrent_running, 1);
    }

    #[tokio::test]
    async fn cancel_running_kills_process_and_promotes_waiting() {
        let builder: CommandBuilder = Arc::new(|req, _, _| {
            if req.title == "slow" {
                Ok(shell_command(
                    "ping -n 30 127.0.0.1 >nul",
                    "sleep 30",
                ))
            } else {
                Ok(shell_command(
                    "echo [BearDL:AfterMove]fast.mp4",
                    "echo '[BearDL:AfterMove]fast.mp4'",
                ))
            }
        });

        let (mgr, mut rx) = DownloadManager::with_command_builder(None, None, 1, builder);
        let slow_id = mgr.enqueue(mock_request("slow")).await;
        let fast_id = mgr.enqueue(mock_request("fast")).await;

        wait_for_status(&mut rx, slow_id, |s| matches!(s, DownloadStatus::Running)).await;
        mgr.cancel(slow_id).await;

        let slow_status =
            wait_for_status(&mut rx, slow_id, |s| matches!(s, DownloadStatus::Cancelled)).await;
        assert_eq!(slow_status, DownloadStatus::Cancelled);

        let fast_status = wait_for_status(&mut rx, fast_id, |s| {
            matches!(s, DownloadStatus::Completed { .. })
        })
        .await;
        assert!(matches!(fast_status, DownloadStatus::Completed { .. }));
    }

    #[tokio::test]
    async fn cancel_queued_marks_cancelled_immediately() {
        let builder: CommandBuilder = Arc::new(|_, _, _| {
            Ok(shell_command(
                "ping -n 5 127.0.0.1 >nul",
                "sleep 5",
            ))
        });

        let (mgr, mut rx) = DownloadManager::with_command_builder(None, None, 1, builder);
        let id1 = mgr.enqueue(mock_request("first")).await;
        let id2 = mgr.enqueue(mock_request("queued")).await;

        wait_for_status(&mut rx, id1, |s| matches!(s, DownloadStatus::Running)).await;
        mgr.cancel(id2).await;

        let s2 = wait_for_status(&mut rx, id2, |s| matches!(s, DownloadStatus::Cancelled)).await;
        assert_eq!(s2, DownloadStatus::Cancelled);

        mgr.shutdown().await;
    }

    #[tokio::test]
    async fn missing_executable_marks_failed_cleanly() {
        let (mgr, mut rx) = DownloadManager::new(
            Some(PathBuf::from(r"C:\nonexistent\definitely-missing-ytdlp.exe")),
            None,
            1,
        );
        let id = mgr.enqueue(mock_request("missing")).await;
        let status = wait_for_status(&mut rx, id, |s| matches!(s, DownloadStatus::Failed { .. })).await;
        assert!(matches!(
            status,
            DownloadStatus::Failed {
                reason: DownloadFailureReason::ToolMissing { .. },
                ..
            }
        ));
    }

    #[tokio::test]
    async fn shutdown_waits_for_running_process_termination() {
        let builder: CommandBuilder = Arc::new(|_, _, _| {
            Ok(shell_command(
                "ping -n 30 127.0.0.1 >nul",
                "sleep 30",
            ))
        });

        let (mgr, mut rx) = DownloadManager::with_command_builder(None, None, 1, builder);
        let id = mgr.enqueue(mock_request("slow_shutdown")).await;

        wait_for_status(&mut rx, id, |s| matches!(s, DownloadStatus::Running)).await;
        mgr.shutdown().await;

        let q = mgr.inner.queue.lock().await;
        assert!(q.running.is_empty(), "running queue should be empty after shutdown");
        assert!(q.waiting.is_empty(), "waiting queue should be empty after shutdown");
    }

    #[tokio::test]
    async fn pause_resume_and_prevent_suspend_guard_transitions() {
        let builder: CommandBuilder = Arc::new(|_, _, _| {
            Ok(shell_command(
                "echo LOG_START & ping -n 2 127.0.0.1 >nul & echo [BearDL:AfterMove]resumed.mp4",
                "echo LOG_START && sleep 0.25 && echo '[BearDL:AfterMove]resumed.mp4'",
            ))
        });

        let (mgr, mut rx) = DownloadManager::with_command_builder(None, None, 1, builder);
        let mut settings = AppSettings::default();
        settings.prevent_suspend = true;
        mgr.update_settings(settings).await;

        assert!(!mgr.is_prevent_suspend_active());
        let id = mgr.enqueue(mock_request("pausable")).await;
        wait_for_status(&mut rx, id, |s| matches!(s, DownloadStatus::Running)).await;
        assert!(mgr.is_prevent_suspend_active());

        // Give process a brief moment to spawn before pausing
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(mgr.pause(id).await);
        wait_for_status(&mut rx, id, |s| matches!(s, DownloadStatus::Paused)).await;
        assert!(!mgr.is_prevent_suspend_active());

        // Redundant pause returns false; resume restores Running and suspend guard
        assert!(!mgr.pause(id).await);
        assert!(mgr.resume(id).await);
        wait_for_status(&mut rx, id, |s| matches!(s, DownloadStatus::Running)).await;
        assert!(mgr.is_prevent_suspend_active());

        let done = wait_for_status(&mut rx, id, |s| matches!(s, DownloadStatus::Completed { .. })).await;
        assert!(matches!(done, DownloadStatus::Completed { .. }));
        assert!(!mgr.is_prevent_suspend_active());

        let log = mgr.get_log(id).await;
        assert!(log.contains("LOG_START"));
    }

    #[tokio::test]
    async fn cancel_while_paused_kills_cleanly_without_hanging() {
        let builder: CommandBuilder = Arc::new(|_, _, _| {
            Ok(shell_command(
                "ping -n 30 127.0.0.1 >nul",
                "sleep 30",
            ))
        });

        let (mgr, mut rx) = DownloadManager::with_command_builder(None, None, 1, builder);
        let mut settings = AppSettings::default();
        settings.prevent_suspend = true;
        mgr.update_settings(settings).await;

        let id = mgr.enqueue(mock_request("paused_cancel")).await;
        wait_for_status(&mut rx, id, |s| matches!(s, DownloadStatus::Running)).await;
        tokio::time::sleep(Duration::from_millis(80)).await;

        assert!(mgr.pause(id).await);
        wait_for_status(&mut rx, id, |s| matches!(s, DownloadStatus::Paused)).await;

        mgr.cancel(id).await;
        let status = wait_for_status(&mut rx, id, |s| matches!(s, DownloadStatus::Cancelled)).await;
        assert_eq!(status, DownloadStatus::Cancelled);
        assert!(!mgr.is_prevent_suspend_active());
        assert_eq!(mgr.counts().await, (0, 0, 0, 0));
    }

    #[tokio::test]
    async fn stop_all_cancels_paused_running_and_queued_items() {
        let builder: CommandBuilder = Arc::new(|_, _, _| {
            Ok(shell_command(
                "ping -n 30 127.0.0.1 >nul",
                "sleep 30",
            ))
        });

        let (mgr, mut rx) = DownloadManager::with_command_builder(None, None, 1, builder);
        let id1 = mgr.enqueue(mock_request("running_or_paused")).await;
        let id2 = mgr.enqueue(mock_request("queued_item")).await;

        wait_for_status(&mut rx, id1, |s| matches!(s, DownloadStatus::Running)).await;
        tokio::time::sleep(Duration::from_millis(80)).await;
        assert!(mgr.pause(id1).await);
        wait_for_status(&mut rx, id1, |s| matches!(s, DownloadStatus::Paused)).await;

        mgr.stop_all().await;

        assert_eq!(mgr.counts().await, (0, 0, 0, 0));
        let q = mgr.inner.queue.lock().await;
        assert_eq!(q.finished.get(&id1).map(|e| &e.status), Some(&DownloadStatus::Cancelled));
        assert_eq!(q.finished.get(&id2).map(|e| &e.status), Some(&DownloadStatus::Cancelled));
    }

    #[tokio::test]
    async fn retry_retry_all_failed_clear_queued_and_clear_completed() {
        let attempt = Arc::new(AtomicU64::new(0));
        let attempt_clone = Arc::clone(&attempt);

        let builder: CommandBuilder = Arc::new(move |req, _, _| {
            if req.title.starts_with("flaky") {
                let n = attempt_clone.fetch_add(1, Ordering::SeqCst);
                if n < 2 {
                    return Ok(shell_command("echo BOOM >&2 & exit /b 1", "echo BOOM >&2; exit 1"));
                }
            } else if req.title == "blocker" {
                return Ok(shell_command("ping -n 30 127.0.0.1 >nul", "sleep 30"));
            }
            Ok(shell_command(
                "echo [BearDL:AfterMove]ok.mp4",
                "echo '[BearDL:AfterMove]ok.mp4'",
            ))
        });

        let (mgr, mut rx) = DownloadManager::with_command_builder(None, None, 2, builder);
        let f1 = mgr.enqueue(mock_request("flaky-1")).await;
        let f2 = mgr.enqueue(mock_request("flaky-2")).await;
        let ok_id = mgr.enqueue(mock_request("solid")).await;

        let initial_results = wait_for_terminal_all(&mut rx, &[f1, f2, ok_id]).await;
        assert!(matches!(initial_results[&f1], DownloadStatus::Failed { .. }));
        assert!(matches!(initial_results[&f2], DownloadStatus::Failed { .. }));
        assert!(matches!(
            initial_results[&ok_id],
            DownloadStatus::Completed { .. }
        ));

        assert_eq!(mgr.counts().await, (0, 0, 1, 2));

        // Retry all failed -> both flaky items should now succeed
        let retried = mgr.retry_all_failed().await.unwrap();
        assert_eq!(retried.len(), 2);
        let retried_results = wait_for_terminal_all(&mut rx, &retried).await;
        for new_id in &retried {
            assert!(matches!(
                retried_results[new_id],
                DownloadStatus::Completed { .. }
            ));
        }
        assert_eq!(mgr.counts().await, (0, 0, 3, 0));

        // Retry a single completed item
        let re_done = mgr.retry(ok_id).await.unwrap().unwrap();
        wait_for_status(&mut rx, re_done, |s| matches!(s, DownloadStatus::Completed { .. })).await;
        assert_eq!(mgr.counts().await, (0, 0, 3, 0));

        let cleared_completed = mgr.clear_completed().await;
        assert_eq!(cleared_completed.len(), 3);
        assert_eq!(mgr.counts().await, (0, 0, 0, 0));

        // Test clear_queued with max_concurrent = 1
        mgr.set_max_concurrent(1).await;
        let blocker = mgr.enqueue(mock_request("blocker")).await;
        wait_for_status(&mut rx, blocker, |s| matches!(s, DownloadStatus::Running)).await;
        let q1 = mgr.enqueue(mock_request("q1")).await;
        let q2 = mgr.enqueue(mock_request("q2")).await;
        assert_eq!(mgr.counts().await, (1, 2, 0, 0));

        let cleared_q = mgr.clear_queued().await;
        assert_eq!(cleared_q, vec![q1, q2]);
        assert_eq!(mgr.counts().await, (1, 0, 0, 0));

        mgr.shutdown().await;
    }

    #[tokio::test]
    async fn history_recovery_and_duplicate_checks_integrate_with_stores() {
        let dir = tempdir().unwrap();
        let history = Arc::new(HistoryStore::open(dir.path().join("history.db")).unwrap());
        let recovery = Arc::new(RecoveryStore::open(dir.path().join("recovery.db")).unwrap());

        let saved_file = dir.path().join("already_saved.mp4");
        std::fs::write(&saved_file, b"video-bytes").unwrap();
        history
            .upsert(&HistoricDownload {
                url: "https://example.com/saved".to_string(),
                title: "Saved Video".to_string(),
                path: saved_file.clone(),
                downloaded_on: Utc::now(),
            })
            .unwrap();

        // Pre-seed a crashed recovery entry from a previous session
        recovery
            .add(&RecoverableDownload {
                id: 42,
                request: mock_request("recovered_clip"),
                credential_required: false,
            })
            .unwrap();

        let out_file = dir.path().join("fresh_done.mp4");
        let out_file_str = out_file.to_string_lossy().to_string();
        let builder: CommandBuilder = Arc::new(move |req, _, _| {
            if req.title == "active_slow" {
                Ok(shell_command("ping -n 30 127.0.0.1 >nul", "sleep 30"))
            } else {
                let p = out_file_str.clone();
                Ok(shell_command(
                    &format!("echo [BearDL:AfterMove]{p}"),
                    &format!("echo '[BearDL:AfterMove]{p}'"),
                ))
            }
        });

        let (mgr, mut rx) = DownloadManager::with_command_builder(None, None, 2, builder);
        let mgr = mgr.with_stores(Some(Arc::clone(&history)), Some(Arc::clone(&recovery)));

        assert_eq!(mgr.pending_recovery_count().await, 1);
        let recovered_ids = mgr.recover_all().await.unwrap();
        assert_eq!(recovered_ids.len(), 1);
        assert!(recovered_ids[0].0 > 42);

        wait_for_status(&mut rx, recovered_ids[0], |s| {
            matches!(s, DownloadStatus::Completed { .. })
        })
        .await;
        assert_eq!(mgr.pending_recovery_count().await, 0);
        assert_eq!(recovery.count().unwrap(), 0);

        // Verify completed download was written to HistoryStore
        let hist_items = history.list("recovered_clip", HistorySort::Newest).unwrap();
        assert_eq!(hist_items.len(), 1);

        // Enqueue an active download and check duplicates across active, history, and repeated batch
        let active_id = mgr.enqueue(mock_request("active_slow")).await;
        wait_for_status(&mut rx, active_id, |s| matches!(s, DownloadStatus::Running)).await;

        let batch = vec![
            mock_request("active_slow"),
            mock_request("saved"),
            mock_request("fresh_item"),
            mock_request("fresh_item"),
        ];
        let dups = mgr.check_duplicates(&batch).await.unwrap();
        assert_eq!(
            dups,
            vec![
                DuplicateDownload {
                    url: "https://example.com/active_slow".to_string(),
                    reason: DuplicateReason::Active,
                    path: None,
                },
                DuplicateDownload {
                    url: "https://example.com/saved".to_string(),
                    reason: DuplicateReason::Saved,
                    path: Some(saved_file),
                },
                DuplicateDownload {
                    url: "https://example.com/fresh_item".to_string(),
                    reason: DuplicateReason::RepeatedInRequest,
                    path: None,
                },
            ]
        );

        // Enqueue batch & verify discard_recovery
        let batch_ids = mgr
            .enqueue_batch(vec![mock_request("b1"), mock_request("b2")])
            .await
            .unwrap();
        assert_eq!(batch_ids.len(), 2);
        let batch_results = wait_for_terminal_all(&mut rx, &batch_ids).await;
        for bid in &batch_ids {
            assert!(matches!(
                batch_results[bid],
                DownloadStatus::Completed { .. }
            ));
        }

        mgr.shutdown().await;
        assert_eq!(recovery.count().unwrap(), 0);
    }

    #[tokio::test]
    async fn update_settings_normalizes_promotes_waiting_and_updates_suspend_guard() {
        let builder: CommandBuilder = Arc::new(|req, _, _| {
            if req.title == "hold" {
                Ok(shell_command("ping -n 30 127.0.0.1 >nul", "sleep 30"))
            } else {
                Ok(shell_command(
                    "echo [BearDL:AfterMove]promoted.mp4",
                    "echo '[BearDL:AfterMove]promoted.mp4'",
                ))
            }
        });

        let (mgr, mut rx) = DownloadManager::with_command_builder(None, None, 1, builder);
        let hold_id = mgr.enqueue(mock_request("hold")).await;
        let queued_id = mgr.enqueue(mock_request("queued_promo")).await;

        wait_for_status(&mut rx, hold_id, |s| matches!(s, DownloadStatus::Running)).await;
        assert!(!mgr.is_prevent_suspend_active());
        assert_eq!(mgr.counts().await, (1, 1, 0, 0));

        // Updating settings must normalize bounds, activate suspend guard immediately,
        // and promote the queued job because concurrency increased from 1 to 2.
        let mut next = AppSettings::default();
        next.prevent_suspend = true;
        next.max_concurrent_downloads = 2;
        mgr.update_settings(next).await;

        assert!(mgr.is_prevent_suspend_active());
        wait_for_status(&mut rx, queued_id, |s| {
            matches!(s, DownloadStatus::Completed { .. })
        })
        .await;

        mgr.shutdown().await;
        assert!(!mgr.is_prevent_suspend_active());
    }
}
