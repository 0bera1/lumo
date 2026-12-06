# Lumo

A tiny Windows tray app for two things only:

- **Brightness** of external monitors over DDC/CI (VCP code `0x10`).
- **Night mode**: a warm colour temperature applied through the display gamma ramp.

Built with Tauri 2 (Rust) and React + TypeScript. No admin rights needed.

## Download

Get the installer from the [latest release](https://github.com/0bera1/lumo/releases/latest):
`Lumo_<version>_x64-setup.exe` (or the `.msi`).

Every push is also tested and built by GitHub Actions (`.github/workflows/build.yml`);
those installers are attached to the workflow run under **Artifacts**.

## Releasing

```
npm version patch   # or minor / major
git push --follow-tags
```

`npm version` bumps the version in `package.json` and the Rust crate
(`scripts/sync-version.mjs`; `tauri.conf.json` reads `package.json`), commits
`Release vX.Y.Z` and creates the `vX.Y.Z` tag. Pushing the tag builds the installers and
publishes a GitHub Release with them.

## Usage

- **Left click** the tray icon to open the popup (it hides when it loses focus).
  The header shows the app version and a Türkçe / English switch; the language is
  remembered and also applies to the tray menu.
- **Right click** for: *Gece modu aç/kapat*, *Başlangıçta çalıştır*, *Çıkış*.
- Global shortcuts:
  - `Ctrl+Alt+Up` / `Ctrl+Alt+Down` — brightness ±10
  - `Ctrl+Alt+N` — toggle night mode
- *Otomatik gece modu* turns night mode on/off between two times (default 22:00–07:00).
  A manual toggle stays in effect until the next schedule boundary.

Settings are stored in `%APPDATA%\com.beraekimci.lumo\settings.json`.

### Warmer than the allowed minimum

Windows rejects gamma ramps that deviate too far from identity. Lumo detects the
warmest temperature that is accepted and limits the slider to it. To allow warmer
values, add this registry value (admin rights and sign-out required):

```
HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ICM
  GdiIcmGammaRange (DWORD) = 256
```

Lumo never changes this automatically.

### Windows Night Light

If Windows' built-in Night Light is also on, both effects stack. Use one of them.

## Setup

1. Prerequisites:
   - Visual Studio 2022 Build Tools (or newer) with the **Desktop development with C++**
     workload (MSVC + Windows SDK).
   - Rust via rustup: `rustup default stable-x86_64-pc-windows-msvc`
   - Node.js LTS (20+)
   - WebView2 runtime (already present on Windows 11)
   - GitHub CLI: `winget install --id GitHub.cli`, then `gh auth login`
2. Install dependencies: `npm install`
3. Development: `npm run tauri dev`
4. Release build: `npm run tauri build` — MSI and NSIS installers end up in
   `src-tauri/target/release/bundle/`.
5. Unit tests: `cd src-tauri && cargo test`

## How it works

| File | Role |
| --- | --- |
| `src-tauri/src/ddc.rs` | Enumerates physical monitors and talks DDC/CI on one worker thread. Queued values are coalesced (only the newest is written), writes are throttled to one per 100 ms, failures retry and re-enumerate the monitors. |
| `src-tauri/src/gamma.rs` | Kelvin → RGB (Tanner Helland, normalised so 6500 K is identity), ramp builder, fades, re-applying the ramp every 3 s if it was reset, restoring the original ramp. |
| `src-tauri/src/watcher.rs` | Hidden window that listens for `WM_DISPLAYCHANGE` and resume from sleep to re-apply the ramp right away. |
| `src-tauri/src/state.rs` | App state persisted with `tauri-plugin-store`. |
| `src-tauri/src/schedule.rs` | Automatic night mode window. |
| `src-tauri/src/lib.rs` | Tauri commands, tray, global shortcuts, popup window, exit handling. |
| `src/App.tsx` | The popup UI. |

Notes:

- Some monitors (e.g. Samsung Odyssey G40B) return the **old** brightness value when read
  right after a write. Lumo therefore reads brightness only once at startup and keeps
  its own state afterwards.
- The original gamma ramp is restored on quit, on panic and on Ctrl+C in a console.
  If the process is killed forcefully, the next start detects the leftover warm ramp
  and restores neutral colours on exit.

## Manual test checklist

1. Brightness slider moves the real monitor brightness; dragging fast does not lag or queue.
2. `Ctrl+Alt+Up/Down` changes brightness, and the popup reflects it.
3. Night mode toggles a warm tint; the temperature slider changes it smoothly.
4. Change the refresh rate in Windows settings (240 → 144 → 240): night mode re-applies within ~3 s.
5. Sleep/wake the PC: brightness control still works (re-enumeration) and night mode re-applies.
6. Quit the app: colours return exactly to normal.

## License

MIT — see [LICENSE](LICENSE).
