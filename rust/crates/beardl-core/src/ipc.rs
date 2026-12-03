use crate::error::CoreError;
use crate::launch_url::LaunchTarget;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpcActivationMessage {
    pub raw_url: Option<String>,
    pub batch_file: Option<PathBuf>,
}

impl From<Option<&LaunchTarget>> for IpcActivationMessage {
    fn from(target: Option<&LaunchTarget>) -> Self {
        match target {
            Some(LaunchTarget::Url(url)) => Self {
                raw_url: Some(url.clone()),
                batch_file: None,
            },
            Some(LaunchTarget::BatchFile(path)) => Self {
                raw_url: None,
                batch_file: Some(path.clone()),
            },
            None => Self {
                raw_url: None,
                batch_file: None,
            },
        }
    }
}

impl From<&LaunchTarget> for IpcActivationMessage {
    fn from(target: &LaunchTarget) -> Self {
        Self::from(Some(target))
    }
}

impl IpcActivationMessage {
    pub fn into_launch_target(self) -> Option<LaunchTarget> {
        if let Some(url) = self.raw_url {
            Some(LaunchTarget::Url(url))
        } else {
            self.batch_file.map(LaunchTarget::BatchFile)
        }
    }
}

pub enum InstanceAcquireResult {
    Primary {
        guard: SingleInstanceGuard,
        rx: mpsc::UnboundedReceiver<Option<LaunchTarget>>,
    },
    ForwardedToExisting,
}

/// Computes the single-instance mutex/pipe key matching `Program.cs`.
pub fn instance_key(args: &[String]) -> String {
    let exe = std::env::current_exe().ok();
    instance_key_for_exe(args, exe.as_deref())
}

pub fn instance_key_for_exe(args: &[String], exe_path: Option<&Path>) -> String {
    if !args.iter().any(|arg| arg.eq_ignore_ascii_case("--portable")) {
        return "BearDL.Main".to_string();
    }
    let Some(path) = exe_path.filter(|p| !p.as_os_str().is_empty()) else {
        return "BearDL.Portable".to_string();
    };
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let upper = full.to_string_lossy().to_uppercase();
    let digest = sha256(upper.as_bytes());
    let mut hex16 = String::with_capacity(16);
    for byte in &digest[..8] {
        hex16.push_str(&format!("{byte:02X}"));
    }
    format!("BearDL.Portable.{hex16}")
}

