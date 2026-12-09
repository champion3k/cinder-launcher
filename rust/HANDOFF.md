# Handoff

## State

Cutover complete (2026-12-08). CINDER LAUNCHER ships as Tauri 2 + Rust; Electron source is removed.
Reference archive: `rust/electron-reference-2.6.0.zip` (main/preload/config/package.json only).

Installed build: `%LOCALAPPDATA%\CINDER LAUNCHER\cinder-launcher.exe`
Installer: `src-tauri\target\release\bundle\nsis\CINDER LAUNCHER_2.6.0_x64-setup.exe`
Data: `%APPDATA%\CINDER LAUNCHER` (same formats as the Electron build).

## Layout

- `src/renderer` — React UI, `window.rust` bridge in `tauri-api.js`;
- `src-tauri` — Rust backend;
- `rust/` — MAP, DECISIONS, GLOSSARY, this handoff.

Rust modules: `paths`, `settings`, `util`, `runtime`, `accounts`, `msauth`, `ely`, `instances`, `versions`,
`java`, `minecraft`, `horizon`, `content`, `mods`, `horizon_mods`, `skins`, `screenshots`, `updates`,
`discord`, `stats`, `servers`, `backups`, `bedrock`.

## Build

```powershell
npm ci
npm run dev        # tauri dev
npm run build      # release + NSIS
```

Settings are split into pages: the left column («Лаунчер» / «Игра») shows one section at a time.
`scene` setting picks the animated background; `theme` picks UI colors.

Debug WebView2 remote debugging:

```powershell
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--remote-debugging-port=9222'
```

## Verified

- installed NSIS build starts, finds the existing account, instance, settings and Horizon data;
- Vanilla/Fabric/Forge/NeoForge/Quilt install and launch; Horizon 26.3 first frame;
- Modrinth search/detail/install (Sodium loads), `.mrpack` import (48 mods);
- mod updates, Horizon mod install/toggle/remove;
- offline skins, screenshots, backups, stats, server ping, tray, autostart, opacity, zoom;
- all pages load with no renderer errors;
- Ely.by: `POST authserver.ely.by/auth/authenticate`, error mapping, `validate`/`refresh`, authlib-injector
  download from GitHub (sha256), launch adds `-javaagent:…=https://authserver.ely.by/api/authlib-injector`;
- updates: GitHub Releases backend (`latest.json` asset preferred, else `.exe` + `digest`), live-checked
  against `notepad-plus-plus/notepad-plus-plus`; version chip in menu gets a pulsing dot and opens Settings;
- NSIS installer: branded header/sidebar bitmaps (`scripts/make-installer-art.ps1` → `build/installer/*.bmp`),
  Russian/English, full wizard demo captured (welcome/directory/install/finish).

## Bedrock

`bedrock.rs`: `bedrock_status` (PowerShell `Get-AppxPackage`), `bedrock_launch` (`minecraft://`, optional
`?addExternalServer=`), `bedrock_open_store` (`ms-windows-store://pdp/?productid=9NBLGGH2JHXJ`),
`bedrock_install_appx` (dialog + `Add-AppxPackage`). Page: `src/renderer/src/pages/Bedrock.jsx`, nav id
`bedrock`, visibility toggle in Settings.

Download of the official package through the Xbox GDK title-update service is not implemented — it needs an
Xbox-authenticated session and MSIXVC install machinery (see LeviLauncher). CINDER launches what the user
already owns and installs Store packages from a local file.

## Not verified in production

- Microsoft skin upload/cape (needs Azure Client ID);
- Discord presence (needs Discord Application ID);
- real Ely.by login with an owned account (error path and token plumbing verified against live API);
- update download from a real published release (needs the repo pushed and a release created).

## Next

1. user review of the launcher and installer (then publish per `PUBLISH.md`);
2. integration tests for install/launch;
3. optional code signing to remove SmartScreen warning;
4. keep `rust/MAP.md` current.
