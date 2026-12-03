# BearDL Full-Parity Rust + GPUI Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Convert the full BearDL (.NET 10 WinUI 3 + GTK) media downloader application — including all themes, Modern & Classic layouts, ~40 settings, playlist/batch/subtitle/trimming options, SQLite history/recovery, duplicate detection, DPAPI keyring, thumbnails, system suspend guard, GitHub updater, and single-instance `parabolic://` protocol handling — into native Rust + GPUI (`beardl-core` + `beardl-ui`).

**Architecture:** `beardl-core` holds all headless business logic, `yt-dlp`/tool orchestration, SQLite history & recovery (`rusqlite` bundled), DPAPI keyring, thumbnail LRU cache, power guard, GitHub updater, and Windows single-instance named-pipe IPC. `beardl-ui` renders a windowless (`#![windows_subsystem = "windows"]`) GPUI desktop app powered by BearDL's semantic Light/Dark/System palettes, switchable Modern (sidebar + QuickUrlCard) and Classic (menu bar + Home + toolbar) layouts, full Arabic RTL / English LTR fidelity, native `rfd` file/folder dialogs, and non-blocking `CoreBridge` async messaging.

**Tech Stack:** Rust `1.100.1` (`edition = "2024"`), vendored & RTL-patched `gpui 0.2.2`, `tokio`, `rusqlite` (bundled), `reqwest` (`rustls-tls`), `chrono`, `url`, `base64`, `rfd`, `windows-sys 0.59`, `serde`/`serde_json`, `yt-dlp` + `ffmpeg`.

**Spec:** Full feature parity derived directly from `Nickvision.Parabolic.Shared/` and `Nickvision.Parabolic.WinUI/` in branch `rust-gpui` (`C:\Users\PC\Documents\Projects\BearDL-rust-gpui`).

## Global Constraints

- Work **ONLY** inside the isolated worktree `C:\Users\PC\Documents\Projects\BearDL-rust-gpui` (branch `rust-gpui`). **NEVER** modify, stash, or touch `C:\Users\PC\Documents\Projects\BearDL` (`main`).
- **DO NOT run `git commit` or `git push`** unless explicitly authorized by the user (`AGENTS.md` overrides superpowers commit steps; keep changes local and clean).
- Always refresh `PATH` in PowerShell before Cargo/tool commands:
  `$env:PATH = "$env:USERPROFILE\.cargo\bin;" + [Environment]::GetEnvironmentVariable("Path","Machine") + ";" + [Environment]::GetEnvironmentVariable("Path","User")`
- Always stop any running `beardl-ui` instance before building the release binary:
  `Stop-Process -Name beardl-ui -Force -ErrorAction SilentlyContinue`
- Keep `#![windows_subsystem = "windows"]` in `rust/crates/beardl-ui/src/main.rs` and `creation_flags(0x0800_0000)` (`CREATE_NO_WINDOW`) on **every** spawned child process (`yt-dlp`, `ffmpeg`, `deno`, `aria2c`, `taskkill`, `explorer.exe`) so no console window flashes on Windows.
- Apply `arabic-ui` skill rules strictly: buttons use المصدر (`إضافة تنزيل`, `بدء التنزيل`, `إلغاء`, `إعادة المحاولة`, `حفظ`, `مسح`, `استئناف الكل`, `إيقاف الكل`), placeholders use فعل الأمر without `هنا` (`أدخل رابط الوسائط`, `ابحث في السجل`), status badges use اسم الفاعل/المفعول (`جارٍ التنزيل`, `مكتمل`, `متعذّر`, `ملغى`, `متوقف مؤقتًا`, `بانتظار التنزيل`), dynamic counts use CLDR 6-category Arabic pluralization, toggle switches in Arabic RTL have OFF on the right and ON on the left, all URLs/paths/times/speeds/percentages/logs are isolated in LTR `rtl::ltr_chip` elements, and Arabic `translation_credits` remains `""`.

## Review Focus