/// Pure-Rust FIPS 180-4 SHA-256 digest (used for portable instance hashing).
fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, val) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&val.to_be_bytes());
    }
    out
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::AsRawHandle;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, ERROR_BROKEN_PIPE, ERROR_FILE_NOT_FOUND,
        ERROR_NO_DATA, ERROR_OPERATION_ABORTED, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED,
        GENERIC_WRITE, GetLastError, HANDLE, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FlushFileBuffers, OPEN_EXISTING,
        PIPE_ACCESS_INBOUND, ReadFile, WriteFile,
    };
    use windows_sys::Win32::System::IO::CancelSynchronousIo;
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
        PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT, WaitNamedPipeW,
    };
    use windows_sys::Win32::System::Threading::CreateMutexW;

    const MAX_MESSAGE_BYTES: usize = 64 * 1024;
    const READ_DEADLINE: Duration = Duration::from_secs(2);

    struct RawHandle(usize);

    impl RawHandle {
        fn new(handle: HANDLE) -> Self {
            Self(handle as usize)
        }

        fn as_handle(&self) -> HANDLE {
            self.0 as HANDLE
        }
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn sanitize_key(key: &str) -> String {
        key.chars()
            .map(|c| match c {
                '\\' | '/' | '\0' => '_',
                other => other,
            })
            .collect()
    }

    fn create_pipe_instance(pipe_wide: &[u16], first_instance: bool) -> Result<HANDLE, CoreError> {
        let open_mode = if first_instance {
            PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE
        } else {
            PIPE_ACCESS_INBOUND
        };
        let pipe = unsafe {
            CreateNamedPipeW(
                pipe_wide.as_ptr(),
                open_mode,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                PIPE_UNLIMITED_INSTANCES,
                4096,
                4096,
                0,
                std::ptr::null(),
            )
        };
        if pipe == INVALID_HANDLE_VALUE || pipe.is_null() {
            return Err(CoreError::Io(std::io::Error::last_os_error()));
        }
        Ok(pipe)
    }

    pub struct SingleInstanceGuard {
        mutex_handle: RawHandle,
        pipe_wide: Vec<u16>,
        shutdown: Arc<AtomicBool>,
        done: Arc<AtomicBool>,
        server_thread: Option<JoinHandle<()>>,
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            self.shutdown.store(true, Ordering::SeqCst);

            if let Some(ref handle) = self.server_thread {
                let thread_handle = handle.as_raw_handle() as HANDLE;
                if !thread_handle.is_null() {
                    unsafe {
                        CancelSynchronousIo(thread_handle);
                    }
                }
            }

            // Wake ConnectNamedPipe on the server thread cleanly without hanging.
            for _ in 0..50 {
                if self.done.load(Ordering::SeqCst) {
                    break;
                }
                if let Some(ref handle) = self.server_thread {
                    let thread_handle = handle.as_raw_handle() as HANDLE;
                    if !thread_handle.is_null() {
                        unsafe {
                            CancelSynchronousIo(thread_handle);
                        }
                    }
                }
                let client = unsafe {
                    CreateFileW(
                        self.pipe_wide.as_ptr(),
                        GENERIC_WRITE,
                        0,
                        std::ptr::null(),
                        OPEN_EXISTING,
                        0,
                        std::ptr::null_mut(),
                    )
                };
                if client != INVALID_HANDLE_VALUE && !client.is_null() {
                    unsafe {
                        CloseHandle(client);
                    }
                    break;
                }
                let err = unsafe { GetLastError() };
                if err == ERROR_PIPE_BUSY {
                    unsafe {
                        WaitNamedPipeW(self.pipe_wide.as_ptr(), 50);
                    }
                } else {
                    std::thread::sleep(Duration::from_millis(10));
                }
            }

            if let Some(handle) = self.server_thread.take() {
                let _ = handle.join();
            }

            let mutex = self.mutex_handle.as_handle();
            if !mutex.is_null() && mutex != INVALID_HANDLE_VALUE {
                unsafe {
                    CloseHandle(mutex);
                }
            }
        }
    }

    fn read_pipe_messages(
        pipe: HANDLE,
        shutdown: &AtomicBool,
        tx: &mpsc::UnboundedSender<Option<LaunchTarget>>,
    ) {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        let deadline = Instant::now() + READ_DEADLINE;

        loop {
            if shutdown.load(Ordering::SeqCst) || Instant::now() >= deadline {
                break;
            }
            let mut bytes_read: u32 = 0;
            let ok = unsafe {
                ReadFile(
                    pipe,
                    chunk.as_mut_ptr(),
                    chunk.len() as u32,
                    &mut bytes_read,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                let err = unsafe { GetLastError() };
                if err == ERROR_BROKEN_PIPE || err == ERROR_NO_DATA || err == ERROR_OPERATION_ABORTED
                {
                    break;
                }
                break;
            }
            if bytes_read == 0 {
                break;
            }
            let take = (bytes_read as usize).min(MAX_MESSAGE_BYTES.saturating_sub(buf.len()));
            buf.extend_from_slice(&chunk[..take]);
            if buf.len() >= MAX_MESSAGE_BYTES {
                break;
            }
        }

        let text = String::from_utf8_lossy(&buf);
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(msg) = serde_json::from_str::<IpcActivationMessage>(trimmed) {
                let _ = tx.send(msg.into_launch_target());
            }
        }
    }

    fn forward_to_pipe(pipe_wide: &[u16], target: Option<&LaunchTarget>) -> Result<(), CoreError> {
        let msg = IpcActivationMessage::from(target);
        let mut payload = serde_json::to_vec(&msg)
            .map_err(|err| CoreError::ParseError(format!("Failed to serialize IPC message: {err}")))?;
        payload.push(b'\n');

        let deadline = Instant::now() + Duration::from_secs(2);
        let handle = loop {
            let h = unsafe {
                CreateFileW(
                    pipe_wide.as_ptr(),
                    GENERIC_WRITE,
                    0,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    0,
                    std::ptr::null_mut(),
                )
            };
            if h != INVALID_HANDLE_VALUE && !h.is_null() {
                break h;
            }

            let err = unsafe { GetLastError() };
            if Instant::now() >= deadline {
                return Err(CoreError::Io(std::io::Error::from_raw_os_error(err as i32)));
            }

            if err == ERROR_PIPE_BUSY {
                unsafe {
                    WaitNamedPipeW(pipe_wide.as_ptr(), 100);
                }
            } else if err == ERROR_FILE_NOT_FOUND {
                std::thread::sleep(Duration::from_millis(20));
            } else {
                return Err(CoreError::Io(std::io::Error::from_raw_os_error(err as i32)));
            }
        };

        let mut offset = 0usize;
        let mut write_err = None;
        while offset < payload.len() {
            let mut written: u32 = 0;
            let remaining = &payload[offset..];
            let ok = unsafe {
                WriteFile(
                    handle,
                    remaining.as_ptr(),
                    remaining.len() as u32,
                    &mut written,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                write_err = Some(std::io::Error::last_os_error());
                break;
            }
            if written == 0 {
                write_err = Some(std::io::Error::new(
                    std::io::ErrorKind::WriteZero,
                    "IPC pipe wrote 0 bytes",
                ));
                break;
            }
            offset += written as usize;
        }

        unsafe {
            FlushFileBuffers(handle);
            CloseHandle(handle);
        }

        if let Some(err) = write_err {
            return Err(CoreError::Io(err));
        }
        Ok(())
    }

    pub fn acquire_or_forward(
        key: &str,
        target: Option<&LaunchTarget>,
    ) -> Result<InstanceAcquireResult, CoreError> {
        let safe_key = sanitize_key(key);
        let mutex_wide = to_wide_null(&format!("Local\\{safe_key}.Mutex"));
        let pipe_wide = to_wide_null(&format!(r"\\.\pipe\{safe_key}.Pipe"));

        let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, mutex_wide.as_ptr()) };
        if mutex.is_null() || mutex == INVALID_HANDLE_VALUE {
            return Err(CoreError::Io(std::io::Error::last_os_error()));
        }

        let last_err = unsafe { GetLastError() };
        if last_err == ERROR_ALREADY_EXISTS {
            unsafe {
                CloseHandle(mutex);
            }
            forward_to_pipe(&pipe_wide, target)?;
            return Ok(InstanceAcquireResult::ForwardedToExisting);
        }

        let initial_pipe = match create_pipe_instance(&pipe_wide, true) {
            Ok(pipe) => pipe,
            Err(err) => {
                unsafe {
                    CloseHandle(mutex);
                }
                return Err(err);
            }
        };

        let (tx, rx) = mpsc::unbounded_channel();
        let shutdown = Arc::new(AtomicBool::new(false));
        let done = Arc::new(AtomicBool::new(false));

        let thread_pipe_wide = pipe_wide.clone();
        let thread_shutdown = Arc::clone(&shutdown);
        let thread_done = Arc::clone(&done);
        let initial_pipe_raw = RawHandle::new(initial_pipe);

        let server_thread = std::thread::Builder::new()
            .name("beardl-ipc-pipe".to_string())
            .spawn(move || {
                let mut current_pipe = Some(initial_pipe_raw.as_handle());

                loop {
                    let pipe = match current_pipe.take() {
                        Some(p) => p,
                        None => match create_pipe_instance(&thread_pipe_wide, false) {
                            Ok(p) => p,
                            Err(_) => break,
                        },
                    };

                    if thread_shutdown.load(Ordering::SeqCst) {
                        unsafe {
                            CloseHandle(pipe);
                        }
                        break;
                    }

                    let connected = unsafe { ConnectNamedPipe(pipe, std::ptr::null_mut()) };
                    let conn_ok =
                        connected != 0 || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;

                    if thread_shutdown.load(Ordering::SeqCst) {
                        unsafe {
                            if conn_ok {
                                DisconnectNamedPipe(pipe);
                            }
                            CloseHandle(pipe);
                        }
                        break;
                    }

                    if conn_ok {
                        read_pipe_messages(pipe, &thread_shutdown, &tx);
                        unsafe {
                            DisconnectNamedPipe(pipe);
                        }
                    }

                    unsafe {
                        CloseHandle(pipe);
                    }

                    if thread_shutdown.load(Ordering::SeqCst) {
                        break;
                    }
                }

                thread_done.store(true, Ordering::SeqCst);
            })
            .map_err(CoreError::Io)?;

        Ok(InstanceAcquireResult::Primary {
            guard: SingleInstanceGuard {
                mutex_handle: RawHandle::new(mutex),
                pipe_wide,
                shutdown,
                done,
                server_thread: Some(server_thread),
            },
            rx,
        })
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;
    use std::io::{Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread::JoinHandle;
    use std::time::Duration;

    pub struct SingleInstanceGuard {
        sock_path: PathBuf,
        shutdown: Arc<AtomicBool>,
        server_thread: Option<JoinHandle<()>>,
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            self.shutdown.store(true, Ordering::SeqCst);
            let _ = UnixStream::connect(&self.sock_path);
            if let Some(handle) = self.server_thread.take() {
                let _ = handle.join();
            }
            let _ = std::fs::remove_file(&self.sock_path);
        }
    }

    pub fn acquire_or_forward(
        key: &str,
        target: Option<&LaunchTarget>,
    ) -> Result<InstanceAcquireResult, CoreError> {
        let safe_key: String = key
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
            .collect();
        let sock_path = std::env::temp_dir().join(format!("{safe_key}.sock"));

        let listener = match UnixListener::bind(&sock_path) {
            Ok(l) => l,
            Err(_) => {
                if let Ok(mut stream) = UnixStream::connect(&sock_path) {
                    let msg = IpcActivationMessage::from(target);
                    let mut payload = serde_json::to_vec(&msg)
                        .map_err(|err| CoreError::ParseError(err.to_string()))?;
                    payload.push(b'\n');
                    stream.write_all(&payload)?;
                    stream.flush()?;
                    return Ok(InstanceAcquireResult::ForwardedToExisting);
                }
                let _ = std::fs::remove_file(&sock_path);
                UnixListener::bind(&sock_path)?
            }
        };

        let _ = listener.set_nonblocking(false);
        let (tx, rx) = mpsc::unbounded_channel();
        let shutdown = Arc::new(AtomicBool::new(false));
        let thread_shutdown = Arc::clone(&shutdown);

        let server_thread = std::thread::Builder::new()
            .name("beardl-ipc-unix".to_string())
            .spawn(move || {
                for incoming in listener.incoming() {
                    if thread_shutdown.load(Ordering::SeqCst) {
                        break;
                    }
                    if let Ok(mut stream) = incoming {
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                        let mut text = String::new();
                        let _ = stream.read_to_string(&mut text);
                        for line in text.lines() {
                            let trimmed = line.trim();
                            if trimmed.is_empty() {
                                continue;
                            }
                            if let Ok(msg) = serde_json::from_str::<IpcActivationMessage>(trimmed) {
                                let _ = tx.send(msg.into_launch_target());
                            }
                        }
                    }
                    if thread_shutdown.load(Ordering::SeqCst) {
                        break;
                    }
                }
            })
            .map_err(CoreError::Io)?;

        Ok(InstanceAcquireResult::Primary {
            guard: SingleInstanceGuard {
                sock_path,
                shutdown,
                server_thread: Some(server_thread),
            },
            rx,
        })
    }
}

