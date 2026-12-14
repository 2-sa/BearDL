# Full 1:1 WinUI 3 Parity Port Implementation Plan (BearDL Rust + GPUI)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Port the exact visual design, theme tokens, layout hierarchy, dialogs, and user interactions of the original WinUI 3 BearDL (`Nickvision.Parabolic.WinUI`) 1:1 into Rust + GPUI (`beardl-ui`) without inventing custom UI deviations.

**Architecture:** Align `theme.rs` and `widgets.rs` directly with `Styles/InterfaceStyles.xaml` (exact brushes, `12px` card radii, `8px` control radii, `32×32` `IconActionStyle`), unify `shell.rs` around one transparent custom Windows 11 `TitleBar` (`ExtendsContentIntoTitleBar = true`) + single `176px` `NavigationView` (shared by Classic and Modern modes exactly like `MainWindow.xaml`), and convert `History`, `Keyring`, and `About` from full-screen pages into `498px` `ContentDialog` modals matching `HistoryDialog.xaml`, `KeyringDialog.xaml`, and `AboutDialog.xaml`.

**Tech Stack:** Rust, GPUI `0.2.2` (`TitlebarOptions`, `WindowControlArea`, `deferred`, `anchored`, `on_hover`), `Segoe Fluent Icons`.

**Spec:** Original WinUI 3 source in `C:\Users\PC\Documents\Projects\BearDL\Nickvision.Parabolic.WinUI\`:
- `Styles/InterfaceStyles.xaml`
- `Views/MainWindow.xaml` & `Views/MainWindow.xaml.cs`
- `Controls/DownloadRow.xaml`
- `Views/SettingsPage.xaml`
- `Views/AddDownloadDialog.xaml`
- `Views/HistoryDialog.xaml`
- `Views/KeyringDialog.xaml`
- `Controls/AboutDialog.xaml`

## Global Constraints
- Work ONLY inside `C:\Users\PC\Documents\Projects\BearDL-rust-gpui` (`rust-gpui` branch). NEVER modify `C:\Users\PC\Documents\Projects\BearDL`.
- Keep all changes **local only** — do NOT commit or push anything to GitHub unless explicitly requested later.
- Keep `#![windows_subsystem = "windows"]` in `main.rs` and `CREATE_NO_WINDOW` on all spawned child processes.
- Strict Arabic RTL & English LTR parity: caption buttons physical-left (`× □ —`) in RTL and physical-right (`— □ ×`) in LTR; Arabic toggles OFF=right / ON=left; URLs/paths/versions/shortcuts isolated LTR.
- All workspace tests (`cargo test --workspace`) passing with 0 compiler warnings in `beardl-core` and `beardl-ui`.

## Review Focus
1. Hovering across Classic `<MenuBar>` items (`ملف → تحرير → عرض → التنزيلات → مساعدة`) while any menu is open switches the anchored flyout immediately without blocking mouse events.
2. TitleBar empty space drags the window (`WindowControlArea::Drag`), caption buttons (`—`, `□`, `×`) work in both RTL and LTR, and TitleBar Back button returns from `SettingsPage` to `Downloads`.
3. `History`, `Keyring`, and `About` open as `498px` modal `ContentDialog`s over the active downloads view (preserving scroll & filter state underneath) and close on `Escape`, `×`, or backdrop click.
4. Modern layout uses the exact `MainWindow.xaml` `176px` `NavigationView` with `FooterMenuItems` (`Save Folder`, `History`, `Keyring`, `Settings`, `Help` flyout) — no invented `210px` sidebar or bottom theme/lang chips.
5. Every card, button, input, and `ComboBox` matches `InterfaceStyles.xaml` dimensions (`12px` card radius, `8px` control radius, `36px` min control height, `32×32` `IconActionStyle`).

---

### Task 1: Exact `InterfaceStyles.xaml` Theme Tokens & Widget Geometry

**Files:**
- Modify: `rust/crates/beardl-ui/src/theme.rs`
- Modify: `rust/crates/beardl-ui/src/widgets.rs`