1. **Settings Backward Compatibility:** Existing MVP `rust-settings.json` (with only 6 fields) must deserialize cleanly into the expanded `AppSettings` via `#[serde(default)]` with sensible defaults and clamped bounds (`max_concurrent_downloads: 1..=10`, `speed_limit_kib: 512..=10240`, `aria_max_connections_per_server: 1..=16`, `aria_min_split_size_mib: 1..=1024`, `postprocessing_threads: 1..=cpus`).
2. **One-Time Export Description Guard:** `export_description` must NEVER be persisted in `AppSettings` or `PreviousDownloadOptions`, must reset to `false` every time Add Download opens, and `yt-dlp` must receive `--no-write-description` unless explicitly enabled for that single download.
3. **Duplicate & Playlist Scale Safety:** SQLite `HistoryStore::get_saved_files` must batch `IN (...)` queries in chunks of 256 parameters (tested with 300+ URLs); playlist flattening must enforce max recursion depth 16 and cycle detection via visited URL set.
4. **Windows Process & Pause Safety:** Every child process must use `CREATE_NO_WINDOW`; cancelling or shutting down a **paused** download must resume/kill its process tree cleanly without hanging or leaking orphans; `PreventSuspendGuard` (`SetThreadExecutionState`) must clear back to `ES_CONTINUOUS` when the active queue becomes idle or drops.
5. **RTL / BiDi & Theme Fidelity:** Arabic RTL must render toggle switches with OFF=right / ON=left, progress bars right-to-left, sidebar on the right in Arabic and left in English, and isolate all technical strings (URLs, paths, `HH:MM:SS`, speeds, percentages, logs) as LTR.

---

### Task 1: Full Settings Model, MediaFileType, PostProcessorArgument, TimeFrame, BatchFile, M3U & LaunchUrlParser (`beardl-core`)

**Files:**
- Modify: `rust/crates/beardl-core/Cargo.toml`
- Modify: `rust/crates/beardl-core/src/models.rs`
- Modify: `rust/crates/beardl-core/src/config.rs`
- Modify: `rust/crates/beardl-core/src/lib.rs`
- Create: `rust/crates/beardl-core/src/batch.rs`
- Create: `rust/crates/beardl-core/src/launch_url.rs`

**Interfaces:**
- Produces in `beardl_core::models`: `LayoutMode`, `HistoryLength`, `MediaFileType`, `VideoCodec`, `AudioCodec`, `FrameRate`, `SubtitleFormat`, `Browser`, `PostProcessor`, `PpExecutable`, `PostProcessorArgument`, `SubtitleLanguage`, `TimeFrame`, `CredentialPair`, `PreviousDownloadOptions`, expanded `AppSettings` (~40 BearDL settings).
- Produces in `beardl_core::batch`: `BatchFileEntry`, `parse_batch_content(&str) -> Vec<BatchFileEntry>`, `M3uFile`.
- Produces in `beardl_core::launch_url`: `LaunchTarget`, `parse_launch_url(&str) -> Option<String>`, `parse_launch_args(&[String]) -> Option<LaunchTarget>`.

- [ ] **Step 1:** Update `rust/crates/beardl-core/Cargo.toml` with `url`, `chrono`, `rusqlite` (`bundled`), `reqwest` (`rustls-tls`, `json`), `base64`, and Windows `windows-sys 0.59` features (`Win32_Foundation`, `Win32_System_Power`, `Win32_Security_Cryptography`, `Win32_System_Memory`, `Win32_System_Threading`, `Win32_Storage_FileSystem`, `Win32_System_Pipes`, `Win32_System_Diagnostics_ToolHelp`).
- [ ] **Step 2:** Expand `models.rs` and `config.rs` with all BearDL enums, `PostProcessorArgument::to_ytdlp_arg()`, `TimeFrame::parse()`, `PreviousDownloadOptions` (without `export_description`), full `AppSettings` with `#[serde(default)]` per-field backward compatibility and `normalized()` clamping.
- [ ] **Step 3:** Create `batch.rs` and `launch_url.rs` and expose them in `lib.rs`.
- [ ] **Step 4:** Add unit tests pinning MVP `rust-settings.json` 6-field compatibility, `MediaFileType` helpers, `PostProcessorArgument`, `TimeFrame::parse`, `parse_batch_content`, `M3uFile`, and `parse_launch_url`/`parse_launch_args`.
- [ ] **Step 5:** Run `cargo test -p beardl-core` and confirm all tests pass.

