# WinUI 3 TitleBar & MenuBar Parity Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Match the original WinUI 3 BearDL `MainWindow.xaml` / `MainWindow.xaml.cs` top bar: integrated transparent Windows 11 custom TitleBar (`ExtendsContentIntoTitleBar = true`, draggable empty space, physical-left RTL / physical-right LTR caption buttons) and `<MenuBar>` flyouts anchored directly beneath each menu item with instant hover-switching while any menu is open.

**Architecture:** Enable `TitlebarOptions { appears_transparent: true, .. }` in `main.rs`, render a shared `render_custom_titlebar` strip using GPUI's native `WindowControlArea::{Drag, Min, Max, Close}` hit-testing, and render each Classic `MenuBar` dropdown via `gpui::deferred(gpui::anchored())` anchored to its own `menu_trigger` while placing the light-dismiss layer below the titlebar (`top(px(40.))`) so `on_hover` smoothly switches between `ملف`, `تحرير`, `عرض`, `التنزيلات`, and `مساعدة` exactly like WinUI 3 `<MenuBar>`.

**Tech Stack:** Rust, GPUI `0.2.2` (`TitlebarOptions`, `WindowControlArea`, `deferred`, `anchored`, `on_hover`), `Segoe Fluent Icons`.

**Spec:** Original reference `C:\Users\PC\Documents\Projects\BearDL\Nickvision.Parabolic.WinUI\Views\MainWindow.xaml` (lines 37–250) and `MainWindow.xaml.cs` (lines 109–119, 461–527).

## Global Constraints
- Work ONLY inside `C:\Users\PC\Documents\Projects\BearDL-rust-gpui` (`rust-gpui` branch); NEVER modify `C:\Users\PC\Documents\Projects\BearDL`.
- Do NOT commit or push anything to GitHub (user explicitly requested local-only changes).
- Preserve `#![windows_subsystem = "windows"]` in `main.rs`.
- Keep RTL Arabic caption buttons on the physical left (`×`, `□`, `—`) and LTR English caption buttons on the physical right (`—`, `□`, `×`), matching `MainWindow.xaml:229-247`.
- Keep empty titlebar space draggable via `WindowControlArea::Drag`, and never block caption buttons or menu triggers.
- Zero compiler warnings in `beardl-core` and `beardl-ui`; all unit tests passing.

## Review Focus
1. Hovering across `ملف` → `تحرير` → `عرض` → `التنزيلات` → `مساعدة` while any menu is open immediately switches the anchored flyout without needing a second click.
2. Hovering over a menu item when NO menu is open highlights it cleanly without unexpectedly popping menus open (exact WinUI 3 `<MenuBar>` behavior).
3. Clicking anywhere below the titlebar or pressing `Escape` dismisses the open menu cleanly without swallowing clicks on the MenuBar itself.
4. Dragging empty titlebar space moves the window; double-clicking maximizes/restores; clicking `—`, `□`, `×` minimizes, toggles maximize, and cleanly shuts down & quits.
5. Both `Classic` and `Modern` layouts show the integrated dark/light Windows 11 titlebar with no double blue OS titlebar above it.

---

### Task 1: Enable Transparent Native Titlebar & Custom WinUI Caption Bar

**Files:**
- Modify: `rust/crates/beardl-ui/src/main.rs:41-50`
- Modify: `rust/crates/beardl-ui/src/widgets.rs` (add `CHROME_MINIMIZE`, `CHROME_MAXIMIZE`, `CHROME_RESTORE`, `CHROME_CLOSE`, `BUG`, `CHAT`, `UPDATE` glyphs if needed)
- Modify: `rust/crates/beardl-ui/src/views/shell.rs` (add `render_titlebar_caption_buttons` and `render_integrated_titlebar` used by both Classic and Modern shells)

**Interfaces:**
- Consumes: `gpui::{TitlebarOptions, WindowControlArea}`
- Produces: `render_integrated_titlebar(app, is_rtl, palette, strings, window, cx) -> Div`

- [ ] **Step 1: Add pure helper & unit test for caption button order (RTL physical-left vs LTR physical-right)**

