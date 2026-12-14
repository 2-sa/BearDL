# Auto-Use Keyring Credentials by URL — Design

## Intent & Why
Users who save site accounts in BearDL's Keyring currently have to open **Add Download**, manually toggle **Use Authentication**, and select their credential every time — and **Quick URL / Fast Download** cannot use saved Keyring credentials at all. Automatically matching and applying saved Keyring credentials by URL removes this friction across both the original C# app (`BearDL`) and the Rust + GPUI port (`BearDL-rust-gpui`), while giving users an explicit Settings toggle to disable it if desired.

## Goals, Non-Goals & Anti-Goals
- **Goals:**
  - Automatically match a download URL to the best saved Keyring credential (exact URL > longest path prefix > exact host / subdomain match, ignoring `www.`).
  - Automatically apply the matched credential in **Quick URL / Fast Download**, **Add Download** (pre-enabling authentication and selecting the matched credential), and **Batch files** (per-URL matching when no explicit credential was selected).
  - Add a Settings toggle (`Auto-use keyring credentials` / `استخدام حسابات سلسلة المفاتيح تلقائيًا`, default `ON`) in WinUI, GTK, and Rust GPUI.
- **Non-Goals:**
  - Changing how `yt-dlp` cookies (`--cookies` / `--cookies-from-browser`) work.
  - Storing cookies inside Keyring.
- **Anti-Goals (Failure Modes to Prevent):**
  - Never auto-match credentials whose stored `URL` is empty or invalid (prevents leaking credentials to unrelated sites).
  - Never overwrite a user's manual authentication choice in the Add Download dialog (e.g., if the user explicitly turns auth off or picks another credential for the current URL).
  - Never persist credentials into the crash recovery database.

## Approaches Considered
1. **Approach A (Automatic everywhere, no setting):** Cleanest UI, but gives no way to turn off automatic credential sending.
2. **Approach B (Selected — Automatic everywhere + Settings toggle, default ON):** Full zero-friction experience across Quick URL, Fast Download, Batch, and Add Download, with an explicit opt-out toggle in Settings (Downloads tab) across WinUI, GTK, and Rust GPUI.
3. **Approach C (Add Download pre-select only):** Fails the goal for Quick URL / Fast Download.

## Design Summary

### 1. URL Matching Rule (Identical in C# and Rust)
- Only entries with a non-empty, valid HTTP/HTTPS URL participate.
- Normalize hosts to lowercase and strip a leading `www.`.
- Match priority (highest wins):
  1. Exact normalized URL match (`scheme` + `host` + `path` + `query`).
  2. Longest normalized path prefix on the same normalized host.
  3. Exact normalized host match (e.g., `vimeo.com` matches `www.vimeo.com/123`).
  4. Subdomain match (e.g., credential URL `example.com` matches `video.example.com/watch`, never `notexample.com`).
- Ties keep the first matching saved entry.

### 2. Settings Toggle
- **C# (`BearDL`):**
  - `IConfigurationServiceExtensions.AutoUseKeyringCredentials` (`bool`, default `true`) + `PreferencesViewController.AutoUseKeyringCredentials`.
  - WinUI: `SettingsCard` + `ToggleSwitch` (with `ToggleSwitchHelper.Apply`) in `SettingsPage.xaml` / `SettingsPage.xaml.cs` (Downloads tab).
  - GTK: `Adw.SwitchRow` in `Blueprints/settings_dialog.blp` / `Views/SettingsDialog.cs`.
  - Localization: Arabic (`استخدام حسابات سلسلة المفاتيح تلقائيًا` + concise native description) in `resources/po/ar.po`, keeping `translation-credits` empty.
- **Rust (`BearDL-rust-gpui`):**
  - `AppSettings.auto_use_keyring_credentials: bool` (`#[serde(default = "default_true")]`) in `beardl-core/src/models.rs`.
  - Settings toggle card in `beardl-ui/src/views/settings.rs` (Downloads tab) + `i18n.rs` (Arabic & English).

### 3. Auto-Apply & Override Behavior
- **Quick URL / Fast Download:** When `AutoUseKeyringCredentials` is enabled and no explicit credential was provided, resolve via URL matcher and pass the credential to discovery and download.
- **Batch Files:** When `AutoUseKeyringCredentials` is enabled and no explicit credential was provided, resolve per-entry URL so mixed-site batch files each get their own matching credential.
- **Add Download Dialog:** When `AutoUseKeyringCredentials` is enabled and the URL changes (typing, pasting, or opening with a prefilled URL), if the user has not manually overridden auth for this URL, auto-enable `Use Authentication` and select the matched credential (or auto-clear an earlier auto-selection if the URL changes to a non-matching site). If the user manually toggles auth off or selects another credential, preserve their choice for that URL.

## Constraints
- All changes remain **local only** in `C:\Users\PC\Documents\Projects\BearDL` (`main`) and `C:\Users\PC\Documents\Projects\BearDL-rust-gpui` (`rust-gpui`) until explicit commit/push authorization.
- Preserve pre-existing local edits in both repositories.
- No SDK/tool downloads or installations.
