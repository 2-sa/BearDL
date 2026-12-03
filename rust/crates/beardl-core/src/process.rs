use crate::models::AppSettings;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::process::Command;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const BUNDLED_PLUGIN_NAMES: [&str; 4] = [
    "cookie_challenge",
    "srt_fix",
    "tiktok_fix",
    "xhamster_subtitles",
];

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResolvedTools {
    pub ytdlp: Option<PathBuf>,
    pub ffmpeg: Option<PathBuf>,
    pub deno: Option<PathBuf>,
    pub aria2c: Option<PathBuf>,
}

/// Configures a background child process command so that Windows does not flash a console window
/// and the process is cleaned up if its handle is dropped.
pub fn configure_background_command(cmd: &mut Command) {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.kill_on_drop(true);
}

/// Terminates a running child process tree cleanly.
pub async fn kill_process_tree(pid: u32) {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("taskkill");
        cmd.args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        configure_background_command(&mut cmd);
        let _ = cmd.status().await;
    }

    #[cfg(not(windows))]
    {
        let mut cmd = Command::new("kill");
        cmd.args(["-TERM", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        configure_background_command(&mut cmd);
        let _ = cmd.status().await;
    }
}

/// Suspends every thread of `pid` and all of its descendant processes on Windows.
pub fn suspend_process_tree(pid: u32) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        win_process_tree::set_suspended(pid, true)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        Ok(())
    }
}

/// Resumes every thread of `pid` and all of its descendant processes on Windows.
pub fn resume_process_tree(pid: u32) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        win_process_tree::set_suspended(pid, false)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        Ok(())
    }
}

#[cfg(windows)]
mod win_process_tree {
    use std::collections::{HashMap, HashSet, VecDeque};
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentThreadId, OpenThread, ResumeThread, SuspendThread, THREAD_SUSPEND_RESUME,
    };

    struct HandleGuard(HANDLE);

    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    fn collect_process_tree(root_pid: u32) -> std::io::Result<HashSet<u32>> {
        if root_pid == 0 {
            return Ok(HashSet::new());
        }

        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error());
        }
        let _snapshot_guard = HandleGuard(snapshot);

        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

        if unsafe { Process32FirstW(snapshot, &mut entry) } != 0 {
            loop {
                if entry.th32ProcessID != 0 {
                    children
                        .entry(entry.th32ParentProcessID)
                        .or_default()
                        .push(entry.th32ProcessID);
                }
                entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
                if unsafe { Process32NextW(snapshot, &mut entry) } == 0 {
                    break;
                }
            }
        }

        let mut pids = HashSet::new();
        let mut queue = VecDeque::new();
        pids.insert(root_pid);
        queue.push_back(root_pid);

        while let Some(cur) = queue.pop_front() {
            if let Some(kids) = children.get(&cur) {
                for &kid in kids {
                    if pids.insert(kid) {
                        queue.push_back(kid);
                    }
                }
            }
        }

        Ok(pids)
    }

    pub fn set_suspended(root_pid: u32, suspend: bool) -> std::io::Result<()> {
        let pids = collect_process_tree(root_pid)?;
        if pids.is_empty() {
            return Ok(());
        }

        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error());
        }
        let _snapshot_guard = HandleGuard(snapshot);

        let current_tid = unsafe { GetCurrentThreadId() };
        let mut entry: THREADENTRY32 = unsafe { std::mem::zeroed() };
        entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;

        if unsafe { Thread32First(snapshot, &mut entry) } != 0 {
            loop {
                if entry.th32ThreadID != current_tid && pids.contains(&entry.th32OwnerProcessID) {
                    let thread_handle =
                        unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID) };
                    if !thread_handle.is_null() && thread_handle != INVALID_HANDLE_VALUE {
                        let _thread_guard = HandleGuard(thread_handle);
                        unsafe {
                            if suspend {
                                SuspendThread(thread_handle);
                            } else {
                                ResumeThread(thread_handle);
                            }
                        }
                    }
                }
                entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
                if unsafe { Thread32Next(snapshot, &mut entry) } == 0 {
                    break;
                }
            }
        }

        Ok(())
    }
}

