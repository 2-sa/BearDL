# BearDL Rust + GPUI MVP Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use `superpowers:subagent-driven-development` to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a native, fast-starting BearDL MVP desktop application on Windows using Rust and GPUI (`beardl-ui` + `beardl-core`), with authentic Arabic UI copy (`arabic-ui`), verified RTL/BiDi layout, silent background `yt-dlp`/`ffmpeg` execution, and end-to-end download verification.

**Architecture:** `beardl-core` (already built and passing 19 tests) owns settings persistence, URL extraction, `yt-dlp` JSON/progress parsing, and a bounded concurrent `tokio` download queue with Windows `CREATE_NO_WINDOW`. `beardl-ui` wraps `beardl-core` via a non-blocking `CoreBridge` (dedicated `tokio` runtime + `async_channel` event pump to GPUI) and renders a compact `800×600` GPUI desktop window with RTL mirroring, isolated LTR numeric/URL chips, discovery & quality picker, live queue cards, and settings.

**Tech Stack:** Rust 1.100.1 (`edition = "2024"`), `gpui 0.2.2` (vendored with DirectWrite `bidiLevel`/RTL fix in `rust/vendor/gpui`), `tokio 1`, `async-channel`, `serde`/`serde_json`, `yt-dlp`, `ffmpeg`.

## Global Constraints

1. Work ONLY inside `C:\Users\PC\Documents\Projects\BearDL-rust-gpui`. NEVER touch `C:\Users\PC\Documents\Projects\BearDL` (`main` has 5 uncommitted files that must remain untouched).
2. Do NOT commit or push any changes (local-only until explicit user authorization per `AGENTS.md`).
3. Use `#![windows_subsystem = "windows"]` in `beardl-ui/src/main.rs` and `CREATE_NO_WINDOW` (`0x0800_0000`) for all spawned child processes (`yt-dlp`, `ffmpeg`, `explorer.exe`).
4. Follow `arabic-ui`: buttons use المصدر (`جلب المعلومات`, `بدء التنزيل`, `إلغاء`, `إعادة المحاولة`, `فتح المجلد`, `مسح`, `حفظ الإعدادات`, `إعادة الفحص`); placeholders use فعل الأمر (`أدخل رابط الوسائط`, `أدخل مسار مجلد الحفظ`, `أدخل مسار yt-dlp`, `أدخل مسار ffmpeg`); status badges use اسم الفاعل/المفعول (`بانتظار التنزيل`, `جارٍ التنزيل`, `قيد المعالجة`, `مكتمل`, `ملغى`, `متعذّر`); dynamic counters use CLDR 6-category Arabic pluralization; zero translationese.
5. Mirror horizontal rows with `flex_row_reverse()` in RTL and `flex_row()` in LTR; align text columns `items_end()` in RTL and `items_start()` in LTR; progress bar fill `justify_end()` in RTL / `justify_start()` in LTR; toggle knob in Arabic RTL has OFF on right (`justify_end`) and ON on left (`justify_start`).
6. Isolate EVERY numeric, percentage, speed, ETA, URL, and file-path token inside its own separate LTR `div()` child so DirectWrite never flips `%` or `MB/s`.
7. Never block GPUI's UI thread; run discovery and downloads asynchronously via `CoreBridge` and update UI via `cx.spawn` + `cx.notify()`.
8. Always prepend `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"` before `cargo`/`rustc` commands.

## Review Focus

1. DirectWrite RTL/BiDi isolation: percentages (`65%`), speeds (`14.2 MiB/s`), ETAs (`00:42`), and URLs must render left-to-right cleanly inside Arabic RTL cards without character reversal.
2. Non-blocking discovery & downloads: pressing `جلب المعلومات` or running multiple concurrent downloads must keep the UI responsive (text input, tab switching, cancel button).
3. Missing or misconfigured `yt-dlp`/`ffmpeg`: attempting discovery or download when tools are missing must show a clear Arabic/English error without panicking or leaving stuck spinners.
4. Process cleanup on cancel/close: cancelling a running download or closing the window must invoke `DownloadManager::shutdown()` / `cancel()` so no orphaned `yt-dlp`/`ffmpeg` processes remain.
5. Arabic CLDR 6-category pluralization: dynamic counters (`0`, `1`, `2`, `3..10`, `11..99`, `100+`) must format grammatically without raw `count + " " + noun` concatenation.

