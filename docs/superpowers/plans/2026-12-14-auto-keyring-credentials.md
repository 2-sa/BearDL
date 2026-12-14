# Auto-Use Keyring Credentials by URL Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans (or swarm workers) to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Automatically match and apply saved Keyring credentials by URL across Quick URL / Fast Download, Add Download dialog, and Batch files in both `BearDL-rust-gpui` (Rust + GPUI) and `BearDL` (C# Shared + WinUI + GTK), controlled by an `Auto-use keyring credentials` Settings toggle (default `true`).

**Architecture:** Both repositories implement the identical URL matching rule (exact normalized URL > longest path prefix > normalized host ignoring `www.` > subdomain, rejecting empty/non-HTTP credential URLs). The setting defaults to `true` for backward-compatible config deserialization, auto-applies in Fast/Quick/Batch flows when no explicit credential is supplied, and auto-preselects in the Add Download dialog while respecting manual user overrides.

**Tech Stack:** Rust (`beardl-core`, `beardl-ui` / GPUI 0.2.2) and C# .NET 10 (`Nickvision.Parabolic.Shared`, `Nickvision.Parabolic.WinUI`, `Nickvision.Parabolic.GNOME`, gettext `resources/po/ar.po`).

**Spec:** [2026-12-14-auto-keyring-credentials-design.md](../specs/2026-12-14-auto-keyring-credentials-design.md)

## Global Constraints
- **LOCAL ONLY:** Never run `git commit`, `git push`, or start a release build in either repo.
- **No installations:** Never download or install SDKs, Build Tools, or runtimes.
- **Preserve pre-existing edits:** Keep all existing local modifications in both `C:\Users\PC\Documents\Projects\BearDL-rust-gpui` (`rust-gpui`) and `C:\Users\PC\Documents\Projects\BearDL` (`main`).
- **Arabic & RTL rules:** Native Arabic copy (`استخدام حسابات سلسلة المفاتيح تلقائيًا`), empty Arabic `translation-credits`, `ToggleSwitchHelper.Apply` on new WinUI toggles, and RTL knob direction preserved in Rust GPUI.

## Review Focus
1. **Empty/blank credential URL:** A Keyring entry with `url = ""` must NEVER match any download URL.
2. **Subdomain boundary:** Credential for `example.com` matches `sub.example.com/v` and `www.example.com/v`, but MUST NOT match `notexample.com/v`.
3. **Manual user override in Add Download:** If user turns `Use Authentication` OFF or picks a different credential for a URL, editing/discovering that same URL must NOT overwrite their manual choice.
4. **Switching URL in Add Download:** If URL changes from a matching site to a non-matching site while auth was auto-enabled (not manually overridden), auto-clear the auto-selected credential and turn auth back OFF.
5. **Batch file with mixed URLs:** When no explicit credential is provided for a batch file, each entry resolves its own matching Keyring credential independently.

---

### Task 1: Rust Core Setting & URL Matcher Parity (`beardl-core`)

**Files:**
- Modify: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-core\src\models.rs`
- Modify: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-core\src\keyring.rs`

**Interfaces:**
- Produces:
  - `AppSettings.auto_use_keyring_credentials: bool` (`#[serde(default = "default_true")]`, default `true`)
  - `pub fn find_matching_credential<'a>(entries: &'a [CredentialEntry], raw_url: &str) -> Option<&'a CredentialEntry>` in `beardl_core::keyring` (shared by `KeyringStore::find_for_url` and UI tests)

- [ ] **Step 1:** Add `pub auto_use_keyring_credentials: bool` with `#[serde(default = "default_true")]` to `AppSettings` and `Default` (`true`) in `beardl-core/src/models.rs`.
- [ ] **Step 2:** Extract/expose `pub fn find_matching_credential<'a>(entries: &'a [CredentialEntry], raw_url: &str) -> Option<&'a CredentialEntry>` in `beardl-core/src/keyring.rs` (used by `KeyringStore::find_for_url`). Verify `match_score` rejects empty/non-HTTP(S) credential URLs, strips leading `www.`, ranks exact URL > longest path prefix > exact host > subdomain (checking `.{host}` boundary so `notexample.com` never matches `example.com`), and keeps first entry on ties.
- [ ] **Step 3:** Add unit tests in `keyring.rs` and `config.rs` covering empty URL rejection, `www.` + subdomain boundary (`sub.example.com` vs `notexample.com`), and `AppSettings` JSON backward-compatibility defaulting `auto_use_keyring_credentials` to `true`.