**Interfaces:**
- Produces: Exact `ThemePalette` values matching `InterfaceStyles.xaml:6-88` (`bg` `#202020` dark / `#F3F3F3` light, `BearCardBrush` `#B3242429` / `#CCFFFFFF`, `BearElevatedSurfaceBrush` `#D92B2B32` / `#EBFFFFFF`, `BearAccentBrush` `#E04F44` / `#C93B31`, status brushes, `12px` card radius, `8px` control radius, `32×32` `IconActionStyle`, `36px` `ComboBox` min height).

- [ ] **Step 1:** Update `theme.rs` unit tests to assert exact `InterfaceStyles.xaml` colors.
- [ ] **Step 2:** Run `cargo test -p beardl-ui theme::tests` to confirm updated expectations fail before edit.
- [ ] **Step 3:** Update `ThemePalette::dark()` / `ThemePalette::light()` and `widgets.rs` (`settings_card_with_icon`, `settings_expander_card`, `combo_box` `min_h(36.)` `rounded(8.)`, `icon_button_glyph` `32×32` `rounded(8.)`, `CHROME_*` icons).
- [ ] **Step 4:** Run `cargo test -p beardl-ui` and confirm PASS.

---

### Task 2: Integrated Windows 11 Custom `TitleBar` + Native `<MenuBar>` Hover-Switching

**Files:**
- Modify: `rust/crates/beardl-ui/src/main.rs:41-50` (`appears_transparent: true`)
- Modify: `rust/crates/beardl-ui/src/views/shell.rs`

**Interfaces:**
- Produces: `caption_buttons_on_left(is_rtl)`, `next_menu_on_hover(current, hovered, is_hovered)`, `render_integrated_titlebar(app, is_rtl, palette, strings, window, cx)`.

- [ ] **Step 1:** Keep TDD tests `caption_buttons_on_left_matches_rtl_and_ltr` and `menu_bar_hover_switches_only_when_a_menu_is_already_open` in `shell.rs::tests`.
- [ ] **Step 2:** Implement `render_integrated_titlebar` (`44px` tall, `WindowControlArea::{Drag, Min, Max, Close}`, Back button when on `AppPage::Settings`, `BearDL` logo + title + Classic `<MenuBar>` with anchored per-item `deferred(anchored())` flyouts, `on_hover` switching, Fluent menu icons, and below-titlebar light-dismiss backdrop starting at `top(px(44.))`).
- [ ] **Step 3:** Run `cargo test -p beardl-ui` and confirm PASS.

---

### Task 3: Exact `MainWindow.xaml` Parity for Classic Home & Modern Layout

**Files:**
- Modify: `rust/crates/beardl-ui/src/views/shell.rs`

**Interfaces:**
- Consumes: `render_integrated_titlebar`, `sidebar_filter_row`, `sidebar_nav_row`
- Produces: Exact `MainWindow.xaml` Classic & Modern views:
  - **Classic Home (`MainWindow.xaml:256-292`)**: Unboxed `p(px(48.))` vertical stack with `64×64` logo, `24px` title, supporting text, and 3 borderless Fluent-icon `HyperlinkButton` links (`+ إضافة تنزيل`, `🔐 سلسلة المفاتيح`, `⚙ الإعدادات`).
  - **Modern Layout (`MainWindow.xaml:354-712`)**: Single `176px` `NavigationView` (unified `palette.bg`, NO `210px` separate panel, NO top `+ Add Download` button, NO bottom `داكن / العربية / تقليدي` chips!) with 5 top filter items + `FooterMenuItems` (`Save Folder`, divider, `History`, `Keyring`, `Settings`, `Help` flyout with Check Updates / GitHub / Report Bug / Discussions / About).
  - **Modern Workspace**: Exact `QuickUrlCard` (`🔗` icon + borderless input + Clear `×` + Paste + `Customize` with `\u{E9E9}` icon + `Download` accent button with `\u{E896}` icon), `ClipboardSuggestion` bar with `📋` icon, `ModernDownloadsToolbar` (section title + count + conditional CommandBar actions), and `ModernEmptyState` (`540px` `16px`-radius card with `Ctrl+V` / Drag `\u{E7C9}` / `Enter` red-pill hint tiles).