---

### Task 1: `beardl-ui` Foundation (`theme`, `i18n`, `rtl`, `runtime`, `app`, `main`)

**Files:**
- Modify: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\Cargo.toml`
- Create: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\Cargo.toml`
- Create: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\theme.rs`
- Create: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\i18n.rs`
- Create: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\rtl.rs`
- Create: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\runtime.rs`
- Create: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\views\mod.rs`
- Create: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\app.rs`
- Create: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\main.rs`

**Interfaces:**
- Consumes: `beardl_core::{config, error::CoreError, models::*, process::resolve_executable, queue::DownloadManager, ytdlp::discover_media}`
- Produces: `ThemePalette::resolve(ThemeMode, WindowAppearance)`, `Strings::for_lang(Language)`, `format_arabic_count(usize, ArabicPluralForms)`, `rtl::{row_dir, align_start, ltr_chip}`, `CoreBridge`, `BearDlApp`, `AppTab` (`Downloads`, `Settings`), `UiDownloadItem`

- [ ] **Step 1:** Add `"crates/beardl-ui"` to `rust/Cargo.toml` workspace members and create `rust/crates/beardl-ui/Cargo.toml` (`gpui = "0.2.2"`, `beardl-core = { path = "../beardl-core" }`, `tokio = { version = "1", features = ["rt-multi-thread", "sync", "time"] }`, `async-channel = "2"`).
- [ ] **Step 2:** Write `i18n.rs` with CLDR 6-category `format_arabic_count` unit tests and `theme.rs` with `ThemePalette::resolve` unit tests; run `cargo test -p beardl-ui` to verify RED then GREEN.
- [ ] **Step 3:** Implement `rtl.rs` (`row_dir`, `align_start`, `ltr_chip`), `runtime.rs` (`CoreBridge` owning `tokio::runtime::Runtime`, `Arc<DownloadManager>`, `AppSettings`, forwarding `DownloadEvent`s to an `async_channel::Receiver<DownloadEvent>`, and `spawn_discovery`), `views/mod.rs`, `app.rs`, and `main.rs` (`#![windows_subsystem = "windows"]`, `800×600`, `window.activate_window()`, `cx.activate(true)`).
- [ ] **Step 4:** Verify `cargo test -p beardl-ui` and `cargo check --workspace` pass with 0 errors and 0 warnings in `beardl-ui`.

### Task 2: Add Download Bar, Async Discovery & Quality Picker (`views/add_download.rs`)

**Files:**
- Create: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\views\add_download.rs`
- Modify: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\views\mod.rs`
- Modify: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\app.rs`

**Interfaces:**
- Consumes: `CoreBridge`, `Strings`, `ThemePalette`, `rtl`, `beardl_core::models::{DownloadRequest, MediaInfo, QualityPreset}`
- Produces: `AddDownloadState`, `QualityChoice`, `build_quality_choices(&MediaInfo, &Strings) -> Vec<QualityChoice>`, `format_duration(u64) -> String`, `render_add_download(...)`

- [ ] **Step 1:** Write unit tests in `add_download.rs` for `format_duration` (`42 -> "00:42"`, `3665 -> "01:01:05"`) and `build_quality_choices` (includes `BestVideo`, deduplicated top resolutions preserving `has_audio`, plus `MP3` and `M4A` audio-only options even when `has_audio_formats` is `false`).
- [ ] **Step 2:** Implement `AddDownloadState` with focusable URL input (`FocusHandle`, typing, Backspace, `Ctrl+V` paste, `Enter` to discover, `Esc` to clear), `جلب المعلومات` button, non-blocking discovery status/error banner, compact `MediaInfo` card with selectable quality pills, LTR-isolated save folder display, and `بدء التنزيل` / `إغلاق` actions wired in `BearDlApp`.
- [ ] **Step 3:** Verify `cargo test -p beardl-ui` and `cargo check --workspace` pass cleanly.

### Task 3: Download Queue List & Download Cards (`views/queue_list.rs`)

**Files:**
- Create: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\views\queue_list.rs`
- Modify: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\views\mod.rs`
- Modify: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\app.rs`

