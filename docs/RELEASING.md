# BearDL releases

Read [CURRENT_TASK.md](CURRENT_TASK.md) first. It owns the current release, CI links,
and user acceptance status; historical failures do not reopen resolved issues. The user requires all new
edits to stay local until explicitly asking for a commit. Do not interpret this
release guide as authorization to commit, push, install tools, or start a build.
When delivery is authorized, use `2-sa/BearDL` and the user's chosen `main` branch.
Keep SDKs, build tools, dependencies, and certificate setup on GitHub runners.
Ask and wait for explicit permission before downloading or installing software
on the user's device; a build request does not grant that permission.

`.github/workflows/release.yml` builds and publishes only when **Build and release BearDL** is explicitly run manually. Pushes to `main` run the focused download/subtitle checks instead of packaging all platforms. Temporary uploads retain files for one day; published Releases remain the durable download channel.
Pull request checks and standalone platform workflows produce artifacts only.

## Windows download before release publication

Windows jobs upload `BearDLSetup-x64` and `BearDLSetup-arm64` artifacts as soon as
their packaging completes. They can be downloaded while Linux or macOS jobs are
still running; there is no need to wait for the final release job.

Get the artifact IDs with:

```powershell
gh api repos/2-sa/BearDL/actions/runs/RUN_ID/artifacts
```

Give the verified link
`https://github.com/2-sa/BearDL/actions/runs/RUN_ID/artifacts/ARTIFACT_ID`.
Explain that this downloads a ZIP containing the EXE, rather than presenting it
as a direct EXE link. For a published release, use the verified tag-specific
`https://github.com/2-sa/BearDL/releases/download/VERSION/BearDLSetup-x64.exe`
link. Check that it belongs to the commit containing the requested fix; the
`latest` URL can still point to an older build until publication finishes.

## Version and publication

The release workflow assigns `2026.5.(100 + run_number)` to all six builds.
Rerunning a workflow keeps its version; a new workflow run gets a newer version.
MSBuild propagates it to application assemblies; installers and macOS bundle
metadata receive the same value. The application reads its assembly version.

Publication runs only when all Windows, macOS, and Linux builds succeed. The
workflow creates a numeric tag pointing to the built commit and publishes these
assets together:

- `BearDLSetup-x64.exe`, `BearDLSetup-arm64.exe`
- `BearDLPortable-x64.zip`, `BearDLPortable-arm64.zip`
- `BearDL-macOS-x64.zip`, `BearDL-macOS-arm64.zip`
- `BearDL-macOS-x64.dmg`, `BearDL-macOS-arm64.dmg`
- `BearDL-linux-x86_64.flatpak`, `BearDL-linux-aarch64.flatpak`
- `SHA256SUMS.txt`

The Windows updater checks published releases in `2-sa/BearDL`, selects the
matching `setup-x64.exe` or `setup-arm64.exe` suffix, and checks the GitHub asset
digest. Keep installer filenames stable. Dependency updates still use their own
upstream projects. Draft releases and Actions artifacts are not application updates.

## Platform verification

The focused checks include `tests/engine/EngineChecks.csproj` on Windows, Linux,
and macOS. It exercises the Shared download lifecycle with local child processes
and fake persistence/extractor dependencies, including queue advancement, recovery
failure, final paths, and concurrent submissions. It does not replace frontend
builds or real downloads. Additional checks cover bounded diagnostic storage, cached log reads, partial batch failures, cancellation, malformed and cyclic playlists, and real SQLite recovery rollback and reopening. The SQLite checks use a uniquely named temporary application database and do not access the user database. New local tests have no CI result until their commit runs.

Windows bundles include runtime and media tools. macOS ZIPs preserve executable
permissions and contain the app and dependencies; builds target macOS 15 or later.
The macOS workflow also creates compressed read-only DMGs with an Applications
shortcut for drag-and-drop installation. It verifies the disk image, mounts it
read-only, and checks the bundled app's signature before uploading both the DMG
and ZIP. Apple Silicon users should select `BearDL-macOS-arm64.dmg`; Intel users
should select `BearDL-macOS-x64.dmg`. Changing the package format does not fix or
verify startup crashes.

The macOS app is ad-hoc signed, not Apple-notarized. Flatpak requires its referenced
GNOME runtime. CI success does not establish visual or download correctness.

Record user acceptance separately from checks performed by the maintainer. Historical
baseline releases (such as `2026.5.145`) were confirmed working by the user on
Windows and macOS; check [CURRENT_TASK.md](CURRENT_TASK.md) for the current
release's runtime acceptance status. CI success does not claim new screenshots or
new resource measurements.

For future UI changes, before announcing a release as visually verified, test Arabic RTL, English LTR,
caption controls, scrolling, normal downloads, Fast Download, playlists, and
updating from an older Windows release. Fixes are published by the next successful
run; do not move an existing version tag to different source code.