---

### Task 2: Full `yt-dlp` Engine — Discovery, Playlists, Subtitles, All Options & Bundled Plugins (`beardl-core`)

**Files:**
- Modify: `rust/crates/beardl-core/src/ytdlp.rs`
- Modify: `rust/crates/beardl-core/src/models.rs`
- Modify: `rust/crates/beardl-core/src/process.rs`

**Interfaces:**
- Consumes: Task 1 models (`AppSettings`, `MediaFileType`, `SubtitleLanguage`, `TimeFrame`, `CredentialPair`, `PostProcessorArgument`).
- Produces: `DiscoveryResult` (`Single(Box<MediaInfo>)` | `Playlist { ... }`), `split_command_line(&str) -> Vec<String>`, `resolve_bundled_plugin_dirs() -> Vec<PathBuf>`, `parse_discovery_json`, `build_discovery_args`, `build_download_args`, `discover_media_with_settings`.

- [ ] **Step 1:** Expand `MediaInfo` with `subtitles: Vec<SubtitleLanguage>`, add `DiscoveryResult`, and expand `DownloadRequest` cleanly with `file_type`, `custom_filename`, `subtitle_languages`, `split_chapters`, `export_description`, `exclude_from_history`, `time_frame`, `credential`, `post_processor_arg`, `thumbnail_url`, `duration_secs`.
- [ ] **Step 2:** Implement `split_command_line` and `resolve_bundled_plugin_dirs` locating `resources/yt-dlp-plugins/{cookie_challenge,srt_fix,tiktok_fix,xhamster_subtitles}`.
- [ ] **Step 3:** Implement recursive playlist JSON flattening (max depth 16 + visited cycle guard) and subtitle extraction (`subtitles` + conditional `automatic_captions`).
- [ ] **Step 4:** Implement `build_discovery_args` and `build_download_args` supporting all containers, codecs, FPS, subtitles, SponsorBlock, speed limit, proxy, cookies, `aria2c`, `deno`, metadata/thumbnail/chapter embedding, `--split-chapters`, `--write-description`/`--no-write-description`, time-frame trimming, credentials, and custom args.
- [ ] **Step 5:** Add unit tests and run `cargo test -p beardl-core`.

---

### Task 3: SQLite History, Duplicate Detector, Crash Recovery & DPAPI Keyring (`beardl-core`)

**Files:**
- Create: `rust/crates/beardl-core/src/history.rs`
- Create: `rust/crates/beardl-core/src/duplicates.rs`
- Create: `rust/crates/beardl-core/src/recovery.rs`
- Create: `rust/crates/beardl-core/src/keyring.rs`
- Modify: `rust/crates/beardl-core/src/lib.rs`, `rust/crates/beardl-core/src/error.rs`

**Interfaces:**
- Produces: `HistoryStore`, `HistoricDownload`, `HistorySort`, `DuplicateDownload`, `DuplicateReason`, `find_duplicates`, `RecoveryStore`, `RecoverableDownload`, `KeyringStore`, `CredentialEntry`.

- [ ] **Step 1:** Implement `history.rs` (`rusqlite` bundled, WAL mode, `history` table + `idx_history_url`, search/sort/upsert/remove/clear/prune, 256-param batched `get_saved_files`).
- [ ] **Step 2:** Implement `duplicates.rs` matching active URLs, saved history/completed paths existing on disk, and repeated URLs in the same request.
- [ ] **Step 3:** Implement `recovery.rs` (`recovery_queue` SQLite table with transactional batch add/replace/remove/get_all/clear).
- [ ] **Step 4:** Implement `keyring.rs` using Windows DPAPI (`CryptProtectData`/`CryptUnprotectData` with `CRYPTPROTECT_UI_FORBIDDEN`) and URL host/prefix auto-matching.
- [ ] **Step 5:** Add tests (including 300-URL batched SQLite query and DPAPI non-plaintext verification) and run `cargo test -p beardl-core`.