**Interfaces:**
- Consumes: `CoreBridge`, `Strings`, `ThemePalette`, `rtl`, `beardl_core::models::{DownloadEvent, DownloadId, DownloadProgress, DownloadRequest, DownloadStatus}`, `beardl_core::process::CREATE_NO_WINDOW`
- Produces: `QueueFilter` (`All`, `Active`, `Completed`, `Failed`), `UiDownloadItem`, `apply_download_event(&mut Vec<UiDownloadItem>, DownloadEvent)`, `render_queue_section(...)`

- [ ] **Step 1:** Write unit tests in `queue_list.rs` for `apply_download_event` (`Added -> Running -> Progress -> Completed`, `Failed`, `Cancelled`) and `QueueFilter` filtering/counting.
- [ ] **Step 2:** Implement filter tabs with CLDR-pluralized counts, empty state card, scrollable queue container, and `DownloadCard` rendering mirrored header, RTL/LTR progress bar fill, separate `ltr_chip` telemetry items (`65%`, `14.2 MiB/s`, `00:42`), and `إلغاء` / `إعادة المحاولة` / `فتح المجلد` (using `explorer.exe` with `CREATE_NO_WINDOW`) / `مسح` actions; wire `cx.spawn` async `async_channel` event loop in `BearDlApp`.
- [ ] **Step 3:** Verify `cargo test -p beardl-ui` and `cargo check --workspace` pass cleanly.

### Task 4: Basic Settings Panel (`views/settings.rs`)

**Files:**
- Create: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\views\settings.rs`
- Modify: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\views\mod.rs`
- Modify: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\app.rs`

**Interfaces:**
- Consumes: `CoreBridge`, `Strings`, `ThemePalette`, `rtl`, `beardl_core::models::{AppSettings, Language, ThemeMode}`, `beardl_core::process::resolve_executable`
- Produces: `SettingsViewState`, `ToolStatus`, `render_settings_view(...)`

- [ ] **Step 1:** Write unit tests in `settings.rs` for `SettingsViewState::to_settings` (clamping concurrency `1..=10`, trimming empty tool paths to `None`, preserving Arabic/spaced paths).
- [ ] **Step 2:** Implement mirrored settings cards (save directory input + `فتح المجلد`, language segmented toggle `العربية`/`English`, theme segmented toggle `النظام`/`فاتح`/`داكن`, concurrency `1..=10` stepper, `yt-dlp` and `ffmpeg` path inputs with live `متوفر`/`غير موجود` badges, `إعادة الفحص` and `حفظ الإعدادات` buttons) wired into `BearDlApp`.
- [ ] **Step 3:** Verify `cargo test --workspace` and `cargo check --workspace` pass cleanly.

### Task 5 (Phase 3): Tool Setup, Release Build, Live E2E Verification, Benchmarks & Final Review

- [ ] **Step 1:** Install `yt-dlp.yt-dlp` and `Gyan.FFmpeg` via `winget` and verify both are discoverable.
- [ ] **Step 2:** Run `cargo test --workspace` and `cargo build --release -p beardl-ui`.
- [ ] **Step 3:** Run real live discovery + download test via `beardl-core` against a short public test video into a temp directory; verify file creation, zero `.description` files, and clean up temp dir.
- [ ] **Step 4:** Launch release `beardl-ui.exe`, measure startup/RAM, capture and inspect screenshot via `read_file`.
- [ ] **Step 5:** Dispatch Final Whole-Branch Reviewer subagent (`Model: "pro"`), address any Critical/Important findings, re-verify tests/build/screenshot, confirm `main` untouched and `git diff --check` clean.
