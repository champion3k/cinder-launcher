# CINDER LAUNCHER — Rust/Tauri port map

Status: shipped Tauri 2 launcher (2026-12-09). Electron code removed; reference zip in `rust/electron-reference-2.6.0.zip`.
Wave 3.5 (2026-12-09): Ely.by login, GitHub Releases auto-update, branded NSIS installer, publish prep (`PUBLISH.md`, `.github/workflows/release.yml`), README with screenshots/perf/comparison.

## Goal

Standalone Windows x64 launcher with the current feature set:

- Minecraft Java: Vanilla, Fabric, Forge, NeoForge, Quilt;
- Horizon 26.3: prepare, verify, launch;
- Bedrock Edition: detect/launch/URI servers/appx install;
- accounts: offline + Microsoft device login;
- instances, Java, memory, game options;
- Modrinth search/install, `.mrpack` import, mod updates;
- Horizon mod catalog/install;
- skins/capes with 3D preview;
- servers, stats, screenshots, world backups;
- Discord RPC, update feed, autostart, tray;
- appearance settings and customization.

Rust owns every backend operation. React renderer is reused through Tauri `invoke`.
Electron runtime is removed at cutover.

## Decisions

See `DECISIONS.md`.

- ADR-001: Tauri 2 + existing React renderer.
- ADR-002: full feature parity.
- ADR-003: preserve `%APPDATA%\CINDER LAUNCHER` data.
- ADR-004: parallel build, cut over after parity.
- ADR-005: Windows x64 NSIS installer.
- ADR-006: Tauri commands mirror the existing `window.rust` API.

## Waves

### Wave 0 — Rust shell and foundation

State: done (2026-12-08)

- `src-tauri` Tauri 2 crate, frameless window, titlebar controls;
- renderer API shim: `window.rust` backed by `invoke` when Tauri, old preload when Electron;
- Vite renderer build for Tauri;
- settings store, paths, app info;
- single instance and always-on-top;
- verified Home and Settings load in Tauri; Electron build still passes.

Deferred to Wave 1: tray, autostart and window-opacity behavior.

Exit: `cargo build` and Tauri debug build pass; Home/settings open; original Electron build unchanged.

### Wave 1 — Core launcher runtime

State: done (2026-12-08)

- accounts: offline + Microsoft device login, DPAPI-compatible `enc:` tokens;
- instances CRUD, selection and per-instance `options.txt`;
- versions: Mojang manifest, Fabric/Quilt/Forge/NeoForge lists and profiles;
- Java scan (registry-free `where` + known JDK roots), Mojang runtime and Temurin download;
- Minecraft install/launch for Vanilla, Fabric, Forge, NeoForge, Quilt;
- Horizon prepare (signed bundle, pinned Minecraft files) and launch;
- stats/playtime, world backups (create/list/restore/delete);
- servers list/add/remove/ping (Minecraft protocol);
- settings behavior: tray, autostart, window opacity, UI scale.

Exit met: offline account launched Vanilla 1.20.1, Fabric, Forge, NeoForge and Horizon from Tauri; Electron build unchanged.

Notes:

- Forge/NeoForge install runs the official installer with `--installClient <root>`; tests need `launcher_profiles.json` in the Minecraft root.
- `version_name` uses the inherited game version so Forge's `ignoreList` hides the vanilla jar from the module layer.

### Wave 2 — Content and services

State: done (2026-12-08)

- Modrinth search, categories, project detail and versions;
- mod/resourcepack/shader install with SHA-512/SHA-1 checks and `.rust-mods.json`;
- `.mrpack` import: creates the instance, installs the loader and pack files/overrides;
- mod list/remove/update checks/update all;
- Horizon mod catalog, detail, install, toggle and remove;
- skins: offline state/texture, Microsoft profile, upload/reset/cape;
- screenshots list/thumbnail/delete/open;
- Discord RPC, update feed check/apply.

Verified: Sodium search/detail/install and load in Fabric, `.mrpack` (Fabulously Optimized, 48 mods),
Horizon Zoom install/toggle/remove, screenshot thumbnail, all pages load in Tauri.

Not verified end-to-end: Microsoft skin upload and Discord presence (need Azure Client ID /
Discord Application ID); update download (needs feed host).

Exit met: every page works through Tauri without a `window.rust` stub.

### Wave 3 — Parity and cutover

State: done (2026-12-08)

- Tauri NSIS installer built and installed to `%LOCALAPPDATA%\CINDER LAUNCHER`;
- Start Menu shortcut, uninstaller and version metadata present;
- Electron `main`/`preload`, `electron-vite` config and npm deps removed;
- Electron source archived to `rust/electron-reference-2.6.0.zip`;
- installed build verified: existing account, instance, settings and Horizon data load.

Installer: `src-tauri\target\release\bundle\nsis\CINDER LAUNCHER_2.6.0_x64-setup.exe`.

Exit met.

## Out of scope

- Native Rust UI (egui/Slint).
- CurseForge/Technic catalogs (removed earlier).
- Native Horizon mods that require compilation in Horizon Launcher.

## Next unit

Maintenance: add integration tests for install/launch paths and validate Microsoft skin upload,
Discord presence and the update feed with real IDs.