---

### Task 2: Rust UI Auto-Apply, Override Tracking & Settings Toggle (`beardl-ui`)

**Files:**
- Modify: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\i18n.rs`
- Modify: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\views\settings.rs`
- Modify: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\views\add_download.rs`
- Modify: `C:\Users\PC\Documents\Projects\BearDL-rust-gpui\rust\crates\beardl-ui\src\app.rs`

**Interfaces:**
- Consumes: `AppSettings.auto_use_keyring_credentials`, `beardl_core::keyring::find_matching_credential`, `CoreBridge::keyring_find_for_url` (or `keyring_list`)
- Produces:
  - `Strings.auto_use_keyring_label` / `Strings.auto_use_keyring_desc`
  - `AddDownloadState.auth_user_override: bool`, `AddDownloadState::sync_auto_credential(&mut self, auto_use: bool)`

- [ ] **Step 1:** Add `auto_use_keyring_label` (`"استخدام حسابات سلسلة المفاتيح تلقائيًا"` / `"Auto-use keyring credentials"`) and `auto_use_keyring_desc` (`"مطابقة رابط التنزيل بحساب محفوظ في سلسلة المفاتيح تلقائيًا"` / `"Automatically match download URLs with saved keyring credentials"`) to `Strings` in `i18n.rs` (and include them in `all_values()`).
- [ ] **Step 2:** Add a WinUI toggle card in the **Downloads** tab of `views/settings.rs` bound to `draft.auto_use_keyring_credentials` (instant-apply like the other toggles, preserving `draft` round-trip in `build_app_settings_from_draft`).
- [ ] **Step 3:** In `views/add_download.rs`:
  - Add `pub auth_user_override: bool` (reset to `false` on modal open / reset) and `pub fn sync_auto_credential(&mut self, auto_use: bool)`.
  - When `auto_use && !self.auth_user_override`: look up `find_matching_credential(&self.available_credentials, &self.url_input)`. If found, set `use_auth = true` and `selected_credential_id = Some(entry.id.clone())`; if not found, clear `selected_credential_id = None` and `use_auth = false`.
  - When user manually toggles `use_auth`, picks a credential from the dropdown, or edits username/password, set `auth_user_override = true`.
  - Call `sync_auto_credential(auto_use)` on modal open (with prefilled URL), URL typing, and URL paste.
- [ ] **Step 4:** In `app.rs`:
  - In `quick_download` (Fast Download / Quick URL): if `self.settings.auto_use_keyring_credentials`, resolve `find_matching_credential(&self.keyring_view.entries, &url)` and pass its `CredentialPair` to both discovery and fast download requests.
  - In batch file discovery/submit: when `self.settings.auto_use_keyring_credentials` and no explicit credential was manually selected, resolve each batch entry's URL independently via `find_matching_credential`.
- [ ] **Step 5:** Add unit tests in `views/add_download.rs` covering auto-select on match, auto-clear on non-matching URL, and preserving manual user override.

---

### Task 3: C# Shared Credential Matcher, Setting & Controller Auto-Apply (`BearDL/Nickvision.Parabolic.Shared`)

**Files:**
- Create: `C:\Users\PC\Documents\Projects\BearDL\Nickvision.Parabolic.Shared\Helpers\CredentialMatcher.cs`
- Modify: `C:\Users\PC\Documents\Projects\BearDL\Nickvision.Parabolic.Shared\Helpers\IConfigurationServiceExtensions.cs`
- Modify: `C:\Users\PC\Documents\Projects\BearDL\Nickvision.Parabolic.Shared\Controllers\PreferencesViewController.cs`
- Modify: `C:\Users\PC\Documents\Projects\BearDL\Nickvision.Parabolic.Shared\Controllers\AddDownloadDialogController.cs`
- Modify: `C:\Users\PC\Documents\Projects\BearDL\Nickvision.Parabolic.Shared\Services\DiscoveryService.cs`

**Interfaces:**
- Produces:
  - `CredentialMatcher.FindBestMatch(IEnumerable<Credential> credentials, Uri? targetUrl) -> Credential?`
  - `IConfigurationServiceExtensions.AutoUseKeyringCredentials` (`bool`, default `true`)
  - `PreferencesViewController.AutoUseKeyringCredentials` (`bool`)
  - `AddDownloadDialogController.AutoUseKeyringCredentials` (`bool`)
  - `AddDownloadDialogController.FindMatchingCredentialAsync(Uri url) -> Task<Credential?>`

- [ ] **Step 1:** Create `CredentialMatcher.cs` implementing exact URL > longest path prefix > normalized host (ignoring `www.`) > subdomain match, rejecting empty/invalid/non-HTTP(S) credential URLs and preserving first entry on ties.
- [ ] **Step 2:** Add `AutoUseKeyringCredentials` (default `true`) to `IConfigurationServiceExtensions.cs` and `PreferencesViewController.cs`.
- [ ] **Step 3:** In `AddDownloadDialogController.cs`:
  - Expose `AutoUseKeyringCredentials` and `FindMatchingCredentialAsync(Uri url)`.
  - In `AddFastDownloadsAsync(Uri url, Credential? credential, ...)`: if `credential is null && !url.IsFile && _configurationService.AutoUseKeyringCredentials`, resolve `credential = await FindMatchingCredentialAsync(url)`.
  - In `DiscoverAsync(Uri url, Credential? credential, ...)`: if `credential is null && !url.IsFile && _configurationService.AutoUseKeyringCredentials`, resolve `credential = await FindMatchingCredentialAsync(url)`.
- [ ] **Step 4:** In `DiscoveryService.cs` (`GetForBatchFileAsync`): inject `IKeyringService` (or resolve via optional parameter / existing services) so when `credential is null && _configurationService.AutoUseKeyringCredentials`, each batch entry resolves its own matching credential via `CredentialMatcher.FindBestMatch`.
- [ ] **Step 5:** Add regression test cases in `tests/duplicates/DuplicateDownloadChecks.csproj` (or a small check method) covering `CredentialMatcher.FindBestMatch` (empty URL, `www.`, subdomain boundary, longest prefix).

---

### Task 4: C# WinUI, GTK & Arabic PO Wiring (`BearDL`)

**Files:**
- Modify: `C:\Users\PC\Documents\Projects\BearDL\Nickvision.Parabolic.WinUI\Views\SettingsPage.xaml`
- Modify: `C:\Users\PC\Documents\Projects\BearDL\Nickvision.Parabolic.WinUI\Views\SettingsPage.xaml.cs`
- Modify: `C:\Users\PC\Documents\Projects\BearDL\Nickvision.Parabolic.WinUI\Views\AddDownloadDialog.xaml.cs`
- Modify: `C:\Users\PC\Documents\Projects\BearDL\Nickvision.Parabolic.GNOME\Blueprints\settings_dialog.blp`
- Modify: `C:\Users\PC\Documents\Projects\BearDL\Nickvision.Parabolic.GNOME\Views\SettingsDialog.cs`
- Modify: `C:\Users\PC\Documents\Projects\BearDL\Nickvision.Parabolic.GNOME\Views\AddDownloadDialog.cs`
- Modify: `C:\Users\PC\Documents\Projects\BearDL\resources\po\ar.po`

- [ ] **Step 1:** Add `AutoUseKeyringCredentials` toggle card to WinUI `SettingsPage.xaml` (Downloads tab) and apply `ToggleSwitchHelper.Apply` + bind load/save in `SettingsPage.xaml.cs`.
- [ ] **Step 2:** Add `Adw.SwitchRow` for `AutoUseKeyringCredentials` in GTK `settings_dialog.blp` and wire it in `SettingsDialog.cs`.
- [ ] **Step 3:** In both WinUI `AddDownloadDialog.xaml.cs` and GTK `AddDownloadDialog.cs`, track `_authUserOverride`; when URL changes (and `AutoUseKeyringCredentials` is true and `!_authUserOverride`), call `FindMatchingCredentialAsync(uri)` and auto-toggle auth + select the matching credential (or clear auto-selection if no match). Mark `_authUserOverride = true` on manual user toggle/dropdown/text edits.
- [ ] **Step 4:** Add Arabic gettext entries in `resources/po/ar.po` (keeping `translation-credits` empty).

---

### Task 5: Static & Diff Verification (Both Repos)

- [ ] **Step 1:** Run `git diff --check` in both `C:\Users\PC\Documents\Projects\BearDL-rust-gpui` and `C:\Users\PC\Documents\Projects\BearDL`.
- [ ] **Step 2:** Run `rustfmt --edition 2024 --check` / syntax parse on all modified Rust files and verify all symbols/types/imports across both Rust and C# files.
- [ ] **Step 3:** Confirm ZERO commits/pushes and that all pre-existing edits remain intact.
