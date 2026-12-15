# Desktop App Performance, Memory & Code Slimming — Design

## Intent & Why
Make both the original C# desktop app (`BearDL`) and the Rust + GPUI desktop app (`BearDL-rust-gpui`) noticeably faster to launch, lighter on RAM/GPU/CPU during active use, and significantly leaner in code size — **without breaking any functionality or removing any user-facing feature**.

## Goals, Non-Goals & Anti-Goals
- **Goals:**
  1. **Faster Startup:** Defer non-blocking startup work (tool probing, initial history list query) off the first-frame path so the window opens immediately.
  2. **Much Lower RAM / GPU Memory:**
     - Rust: Downscale cached thumbnails to `192×108` before storing in `thumbnail_cache_ui` (and cap at 48 entries instead of 96 full-resolution images), bound Tokio worker threads to `worker_threads(2)` / `max_blocking_threads(4)`.
     - C#: Bound `ThumbnailService` cache with a fixed-size LRU (`64` entries, `2 MB` per-image cap) instead of an unbounded dictionary; configure Workstation GC (`ServerGarbageCollection=false`) and `OptimizationPreference=Speed` in `Nickvision.Parabolic.WinUI.csproj`.
  3. **Lower CPU & Smoother UI During Active Downloads:**
     - Rust: Throttle progress events to `200ms` and skip `cx.notify()` when visible progress/speed/ETA has not changed.
     - C#: Coalesce `DownloadRow.TriggerProgressState` UI updates (`150ms`) and skip redundant `VisualState`, `Glyph`, and `Text` writes when unchanged.
  4. **Leaner Release Binaries:** Add `[profile.release]` (`opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`) to `BearDL-rust-gpui/rust/Cargo.toml`.
  5. **Code Slimming (Zero Feature Loss):** Deduplicate repetitive UI builder boilerplate in `beardl-ui` (`views/settings.rs`, `views/add_download.rs`, `views/shell.rs`) into shared compact helpers, and remove genuinely dead/unused helpers across both repos while preserving 100% of features, tests, Arabic RTL, and WinUI 3 1:1 visual parity.
- **Non-Goals:**
  - Removing any user feature, setting, dialog, or platform support.
  - Modifying `yt-dlp` / `FFmpeg` download protocols or network behavior.
- **Anti-Goals:**
  - Never delete code that is used by tests, GTK/macOS builds, or edge-case flows (e.g., batch files, crash recovery, keyring, subtitles, post-processor args).
  - Never regress Arabic RTL layout, toggle direction, titlebar drag/maximize, or blinking text caret.

## Approaches Considered
1. **Approach A (Performance & Memory only):** Captures all runtime speed/RAM gains but leaves repetitive UI boilerplate untouched.
2. **Approach A + Safe Code Slimming (Selected):** Delivers all runtime startup/RAM/CPU/binary-size gains AND aggressively deduplicates repetitive code & removes dead code safely without touching any feature.
3. **Approach B (+ Full List Virtualization):** Deferred unless queues of 500+ items are needed, to avoid risking RTL scroll/variable-height regressions.

## Constraints
- **LOCAL ONLY:** Keep all changes local in `C:\Users\PC\Documents\Projects\BearDL` (`main`) and `C:\Users\PC\Documents\Projects\BearDL-rust-gpui` (`rust-gpui`); no `git commit`, `git push`, or release dispatch until explicitly authorized.
- **No installations:** Never install SDKs or build tools on the device.
- **No Swarm:** Execute directly (or via standard single-step subagents if needed — never call `swarm`).
- **Preserve pre-existing local edits:** Keep the Classic-default layout changes and Option 4 logo assets intact in both repos.