Add `caption_buttons_on_left(is_rtl: bool) -> bool` and unit test in `shell.rs::tests` asserting `caption_buttons_on_left(true) == true` and `caption_buttons_on_left(false) == false`.

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p beardl-ui caption_buttons_on_left`
Expected: FAIL (function not defined yet).

- [ ] **Step 3: Implement transparent titlebar in `main.rs` and integrated WinUI TitleBar in `shell.rs`**

In `main.rs`, set `TitlebarOptions { title: Some("BearDL".into()), appears_transparent: true, ..Default::default() }`.
In `widgets.rs`, add Windows 11 Fluent caption & menu glyphs (`CHROME_MINIMIZE` `\u{E921}`, `CHROME_MAXIMIZE` `\u{E922}`, `CHROME_RESTORE` `\u{E923}`, `CHROME_CLOSE` `\u{E8BB}`).
In `shell.rs`, render a single `40px` tall integrated TitleBar (`FlowDirection` LTR root for physical caption placement):
- RTL (`is_rtl == true`): physical left has `[× Close (#C42B1C hover), □ Max/Restore, — Min]`, middle is `flex_1().window_control_area(WindowControlArea::Drag)`, physical right has `BearDL` logo + title + (in Classic mode) `TopMenuBar`.
- LTR (`is_rtl == false`): physical left has `BearDL` logo + title + (in Classic mode) `TopMenuBar`, middle is `flex_1().window_control_area(WindowControlArea::Drag)`, physical right has `[— Min, □ Max/Restore, × Close (#C42B1C hover)]`.
Each caption button sets its matching `WindowControlArea::{Min, Max, Close}` AND wires click fallback (`window.minimize_window()`, `window.zoom_window()`, `this.bridge.shutdown(); cx.quit()`).

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test -p beardl-ui caption_buttons_on_left`
Expected: PASS.

---

### Task 2: Anchor WinUI `<MenuBar>` Flyouts per Item with Instant Hover-Switching & Icons

**Files:**
- Modify: `rust/crates/beardl-ui/src/views/shell.rs` (`menu_trigger`, `menu_dropdown_item`, `render_classic_menu_panel`, remove old full-screen `render_classic_menu_overlay`)

**Interfaces:**
- Consumes: `BearDlApp::classic_menu`, `BearDlApp::set_classic_menu`, `gpui::{deferred, anchored, Corner, point}`
- Produces: `next_menu_on_hover(current: ClassicMenuOpen, hovered: ClassicMenuOpen, is_hovered: bool) -> Option<ClassicMenuOpen>`

- [ ] **Step 1: Write failing unit test for WinUI MenuBar hover-switching state transition**

Add `menu_bar_hover_switches_only_when_a_menu_is_already_open` test in `shell.rs::tests`:
- When `current == ClassicMenuOpen::None` and hovering `File` (`is_hovered = true`) → `None` (no change).
- When `current == ClassicMenuOpen::File` and hovering `Edit` (`is_hovered = true`) → `Some(ClassicMenuOpen::Edit)`.
- When `current == ClassicMenuOpen::File` and hovering `File` (`is_hovered = true`) → `None` (already open).
- When `is_hovered == false` → `None`.

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p beardl-ui menu_bar_hover_switches_only_when_a_menu_is_already_open`
Expected: FAIL (function not defined yet).

- [ ] **Step 3: Implement anchored per-item `<MenuBar>` flyouts + hover-switching + Fluent menu icons**

1. Implement `next_menu_on_hover` in `shell.rs`.
2. In `menu_trigger`:
   - Attach `.on_hover(cx.listener(move |this, is_hovered: &bool, _, cx| { if let Some(next) = next_menu_on_hover(this.classic_menu, menu, *is_hovered) { this.set_classic_menu(next, cx); } }))`.
   - When `active == menu`, attach `deferred(anchored().anchor(if is_rtl { Corner::TopRight } else { Corner::TopLeft }).snap_to_window_with_margin(px(8.)).child(render_classic_menu_panel(...))).with_priority(25)` directly inside the `menu_trigger`'s bottom anchor!
3. Replace full-screen `inset_0()` backdrop in `render_shell` with a light-dismiss layer starting BELOW the titlebar (`top(px(40.))` down to bottom, `left_0().right_0().bottom_0()`) so hovering over `ملف / تحرير / عرض / التنزيلات / مساعدة` is NEVER blocked while clicking anywhere in the window body dismisses the menu cleanly!
4. Add crisp `Segoe Fluent Icons` to every `menu_dropdown_item` matching `MainWindow.xaml` lines 63–192 (`ADD`, `DISMISS`, `KEY`, `SETTINGS`, `HISTORY`, `STOP`, `REFRESH`, `DELETE`, `OPEN_EXTERNAL`, `INFO`).

- [ ] **Step 4: Run workspace tests & verify zero warnings**

Run: `cargo test --workspace`
Expected: All tests PASS with 0 compiler warnings in `beardl-core` and `beardl-ui`.

---

### Task 3: Release Build & Visual Verification (Local Only — No GitHub Push)

**Files:**
- Verify: `rust/target/release/beardl-ui.exe`
- Capture: `scratch/verify_full/titlebar_01_classic.png`, `titlebar_02_classic_menu_edit.png`, `titlebar_03_modern.png`

- [ ] **Step 1: Build release binary**

Run: `cargo build --release -p beardl-ui`
Expected: `Finished release profile` with 0 errors.

- [ ] **Step 2: Launch locally and capture screenshots via `PrintWindow`**

Verify in `read_file`:
1. Single integrated dark Windows 11 TitleBar (NO blue Windows bar above it), with `×`, `□`, `—` on the physical left in Arabic RTL and `BearDL | ملف | تحرير | عرض | التنزيلات | مساعدة` on the physical right.
2. Clicking `ملف` opens `ملف` directly below `ملف`, and hovering onto `تحرير` switches the open menu directly below `تحرير` with Fluent icons!
3. Modern layout also displays the clean integrated dark TitleBar.

- [ ] **Step 3: Verify `git diff --check` locally and confirm NO commit/push was made**

Run: `git status --short; git diff --check`
Expected: Only expected local edits in `BearDL-rust-gpui`, exit code 0, zero GitHub push.
