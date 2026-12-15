# Desktop App Performance, Memory & Code Slimming Implementation Plan

**Goal:** Make both `BearDL-rust-gpui` and `BearDL` (C#) significantly lighter on RAM/GPU/CPU, faster to launch, and leaner in code size without removing or breaking any feature.

**Spec:** [2026-12-15-performance-and-code-slimming-design.md](../specs/2026-12-15-performance-and-code-slimming-design.md)

## Tasks
- [ ] **Task 1 (Rust Core & Runtime Performance):**
  - `rust/Cargo.toml`: add `[profile.release]` (`opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`).
  - `rust/crates/beardl-ui/src/runtime.rs`: bound Tokio runtime to `.worker_threads(2).max_blocking_threads(4)` and downscale decoded thumbnail images to max `192×108` before storing in `Arc<gpui::Image>`.
  - `rust/crates/beardl-core/src/thumbnails.rs`: lower `MAX_THUMBNAIL_BYTES` to `2 * 1024 * 1024` (2 MiB) and `MAX_CACHE_ENTRIES` to `48` (keeping LRU eviction test updated).
  - `rust/crates/beardl-core/src/queue.rs`: raise `PROGRESS_THROTTLE` / `LOG_EVENT_THROTTLE` to `200ms`.
  - `rust/crates/beardl-ui/src/app.rs`: deduplicate unchanged progress updates before `cx.notify()`, cap `thumbnail_cache_ui` at `48` entries, and defer non-critical initial history query & tool availability probe off the first frame onto background tasks.
- [ ] **Task 2 (Rust UI Code Slimming):**
  - Consolidate repeated ComboBox / SettingsCard / ToggleCard / SectionHeader boilerplate in `views/settings.rs` and `views/add_download.rs` into concise local helpers without changing any UI behavior, IDs, or tests.
- [ ] **Task 3 (C# Shared & WinUI Performance):**
  - `Nickvision.Parabolic.Shared/Services/ThumbnailService.cs`: replace unbounded cache dictionaries with bounded LRU (`MaxEntries = 64`, `MaxBytes = 2 MiB`).
  - `Nickvision.Parabolic.WinUI/Controls/DownloadRow.xaml.cs`: coalesce `TriggerProgressState` updates (`150ms`) and skip redundant `VisualState`/`Glyph`/`Text` assignments when unchanged.
- [ ] **Task 4 (C# WinUI AOT/GC Tuning):**
  - `Nickvision.Parabolic.WinUI/Nickvision.Parabolic.WinUI.csproj`: add `<ServerGarbageCollection>false</ServerGarbageCollection>`, `<OptimizationPreference>Speed</OptimizationPreference>`, `<EventSourceSupport>false</EventSourceSupport>`, `<UseSystemResourceKeys>true</UseSystemResourceKeys>`.
- [ ] **Task 5 (Verification):**
  - Run `git diff --check` in both repos, `rustfmt --edition 2024` syntax parse on all modified Rust files, XML validation on modified `.csproj`/XAML, and verify zero commits/pushes.