pub use platform::{SingleInstanceGuard, acquire_or_forward};

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;
    use tokio::time::timeout;

    static NEXT_TEST_KEY: AtomicU64 = AtomicU64::new(1);

    #[test]
    fn instance_key_matches_main_and_portable_hashing() {
        assert_eq!(instance_key(&["BearDL.exe".to_string()]), "BearDL.Main");

        let args = vec!["BearDL.exe".to_string(), "--PORTABLE".to_string()];
        assert_eq!(instance_key_for_exe(&args, None), "BearDL.Portable");

        let exe = Path::new(r"C:\Portable\BearDL\beardl.exe");
        let k1 = instance_key_for_exe(&args, Some(exe));
        let k2 = instance_key_for_exe(&args, Some(exe));
        assert_eq!(k1, k2);
        assert!(k1.starts_with("BearDL.Portable."));
        assert_eq!(k1.len(), "BearDL.Portable.".len() + 16);
    }

    #[tokio::test]
    async fn primary_receives_forwarded_activation_and_releases_cleanly_on_drop() {
        let seq = NEXT_TEST_KEY.fetch_add(1, Ordering::SeqCst);
        let key = format!("BearDL.Test.{}.{}", std::process::id(), seq);

        let (guard, mut rx) = match acquire_or_forward(&key, None).unwrap() {
            InstanceAcquireResult::Primary { guard, rx } => (guard, rx),
            InstanceAcquireResult::ForwardedToExisting => {
                panic!("expected first acquire to be primary")
            }
        };

        let target = LaunchTarget::Url("https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string());
        let second = acquire_or_forward(&key, Some(&target)).unwrap();
        assert!(matches!(second, InstanceAcquireResult::ForwardedToExisting));

        let received = timeout(Duration::from_secs(3), rx.recv())
            .await
            .expect("timed out waiting for IPC message")
            .expect("IPC channel closed unexpectedly");
        assert_eq!(received, Some(target));

        // Also test forwarding a bare activation (None)
        let third = acquire_or_forward(&key, None).unwrap();
        assert!(matches!(third, InstanceAcquireResult::ForwardedToExisting));
        let bare = timeout(Duration::from_secs(3), rx.recv())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(bare, None);

        // Dropping guard must release the mutex and shut down the pipe thread without hanging,
        // allowing a new primary instance to acquire the same key immediately afterward.
        drop(guard);

        let reacquired = acquire_or_forward(&key, None).unwrap();
        match reacquired {
            InstanceAcquireResult::Primary { guard: g2, .. } => drop(g2),
            InstanceAcquireResult::ForwardedToExisting => {
                panic!("expected key to be released after dropping primary guard")
            }
        }
    }
}