/// Resolves an executable path from user configuration, the executable's directory, or `PATH`.
pub fn resolve_executable(configured: Option<&Path>, default_name: &str) -> Option<PathBuf> {
    if let Some(path) = configured
        && !path.as_os_str().is_empty()
    {
        return if path.is_file() {
            Some(path.to_path_buf())
        } else {
            None
        };
    }

    if let Ok(exe_path) = std::env::current_exe()
        && let Some(exe_dir) = exe_path.parent()
        && let Some(found) = find_executable_in_dir(exe_dir, default_name)
    {
        return Some(found);
    }

    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        if let Some(found) = find_executable_in_dir(&dir, default_name) {
            return Some(found);
        }
    }
    None
}

fn find_executable_in_dir(dir: &Path, default_name: &str) -> Option<PathBuf> {
    let candidate = dir.join(default_name);
    if candidate.is_file() {
        return Some(candidate);
    }
    #[cfg(windows)]
    {
        for ext in ["exe", "cmd", "bat"] {
            let with_ext = dir.join(format!("{default_name}.{ext}"));
            if with_ext.is_file() {
                return Some(with_ext);
            }
        }
    }
    None
}

/// Resolves all external tools (`yt-dlp`, `ffmpeg`, `deno`, `aria2c`) from `settings` or `PATH`.
pub fn resolve_all_tools(settings: &AppSettings) -> ResolvedTools {
    ResolvedTools {
        ytdlp: resolve_executable(settings.ytdlp_path.as_deref(), "yt-dlp"),
        ffmpeg: resolve_executable(settings.ffmpeg_path.as_deref(), "ffmpeg"),
        deno: resolve_executable(settings.deno_path.as_deref(), "deno"),
        aria2c: resolve_executable(settings.aria2c_path.as_deref(), "aria2c"),
    }
}

/// Splits a command-line string into arguments, handling single quotes, double quotes,
/// and backslash escaping outside and inside double quotes.
pub fn split_command_line(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut in_single = false;
    let mut in_double = false;
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_single {
            if ch == '\'' {
                in_single = false;
            } else {
                current.push(ch);
            }
            continue;
        }

        if in_double {
            match ch {
                '"' => {
                    in_double = false;
                }
                '\\' => {
                    if let Some(&next) = chars.peek()
                        && matches!(next, '"' | '\\')
                    {
                        current.push(next);
                        chars.next();
                    } else {
                        current.push('\\');
                    }
                }
                _ => current.push(ch),
            }
            continue;
        }

        match ch {
            c if c.is_whitespace() => {
                if in_token {
                    args.push(std::mem::take(&mut current));
                    in_token = false;
                }
            }
            '\'' => {
                in_single = true;
                in_token = true;
            }
            '"' => {
                in_double = true;
                in_token = true;
            }
            '\\' => {
                in_token = true;
                if let Some(next) = chars.next() {
                    current.push(next);
                } else {
                    current.push('\\');
                }
            }
            _ => {
                in_token = true;
                current.push(ch);
            }
        }
    }

    if in_token {
        args.push(current);
    }
    args
}

/// Resolves bundled `yt-dlp` plugin directories (`--plugin-dir` targets) relative to
/// the current executable, current working directory, and their ancestors.
pub fn resolve_bundled_plugin_dirs() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        for ancestor in parent.ancestors() {
            roots.push(ancestor.to_path_buf());
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        for ancestor in cwd.ancestors() {
            roots.push(ancestor.to_path_buf());
        }
    }
    resolve_bundled_plugin_dirs_from(&roots)
}