- [ ] **Step 1:** Update `render_classic_home_card` and `render_modern_shell` in `shell.rs` to match `MainWindow.xaml` 1:1.
- [ ] **Step 2:** Wire `Help` footer item in Modern sidebar to open an anchored `MenuFlyout` (Check for Updates, GitHub, Report a Bug, Discussions, About) matching `MainWindow.xaml:456-498`.
- [ ] **Step 3:** Run `cargo test -p beardl-ui` and confirm PASS.

---

### Task 4: Exact `DownloadRow.xaml` & `SettingsPage.xaml` Polish

**Files:**
- Modify: `rust/crates/beardl-ui/src/views/queue_list.rs`
- Modify: `rust/crates/beardl-ui/src/views/settings.rs`

**Interfaces:**
- Aligns `DownloadRow` action buttons to exact `32×32` `rounded(px(8.))` `IconActionStyle` with `16px` Fluent glyphs (`\u{E769}`, `\u{E71A}`, `\u{E768}`, `\u{E8C8}`, `\u{E838}`, `\u{E72C}`, `\u{E712}`), `12px` card radius, and `ActionsFlyout` (`Show Log` toggle) on `BtnMore` (`⋯`).
- Aligns `SettingsPage` cards & expanders to exact `PreferenceCardStyle` / `PreferenceExpanderStyle` (`rounded(px(12.))`, `px(16.).py(px(12.))`) and removes redundant `Save Settings` footer bloat where settings auto-apply cleanly (while preserving Save for text-path fields).

- [ ] **Step 1:** Update `queue_list.rs` button dimensions (`32×32`, `rounded(8.)`), `16px` glyphs, and `Show Log` flyout/drawer parity.
- [ ] **Step 2:** Update `settings.rs` card/expander radii (`12px`) and padding (`16, 12`) to match `SettingsPage.xaml`.
- [ ] **Step 3:** Run `cargo test -p beardl-ui` and confirm PASS.

---

### Task 5: Convert `History`, `Keyring`, and `About` into `498px` `ContentDialog` Modals

**Files:**
- Modify: `rust/crates/beardl-ui/src/app.rs` (modal flags `history_open`, `keyring_open`, `about_open` + `Escape` dismissal)
- Modify: `rust/crates/beardl-ui/src/views/history.rs` (match `HistoryDialog.xaml`: `498px` modal, SearchBox + Sort flyout + Clear All, 3 `32×32` icon actions `DownloadAgain`, `Play`, `Remove`)
- Modify: `rust/crates/beardl-ui/src/views/keyring.rs` (match `KeyringDialog.xaml`: `498px` modal, SearchBox + `+ Add`, 2 `32×32` icon actions `Edit` `\u{E70F}`, `Remove` `\u{E74D}`)
- Modify: `rust/crates/beardl-ui/src/views/about.rs` (match `AboutDialog.xaml`: `498px` modal with 4-tab `SelectorBar`: `General`, `Changelog`, `Debugging` with Copy button, `Credits`)
- Modify: `rust/crates/beardl-ui/src/views/shell.rs` (render `History`, `Keyring`, `About` as `modal_backdrop` + `winui_dialog_shell(498.0, ...)` overlays instead of replacing the main downloads view)

- [ ] **Step 1:** Write unit tests in `app.rs` / `about.rs` for modal open/close & `AboutTab` switching (`General`, `Changelog`, `Debugging`, `Credits`).
- [ ] **Step 2:** Implement `HistoryDialog`, `KeyringDialog`, and `AboutDialog` modal overlays matching their exact `.xaml` files.
- [ ] **Step 3:** Run `cargo test --workspace` and verify 0 failures and 0 compiler warnings.

---

### Task 6: Release Build & Side-by-Side Local Visual Verification (No GitHub Push)

**Files:**
- Verify: `rust/target/release/beardl-ui.exe`
- Capture: Classic Main + Hover-Switched Menu, Modern Main, Settings Page, History Modal, Keyring Modal, About Modal, Add Download Modal.

- [ ] **Step 1:** Run `cargo test --workspace` and `cargo build --release -p beardl-ui`.
- [ ] **Step 2:** Capture and inspect every screen via `read_file` against the original WinUI 3 app screenshots & XAML.
- [ ] **Step 3:** Run `git diff --check` locally; confirm zero commits and zero pushes to GitHub.
