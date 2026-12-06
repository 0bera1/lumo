# Lumo

**English** · [Türkçe](README.tr.md)

Lumo is a tiny Windows tray app that does two things:

- **Brightness** — change your external monitor's real (backlight) brightness from the
  desktop, without digging through the monitor's on-screen menu.
- **Night mode** — warm up the screen colours in the evening, by hand or on a schedule.

It lives in the system tray, starts in a second, needs no admin rights and uses almost no
resources. The interface is available in English and Turkish.

![Windows 10 | 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6) ![License: MIT](https://img.shields.io/badge/license-MIT-green)

## Download and install

1. Open the [latest release](https://github.com/0bera1/lumo/releases/latest).
2. Under **Assets**, download **`Lumo_<version>_x64-setup.exe`**.
3. Run it. The installer is not code-signed yet, so Windows SmartScreen may say
   *"Windows protected your PC"* — click **More info → Run anyway**.
4. Lumo starts and appears in the tray (bottom-right, maybe under the **^** arrow).

Requirements: Windows 10 or 11 (64-bit). WebView2 is already part of Windows 11 and is
installed automatically on Windows 10 if missing. The installer is in English or Turkish,
following your Windows language.

**Already installed?** Running `setup.exe` again detects the installed Lumo and offers to
**update** it (older version), **reinstall / repair** it (same version) or **uninstall** it.
It never creates a second entry in *Installed apps*.

**Updates:** Lumo checks GitHub for a new version at start and every few hours. When one is
available, the panel shows *New version available — Update*; one click downloads, installs
and restarts it. Updates are signed, so only official builds are installed.

To uninstall, use *Settings → Apps → Installed apps → Lumo*.

> Versions up to 0.1.2 were also published as `.msi`. If you installed both the `.msi` and
> the `setup.exe`, two *Lumo* entries appear in *Installed apps*: uninstall both, then
> install the latest `setup.exe` once.

## How to use

| Action | What it does |
| --- | --- |
| **Left click** the tray icon | Opens the panel (closes when you click elsewhere) |
| **Right click** the tray icon | Toggle night mode · Run at startup · Quit |
| `Ctrl+Alt+Up` / `Ctrl+Alt+Down` | Brightness +10 / −10 |
| `Ctrl+Alt+N` | Night mode on / off |

In the panel:

- **Brightness** — drag the slider; the monitor follows immediately.
- **Night mode** and **Temperature** — turn on and choose how warm (lower K = warmer).
- **Automatic night mode** — turns night mode on and off between two times
  (default 22:00–07:00). Toggling by hand overrides it until the next start/end time.
- **Language** — Türkçe / English in the top-right corner. The version is shown top-left.

Tips:

- If Windows' own **Night light** is also on, the two effects add up. Use one of them.
- When you quit Lumo, the screen colours return exactly to normal.
- Settings are saved in `%APPDATA%\com.beraekimci.lumo\settings.json`.

## Supported monitors

**Brightness** uses **DDC/CI**, the standard way a PC talks to a monitor over the video
cable. **Night mode** works on any screen, because it changes the colours on the PC side.

| | Brightness | Night mode |
| --- | --- | --- |
| External monitor with DDC/CI (DisplayPort, HDMI, DVI, USB-C/Thunderbolt DP Alt Mode) | ✅ | ✅ |
| Laptop built-in screen | ❌ (use the Windows / Fn keys) | ✅ |
| Monitor behind a DisplayLink USB adapter, many docks or KVM switches | ⚠️ usually not — they don't pass DDC/CI through | ✅ |
| TVs | ⚠️ rarely — most TVs don't implement DDC/CI | ✅ |

**Tested:** Samsung Odyssey G40B (27", 240 Hz) on an NVIDIA RTX 4070.

**Expected to work:** most desktop monitors from the last ~10 years support DDC/CI,
including models from Samsung, Dell, LG, ASUS, Acer, AOC, BenQ, MSI, Gigabyte, HP, Lenovo,
Philips, ViewSonic, Huawei and Xiaomi. Any GPU brand works (NVIDIA, AMD, Intel).

If brightness does not change:

1. Open the monitor's own menu and make sure **DDC/CI** is **On** (some brands disable it
   by default, or hide it under *System*, *Setup* or *Others*).
2. Turn off modes that lock brightness, such as *Eco*, *Dynamic contrast*, *HDR* or an
   automatic brightness sensor.
3. Connect directly with DisplayPort or HDMI instead of through an adapter or dock.

With several monitors, brightness is applied to every DDC/CI monitor; night mode applies to
the main display.

### Warmer than the allowed minimum

Windows limits how far the screen colours may be changed. If you go below that limit,
Lumo stops at the warmest value Windows accepts and shows a short note. To allow warmer
values, add this registry value (admin rights and sign-out required):

```
HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ICM
  GdiIcmGammaRange (DWORD) = 256
```

Lumo never changes this setting itself.

---

## For developers

Built with Tauri 2 (Rust) and React + TypeScript + Vite.

### Build from source

1. Prerequisites:
   - Visual Studio 2022 Build Tools (or newer) with the **Desktop development with C++**
     workload (MSVC + Windows SDK).
   - Rust via rustup: `rustup default stable-x86_64-pc-windows-msvc`
   - Node.js LTS (20+)
   - WebView2 runtime (already present on Windows 11)
   - GitHub CLI (for releasing): `winget install --id GitHub.cli`, then `gh auth login`
2. Install dependencies: `npm install`
3. Development: `npm run tauri dev`
4. Release build: `npm run tauri build` — installers end up in
   `src-tauri/target/release/bundle/`. (A plain `cargo build` does not embed the UI.)
5. Unit tests: `cd src-tauri && cargo test`

### Releasing

```
npm version patch   # or minor / major
git push --follow-tags
```

`npm version` bumps the version in `package.json` and the Rust crate
(`scripts/sync-version.mjs`; `tauri.conf.json` reads `package.json`), commits
`Release vX.Y.Z` and creates the `vX.Y.Z` tag. Pushing the tag makes GitHub Actions build
the installers and publish a release.

You can also release from the GitHub website: **Releases → Draft a new release**, create a
new tag such as `v0.2.0`, then **Publish release**. The workflow builds that tag (taking the
app version from the tag) and attaches the installers to your release. Leave the notes empty
to get the generated English/Turkish notes, or write your own. In this case the version in
`package.json` is not bumped in the repository; run `npm version <x.y.z>` before the next
terminal release if you want them in sync. Ordinary commits do not run any workflow; a build
can also be started by hand from *Actions → Release → Run workflow* (installers end up
under **Artifacts**).

### Auto-update

Release builds sign the installer and attach `latest.json`, which installed copies read from
`https://github.com/0bera1/lumo/releases/latest/download/latest.json`
(`tauri-plugin-updater`, public key in `tauri.conf.json`). The private key is stored in the
repository secret `TAURI_SIGNING_PRIVATE_KEY` (no password). Keep a backup of it: if it is
lost, existing installations can no longer verify new versions and have to be updated by
hand once. Local builds don't need the key.

### Release notes (English / Turkish)

Release notes are generated from the commits since the previous tag by
`scripts/changelog.mjs`. The commit subject is the English entry; add a `TR:` line to the
commit body for the Turkish one (otherwise the English text is reused):

```
Add brightness presets

TR: Parlaklık ön ayarları eklendi
```

Subjects starting with *Add* are listed as new features, *Fix* as fixes, the rest as changes.

### How it works

| File | Role |
| --- | --- |
| `src-tauri/src/ddc.rs` | Enumerates physical monitors and talks DDC/CI on one worker thread. Queued values are coalesced (only the newest is written), writes are throttled to one per 100 ms, failures retry and re-enumerate the monitors. |
| `src-tauri/src/gamma.rs` | Kelvin → RGB (Tanner Helland, normalised so 6500 K is identity), ramp builder, fades, re-applying the ramp every 3 s if it was reset, restoring the original ramp. |
| `src-tauri/src/watcher.rs` | Hidden window that listens for `WM_DISPLAYCHANGE` and resume from sleep to re-apply the ramp right away. |
| `src-tauri/src/state.rs` | App state persisted with `tauri-plugin-store`. |
| `src-tauri/src/schedule.rs` | Automatic night mode window. |
| `src-tauri/src/lib.rs` | Tauri commands, tray, global shortcuts, popup window, exit handling. |
| `src/App.tsx`, `src/i18n.ts` | The popup UI and its Turkish / English texts. |

Notes:

- Some monitors (e.g. Samsung Odyssey G40B) return the **old** brightness value when read
  right after a write. Lumo therefore reads brightness only once at startup and keeps
  its own state afterwards.
- The original gamma ramp is restored on quit, on panic and on Ctrl+C in a console.
  If the process is killed forcefully, the next start detects the leftover warm ramp and
  resets the colours immediately.

### Manual test checklist

1. Brightness slider moves the real monitor brightness; dragging fast does not lag or queue.
2. `Ctrl+Alt+Up/Down` changes brightness, and the popup reflects it.
3. Night mode toggles a warm tint; the temperature slider changes it smoothly.
4. Change the refresh rate in Windows settings (240 → 144 → 240): night mode re-applies within ~3 s.
5. Sleep/wake the PC: brightness control still works (re-enumeration) and night mode re-applies.
6. Quit the app: colours return exactly to normal.

## License

MIT — see [LICENSE](LICENSE).