pub fn resolve_bundled_plugin_dirs_from(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut seen_roots = HashSet::new();
    let mut result = Vec::new();
    let mut seen_dirs = HashSet::new();

    for root in roots {
        if !seen_roots.insert(root.clone()) {
            continue;
        }

        let mut found_for_root = Vec::new();

        let flat_plugins = root.join("plugins");
        if flat_plugins.join("yt_dlp_plugins").is_dir() {
            found_for_root.push(flat_plugins);
        }

        let repo_plugins = root.join("resources").join("yt-dlp-plugins");
        if repo_plugins.is_dir() {
            for plugin in BUNDLED_PLUGIN_NAMES {
                let plugin_dir = repo_plugins.join(plugin);
                if plugin_dir.join("yt_dlp_plugins").is_dir() {
                    found_for_root.push(plugin_dir);
                }
            }
        }

        if !found_for_root.is_empty() {
            for dir in found_for_root {
                if seen_dirs.insert(dir.clone()) {
                    result.push(dir);
                }
            }
            break;
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn resolve_configured_file_when_present_and_rejects_missing() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("yt-dlp.exe");
        std::fs::write(&file, b"stub").unwrap();

        assert_eq!(resolve_executable(Some(&file), "yt-dlp"), Some(file));
        let missing = dir.path().join("missing.exe");
        assert_eq!(resolve_executable(Some(&missing), "yt-dlp"), None);
    }

    #[test]
    fn split_command_line_handles_quotes_and_escapes() {
        assert!(split_command_line("   \t\n  ").is_empty());
        assert_eq!(
            split_command_line(r#"--proxy "http://127.0.0.1:8080" --ua 'My Agent/1.0'"#),
            vec!["--proxy", "http://127.0.0.1:8080", "--ua", "My Agent/1.0"]
        );
        assert_eq!(
            split_command_line(r#"--note "say \"hi\"" --win "C:\Program Files\bin" --esc foo\ bar"#),
            vec![
                "--note",
                "say \"hi\"",
                "--win",
                r"C:\Program Files\bin",
                "--esc",
                "foo bar"
            ]
        );
        assert_eq!(
            split_command_line(r#"--empty "" --single-back 'a\b'"#),
            vec!["--empty", "", "--single-back", r"a\b"]
        );
    }

    #[test]
    fn resolve_bundled_plugin_dirs_finds_repo_and_installed_layouts() {
        let dirs = resolve_bundled_plugin_dirs();
        assert_eq!(dirs.len(), 4);
        for name in BUNDLED_PLUGIN_NAMES {
            assert!(
                dirs.iter().any(|d| d.ends_with(name) && d.join("yt_dlp_plugins").is_dir()),
                "expected bundled plugin '{name}' in {dirs:?}"
            );
        }

        let tmp = tempdir().unwrap();
        let installed_plugins = tmp.path().join("plugins").join("yt_dlp_plugins");
        std::fs::create_dir_all(&installed_plugins).unwrap();
        let installed = resolve_bundled_plugin_dirs_from(&[tmp.path().to_path_buf()]);
        assert_eq!(installed, vec![tmp.path().join("plugins")]);
    }

    #[test]
    fn resolve_all_tools_uses_configured_paths() {
        let tmp = tempdir().unwrap();
        let ytdlp = tmp.path().join("yt-dlp.exe");
        let ffmpeg = tmp.path().join("ffmpeg.exe");
        let deno = tmp.path().join("deno.exe");
        let aria2c = tmp.path().join("aria2c.exe");
        for p in [&ytdlp, &ffmpeg, &deno, &aria2c] {
            std::fs::write(p, b"stub").unwrap();
        }

        let settings = AppSettings {
            ytdlp_path: Some(ytdlp.clone()),
            ffmpeg_path: Some(ffmpeg.clone()),
            deno_path: Some(deno.clone()),
            aria2c_path: Some(aria2c.clone()),
            ..AppSettings::default()
        };
        let resolved = resolve_all_tools(&settings);
        assert_eq!(resolved.ytdlp, Some(ytdlp));
        assert_eq!(resolved.ffmpeg, Some(ffmpeg));
        assert_eq!(resolved.deno, Some(deno));
        assert_eq!(resolved.aria2c, Some(aria2c));
    }

    #[tokio::test]
    async fn suspend_resume_and_kill_suspended_process_tree() {
        #[cfg(windows)]
        let mut cmd = {
            let mut c = Command::new("cmd.exe");
            c.args(["/C", "ping -n 30 127.0.0.1 >nul"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            configure_background_command(&mut c);
            c
        };
        #[cfg(not(windows))]
        let mut cmd = {
            let mut c = Command::new("sh");
            c.args(["-c", "sleep 30"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            configure_background_command(&mut c);
            c
        };

        let mut child = cmd.spawn().unwrap();
        let pid = child.id().unwrap();

        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        suspend_process_tree(pid).unwrap();
        resume_process_tree(pid).unwrap();
        suspend_process_tree(pid).unwrap();

        // Killing a suspended process tree must complete promptly without hanging.
        resume_process_tree(pid).unwrap();
        kill_process_tree(pid).await;
        let _ = child.kill().await;
        let status = tokio::time::timeout(std::time::Duration::from_secs(5), child.wait())
            .await
            .expect("child process should exit promptly after kill_process_tree");
        assert!(status.is_ok());
    }
}