---

### Task 4: Upgraded DownloadManager, Pause/Resume, Prevent Suspend, Thumbnails LRU, Updater & Single-Instance IPC (`beardl-core`)

**Files:**
- Modify: `rust/crates/beardl-core/src/process.rs`
- Modify: `rust/crates/beardl-core/src/queue.rs`
- Modify: `rust/crates/beardl-core/src/models.rs`
- Create: `rust/crates/beardl-core/src/power.rs`
- Create: `rust/crates/beardl-core/src/thumbnails.rs`
- Create: `rust/crates/beardl-core/src/updater.rs`
- Create: `rust/crates/beardl-core/src/ipc.rs`
- Modify: `rust/crates/beardl-core/src/lib.rs`

**Interfaces:**
- Produces: `suspend_process_tree`, `resume_process_tree`, `PreventSuspendGuard`, `ThumbnailCache`, `UpdateInfo`, `check_github_updates`, `SingleInstanceGuard`, and upgraded `DownloadManager` (`pause`, `resume`, `stop_all`, `retry`, `retry_all_failed`, `clear_queued`, `clear_completed`, `recover_all`, `check_duplicates`, `get_log`, `apply_settings`).

- [ ] **Step 1:** Add `suspend_process_tree` and `resume_process_tree` in `process.rs`; ensure `kill_process_tree` cleanly kills paused/suspended trees.
- [ ] **Step 2:** Create `power.rs`, `thumbnails.rs` (96-entry LRU + in-flight deduplication), `updater.rs` (`2-sa/BearDL` GitHub releases), and `ipc.rs` (Windows named mutex + named pipe server/client).
- [ ] **Step 3:** Upgrade `DownloadManager` with `DownloadStatus::Paused`, `DownloadEvent::Removed`/`LogUpdated`, per-download bounded `64 KiB` log buffer, `HistoryStore` & `RecoveryStore` integration, and automatic `PreventSuspendGuard`.
- [ ] **Step 4:** Add unit tests (including cancelling a paused process, LRU eviction at 97 entries, version comparison, named pipe round-trip) and run `cargo test -p beardl-core`.

---

### Task 5: Exact BearDL Theme System, Embedded Logo, Full Arabic/English `i18n` & Reusable Widgets (`beardl-ui`)

**Files:**
- Modify: `rust/crates/beardl-ui/Cargo.toml`
- Modify: `rust/crates/beardl-ui/src/theme.rs`
- Modify: `rust/crates/beardl-ui/src/i18n.rs`
- Modify: `rust/crates/beardl-ui/src/rtl.rs`
- Create: `rust/crates/beardl-ui/src/assets.rs`
- Create: `rust/crates/beardl-ui/src/widgets.rs`

**Interfaces:**
- Produces: Exact Light/Dark/System `ThemePalette` tokens matching `InterfaceStyles.xaml`, `bear_logo_image()`, reusable `widgets` (`toggle_switch` honoring Arabic OFF=right / ON=left, `settings_toggle_row`, `settings_card_row`, `status_pill`, `primary_button`, `action_button`, `icon_button`, `toast_bar`, `modal_backdrop`), and complete bilingual `Strings`.

- [ ] **Step 1:** Update `beardl-ui/Cargo.toml` with `rfd = "0.15"` and `url = "2"`.
- [ ] **Step 2:** Update `theme.rs` with full BearDL Light/Dark/System palette including sidebar, card, elevated, subtle hover, thumbnail bg, accent subtle/border/fg, and semantic running/success/warning/error pill tokens.
- [ ] **Step 3:** Create `assets.rs` embedding `BearDL-Logo.png` via `include_bytes!`, and `widgets.rs` with RTL-verified toggle switch and shared components.
- [ ] **Step 4:** Expand `i18n.rs` with compliant Arabic (`arabic-ui`) and English copy for all pages, modals, and errors (keeping Arabic `translation_credits` empty).
- [ ] **Step 5:** Run `cargo test -p beardl-ui` and verify all theme/widget/i18n tests pass.

---

### Task 6: Full `CoreBridge` + Dual-Layout Main Shell (Modern Sidebar & Classic Menu/Toolbar) + Clipboard Suggestion + Shortcuts (`beardl-ui`)

