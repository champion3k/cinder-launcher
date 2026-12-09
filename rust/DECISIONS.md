# Decisions

## ADR-001: Tauri 2 with the existing React renderer

Status: accepted (2026-12-08)

Context: the Electron main/preload layer is about 4.2k lines; the React UI is about 6.3k lines and includes a 3D skin viewer, Markdown, canvas pixel scene and custom glass visuals. A native Rust UI would be a second full product.

Decision: use Tauri 2. Rust owns the backend. Reuse the current React renderer and replace the preload bridge with Tauri `invoke`.

Consequences: Electron disappears from the shipped app, but the UI stays TypeScript/React. Window controls, tray, dialogs and updater are reimplemented with Tauri APIs.

## ADR-002: Full feature parity

Status: accepted (2026-12-08)

Context: the user wants the whole launcher rewritten, not a reduced MVP.

Decision: port every existing feature, including Horizon, Microsoft auth, Modrinth, skins, servers, stats, backups, Discord, updates and customization.

Consequences: the port is multi-wave. No feature is declared done until its existing behavior works through Tauri.

## ADR-003: Preserve user data

Status: accepted (2026-12-08)

Context: existing accounts, instances, settings, skins, worlds and statistics live in `%APPDATA%\CINDER LAUNCHER`.

Decision: the Rust app reads and writes the same directory and file formats. Account tokens encrypted by the Electron app must remain decryptable.

Consequences: DPAPI migration and JSON shape compatibility are part of wave 1.

## ADR-004: Parallel build, then cutover

Status: accepted (2026-12-08)

Context: the Electron app is currently usable and the Rust port is large.

Decision: keep Electron runnable. Build and test Tauri alongside it; replace the installer only after parity.

Consequences: two build paths exist during the port. The original remains the fallback until wave 3.

## ADR-005: Windows x64 NSIS installer

Status: accepted (2026-12-08)

Context: the current product is Windows x64 and uses an NSIS installer.

Decision: Tauri targets Windows x64 and ships an NSIS installer with the same product name and app data path.

Consequences: WebView2 runtime is required. Installer signing remains optional.

## ADR-006: Mirror the `window.rust` API

Status: accepted (2026-12-08)

Context: every renderer page calls `window.rust.<namespace>.<method>`.

Decision: during the port, a renderer shim maps the same namespaces/methods to Tauri commands. Pages change only when a command is deliberately removed.

Consequences: incremental migration without rewriting all pages at once. The shim stays as the permanent Tauri bridge; the Electron preload path is gone.

## ADR-007: Cut over to Tauri and remove Electron

Status: accepted (2026-12-08)

Context: Waves 0–2 reached feature parity and the Tauri NSIS build installed successfully next to the Electron build.

Decision: ship the Tauri build, remove Electron sources and dependencies, keep a source archive at `rust/electron-reference-2.6.0.zip`.

Consequences: install size drops to ~4.5 MB, one runtime (WebView2), same app data. The archived Electron source is not built and is kept only for reference.