**Files:**
- Modify: `rust/crates/beardl-ui/src/runtime.rs`
- Modify: `rust/crates/beardl-ui/src/app.rs`
- Create: `rust/crates/beardl-ui/src/views/shell.rs`
- Modify: `rust/crates/beardl-ui/src/views/mod.rs`

**Interfaces:**
- Produces: Expanded `CoreBridge` (wrapping `HistoryStore`, `RecoveryStore`, `KeyringStore`, `ThumbnailCache`, bounded fast-download semaphore of 2, `check_updates`, `rfd` file/folder pickers), `AppPage`, Modern sidebar + `QuickUrlCard` + `ClipboardSuggestion` + `ModernEmptyState`, Classic Menu Bar + Home + Downloads Toolbar, Recovery Banner, Duplicate Confirmation Modal, 5s Toast Bar, and global keyboard shortcuts.

- [ ] **Step 1:** Expand `CoreBridge` in `runtime.rs` to wire all `beardl-core` stores, fast-download pipeline, batch actions, log fetching, thumbnails, updater, and `rfd` pickers.
- [ ] **Step 2:** Implement `views/shell.rs` rendering both `LayoutMode::Modern` (RTL right / LTR left sidebar + QuickUrlCard + ClipboardSuggestion + EmptyState) and `LayoutMode::Classic` (Menu bar + Home view + Classic toolbar), plus Recovery Banner, Duplicate Modal, and Toast Bar.
- [ ] **Step 3:** Wire navigation, clipboard polling/detection on focus, batch actions, and shortcuts (`Ctrl+N`, `Ctrl+V`, `Ctrl+H`, `Ctrl+K`, `Ctrl+I`, `Ctrl+Shift+S`, `Ctrl+Shift+R`, `F1`, `Esc`) in `app.rs`.
- [ ] **Step 4:** Add unit tests and run `cargo test -p beardl-ui`.

---

### Task 7: Complete Add Download Modal — Single, Playlist, Batch File, Subtitles, TimeFrame, Credentials & Advanced (`beardl-ui`)

**Files:**
- Modify: `rust/crates/beardl-ui/src/views/add_download.rs`
- Modify: `rust/crates/beardl-ui/src/app.rs`

**Interfaces:**
- Produces: 4-stage `AddDownloadState` modal (`UrlInput`, `Discovering`, `SingleConfig` [General | Subtitles | Advanced], `PlaylistConfig` [General | Items | Subtitles | Advanced]), batch `.txt` loading, Keyring credential selector + masked password, Fast-Download video/audio quick toggles, timeframe `HH:MM:SS` parser UI, M3U export, and duplicate-aware submission.

- [ ] **Step 1:** Rewrite `add_download.rs` state & view renderer covering URL/Batch/Auth stage, Single tabs (thumbnail, filename+revert, folder+browse, all 13 `MediaFileType`s, video/audio format pickers, searchable subtitle list, advanced options with `export_description` ALWAYS starting `false` and `StartTime`/`EndTime`), and Playlist tabs (suggested resolution/bitrate, Select/Deselect all, reverse order, number titles, per-item filename/revert/timeframe, shared subtitles, M3U export).
- [ ] **Step 2:** Wire Keyring auto-matching, `rfd` batch/folder pickers, duplicate confirmation integration, and M3U file writing in `app.rs`.
- [ ] **Step 3:** Add tests pinning `export_description` reset to `false`, tab transitions, subtitle search, and timeframe validation; run `cargo test -p beardl-ui`.

---

### Task 8: Complete DownloadRow Cards — Thumbnails, Semantic Status Pills, Pause/Resume/Play/Copy/Open/Retry & Log Drawer (`beardl-ui`)

**Files:**
- Modify: `rust/crates/beardl-ui/src/views/queue_list.rs`
- Modify: `rust/crates/beardl-ui/src/app.rs`

**Interfaces:**
- Produces: Complete `UiDownloadItem` (with thumbnail image, status pill styling, RTL progress bar, telemetry LTR chips, Pause/Resume/Stop/Play/Copy/OpenFolder/Retry actions, and expandable LTR scrollable Log Drawer + Copy Log).

- [ ] **Step 1:** Upgrade `queue_list.rs` card layout matching `DownloadRow.xaml`: `96×54` thumbnail, 2-line title, semantic status pill, LTR speed/ETA/% chips, RTL progress fill, state-specific action buttons, and 220px LTR monospace log drawer.
- [ ] **Step 2:** Wire `Pause`, `Resume`, `Stop`, `Retry`, `Play`, `CopyPath`, `OpenFolder`, `ToggleLog`, `CopyLog`, and async thumbnail loading via `CoreBridge` in `app.rs`.
- [ ] **Step 3:** Add UI state tests and run `cargo test -p beardl-ui`.

---

### Task 9: Full 4-Tab Settings View, History View, Keyring View, About/Updates Dialog & Single-Instance `parabolic://` Startup (`beardl-ui`)

**Files:**
- Modify: `rust/crates/beardl-ui/src/views/settings.rs`
- Create: `rust/crates/beardl-ui/src/views/history.rs`
- Create: `rust/crates/beardl-ui/src/views/keyring.rs`
- Create: `rust/crates/beardl-ui/src/views/about.rs`
- Modify: `rust/crates/beardl-ui/src/views/mod.rs`
- Modify: `rust/crates/beardl-ui/src/app.rs`
- Modify: `rust/crates/beardl-ui/src/main.rs`

**Interfaces:**
- Produces: Full 4-tab Settings UI (`UI`, `Downloads`, `Downloader`, `Converter` with PostProcessorArgument CRUD and `rfd` pickers), `history.rs`, `keyring.rs`, `about.rs` (with GitHub release update check), and single-instance mutex + named pipe `parabolic://` forwarding in `main.rs`.

- [ ] **Step 1:** Expand `settings.rs` into the full 4-tab Settings view matching `SettingsPage.xaml` (all ~40 settings, dependent toggle enablement, `rfd` folder/cookies/tool pickers, PostProcessorArgument add/edit/delete).
- [ ] **Step 2:** Create `history.rs`, `keyring.rs`, and `about.rs` and wire them in `views/mod.rs` and `app.rs`.
- [ ] **Step 3:** Wire Windows single-instance `SingleInstanceGuard` + incoming `LaunchTarget` channel in `main.rs` and `app.rs` so launching secondary instances forwards URLs/batch files and activates the existing window.
- [ ] **Step 4:** Add unit tests across Settings tabs, History search/sort, Keyring CRUD, and About credits; run `cargo test -p beardl-ui`.

---

### Task 10: Full Verification, Live E2E, Release Build, Visual Verification Across Themes/Layouts & Final Whole-Branch Review (`pro`)

**Steps:**
- [ ] **Step 1:** Run `cargo test --workspace` and verify 100% pass, 0 failures.
- [ ] **Step 2:** Run `cargo test -p beardl-core --test live_e2e -- --ignored` and verify live YouTube download with `yt-dlp` + `ffmpeg` and zero `.description` files.
- [ ] **Step 3:** Stop any running `beardl-ui`, run `cargo build --release -p beardl-ui`, and measure release EXE size, startup time to window, and idle RAM.
- [ ] **Step 4:** Launch `beardl-ui.exe`, capture and inspect via `read_file` screenshots proving Arabic RTL Modern Dark, Arabic RTL Modern Light / Settings / History / Keyring / About, Arabic RTL Classic Layout, and English LTR Modern Layout.
- [ ] **Step 5:** Dispatch a Final Whole-Branch Reviewer (`Model: "pro"`) to audit all changes across `beardl-core` and `beardl-ui`, fix any Critical/Important findings, and re-run workspace tests + release build + visual check.
- [ ] **Step 6:** Run `git diff --check` in `C:\Users\PC\Documents\Projects\BearDL-rust-gpui` and verify `C:\Users\PC\Documents\Projects\BearDL` (`main`) remains untouched with only its 5 original doc edits.
- [ ] **Step 7:** Present the final verified Arabic report to the user without committing or pushing.
