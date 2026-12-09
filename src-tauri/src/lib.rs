// Enables deeply nested json! literals in settings defaults.
#![recursion_limit = "512"]

mod accounts;
mod backups;
mod bedrock;
mod content;
mod discord;
mod ely;
mod horizon;
mod horizon_mods;
mod instances;
mod java;
mod minecraft;
mod mods;
mod msauth;
mod paths;
mod runtime;
mod screenshots;
mod servers;
mod settings;
mod skins;
mod stats;
mod updates;
mod util;
mod versions;

use minecraft::Emit;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

static INSTALLING: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
static QUITTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn installing() -> &'static Mutex<HashSet<String>> {
    INSTALLING.get_or_init(|| Mutex::new(HashSet::new()))
}

fn begin_install(id: &str) -> Result<(), String> {
    let mut set = installing().lock().map_err(|_| "Внутренняя ошибка")?;
    if set.contains(id) {
        return Err("Установка этой сборки уже идёт".into());
    }
    set.insert(id.to_string());
    Ok(())
}

fn end_install(id: &str) {
    if let Ok(mut set) = installing().lock() {
        set.remove(id);
    }
}

fn emitter(app: AppHandle, instance_id: String) -> Emit {
    std::sync::Arc::new(move |payload: Value| {
        let mut payload = payload;
        if let Some(map) = payload.as_object_mut() {
            map.insert("instanceId".into(), Value::String(instance_id.clone()));
        }
        let _ = app.emit("launcher-event", payload);
    })
}

#[tauri::command]
fn app_info() -> Value {
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "paths": paths::Paths::get().value(),
        "platform": std::env::consts::OS
    })
}

#[tauri::command]
fn system_info() -> Value {
    use sysinfo::System;
    let mut system = System::new();
    system.refresh_memory();
    json!({
        "totalRamMb": (system.total_memory() / 1024 / 1024) as u64,
        "cores": system.physical_core_count().unwrap_or(0)
    })
}

#[tauri::command]
fn pick_folder(app: AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    app.dialog()
        .file()
        .blocking_pick_folder()
        .map(|path| path.to_string())
}

#[tauri::command]
fn settings_get() -> Value {
    settings::load()
}

#[tauri::command]
fn settings_save(window: WebviewWindow, patch: Value) -> Result<Value, String> {
    let next = settings::save(&patch)?;
    if let Some(value) = patch.get("alwaysOnTop").and_then(Value::as_bool) {
        window.set_always_on_top(value).map_err(|e| e.to_string())?;
    }
    if patch.get("windowOpacity").is_some() {
        apply_opacity(&window, &next);
    }
    if patch.get("uiScale").is_some() {
        apply_ui_scale(&window, &next);
    }
    if patch.get("launchAtStartup").is_some() {
        apply_autostart(next.get("launchAtStartup").and_then(Value::as_bool).unwrap_or(false));
    }
    if patch.get("launcherWidth").is_some() || patch.get("launcherHeight").is_some() {
        apply_window_size(&window, &next);
    }
    if patch.get("discordClientId").is_some() {
        discord::clear();
    }
    Ok(next)
}

fn apply_ui_scale(window: &WebviewWindow, settings: &Value) {
    let scale = settings
        .get("uiScale")
        .and_then(Value::as_f64)
        .unwrap_or(100.0)
        .clamp(80.0, 130.0)
        / 100.0;
    let _ = window.set_zoom(scale);
}

#[cfg(windows)]
fn apply_opacity(window: &WebviewWindow, settings: &Value) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, SetLayeredWindowAttributes, SetWindowLongW, GWL_EXSTYLE, LWA_ALPHA,
        WS_EX_LAYERED,
    };
    let percent = settings
        .get("windowOpacity")
        .and_then(Value::as_i64)
        .unwrap_or(100)
        .clamp(70, 100);
    let Ok(hwnd) = window.hwnd() else { return };
    let hwnd: HWND = hwnd.0;
    unsafe {
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE);
        SetWindowLongW(hwnd, GWL_EXSTYLE, style | WS_EX_LAYERED as i32);
        let alpha = ((percent as f64 / 100.0) * 255.0).round() as u8;
        SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);
    }
}

#[cfg(not(windows))]
fn apply_opacity(_window: &WebviewWindow, _settings: &Value) {}

fn apply_window_size(window: &WebviewWindow, settings: &Value) {
    use tauri::LogicalSize;
    let width = settings
        .get("launcherWidth")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let height = settings
        .get("launcherHeight")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    if width < 900 || height < 600 || width > 7680 || height > 4320 {
        return;
    }
    let _ = window.set_size(LogicalSize::new(width as f64, height as f64));
}

#[cfg(windows)]
fn apply_autostart(enabled: bool) {    let exe = std::env::current_exe().unwrap_or_default();
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let mut command = std::process::Command::new("reg");
    if enabled {
        command.args([
            "add",
            key,
            "/v",
            "CINDER LAUNCHER",
            "/t",
            "REG_SZ",
            "/d",
            &format!("\"{}\"", exe.to_string_lossy()),
            "/f",
        ]);
    } else {
        command.args(["delete", key, "/v", "CINDER LAUNCHER", "/f"]);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let _ = command.output();
}

#[cfg(not(windows))]
fn apply_autostart(enabled: bool) {
    let exe = std::env::current_exe().unwrap_or_default();
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = config.join("autostart");
    let file = dir.join("cinder-launcher.desktop");
    if enabled {
        let _ = std::fs::create_dir_all(&dir);
        let body = format!(
            "[Desktop Entry]\nType=Application\nName=CINDER LAUNCHER\nComment=Minecraft launcher\nExec=\"{}\"\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
            exe.display()
        );
        let _ = std::fs::write(file, body);
    } else {
        let _ = std::fs::remove_file(file);
    }
}

#[tauri::command]
fn window_minimize(window: WebviewWindow) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
fn window_toggle_maximize(window: WebviewWindow) -> Result<bool, String> {
    if window.is_maximized().map_err(|e| e.to_string())? {
        window.unmaximize().map_err(|e| e.to_string())?;
        Ok(false)
    } else {
        window.maximize().map_err(|e| e.to_string())?;
        Ok(true)
    }
}

#[tauri::command]
fn window_is_maximized(window: WebviewWindow) -> Result<bool, String> {
    window.is_maximized().map_err(|e| e.to_string())
}

#[tauri::command]
fn window_close(window: WebviewWindow) -> Result<(), String> {
    window.close().map_err(|e| e.to_string())
}

#[tauri::command]
fn shell_open_external(url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Разрешены только HTTP(S)-ссылки".into());
    }
    open::that(url).map_err(|e| e.to_string())
}

#[tauri::command]
fn shell_open_path(path: String) -> Result<(), String> {
    let paths = paths::Paths::get();
    let target = PathBuf::from(&path);
    let allowed = [&paths.root, &paths.minecraft, &paths.logs];
    if !allowed.iter().any(|base| {
        target == **base || target.starts_with(base)
    }) {
        return Err("Путь вне папки лаунчера".into());
    }
    open::that(path).map_err(|e| e.to_string())
}

#[tauri::command]
fn appearance_read_background(file: String) -> Result<Option<String>, String> {
    paths::background_data_url(&PathBuf::from(file))
}

#[tauri::command]
fn appearance_clear_background() -> Result<bool, String> {
    let dir = paths::Paths::get().backgrounds;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("custom.") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    Ok(true)
}

#[tauri::command]
fn appearance_save_background(source: String) -> Result<String, String> {
    let source = PathBuf::from(source);
    let ext = source
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !["png", "jpg", "jpeg", "webp", "gif", "bmp"].contains(&ext.as_str()) {
        return Err("Поддерживаются PNG, JPG, WebP, GIF и BMP".into());
    }
    let data = std::fs::read(&source).map_err(|e| e.to_string())?;
    if data.len() > 25 * 1024 * 1024 {
        return Err("Фон больше 25 МБ".into());
    }
    let dir = paths::Paths::get().backgrounds;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with("custom.") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let dest = dir.join(format!("custom.{ext}"));
    std::fs::write(&dest, data).map_err(|e| e.to_string())?;
    Ok(dest.to_string_lossy().to_string())
}

#[tauri::command]
fn appearance_pick_background(app: AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    app.dialog()
        .file()
        .add_filter("Изображение", &["png", "jpg", "jpeg", "webp", "gif", "bmp"])
        .blocking_pick_file()
        .map(|path| path.to_string())
}

#[tauri::command]
fn accounts_list() -> Value {
    json!({
        "accounts": accounts::list_accounts(),
        "selected": accounts::selected_id()
    })
}

#[tauri::command]
fn accounts_add_offline(name: String) -> Result<Value, String> {
    accounts::add_offline(&name)
}

#[tauri::command]
fn accounts_remove(id: String) -> Result<Vec<Value>, String> {
    accounts::remove(&id)
}

#[tauri::command]
fn accounts_select(id: String) -> Result<Vec<Value>, String> {
    accounts::select(&id)
}

#[tauri::command]
async fn accounts_ely_authenticate(username: String, password: String) -> Result<Value, String> {
    let session = ely::authenticate(&username, &password).await?;
    accounts::upsert_ely(
        &session.name,
        &session.uuid,
        &session.access_token,
        &session.client_token,
    )
}

#[tauri::command]
async fn auth_ms_start() -> Result<Value, String> {
    msauth::start_device_login().await
}

#[tauri::command]
async fn auth_ms_poll(flow_id: String) -> Value {
    msauth::poll_device_login(&flow_id).await
}

#[tauri::command]
async fn versions_list() -> Result<Value, String> {
    versions::list_versions().await
}

#[tauri::command]
async fn loaders_list(mc_version: String, loader: String) -> Result<Vec<Value>, String> {
    versions::list_loaders(&mc_version, &loader).await
}

#[tauri::command]
async fn java_scan() -> Vec<Value> {
    java::scan(true).await
}

#[tauri::command]
fn java_browse(app: AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    app.dialog()
        .file()
        .add_filter("Java", &["exe"])
        .blocking_pick_file()
        .map(|path| path.to_string())
}

#[tauri::command]
fn instances_list() -> Vec<Value> {
    instances::list()
}

#[tauri::command]
fn instances_create(input: Value) -> Result<Value, String> {
    instances::create(&input)
}

#[tauri::command]
fn instances_delete(id: String) -> Result<Vec<Value>, String> {
    if runtime::is_running(&id) {
        return Err("Сначала закройте игру".into());
    }
    instances::delete(&id)?;
    Ok(instances::list())
}

#[tauri::command]
fn instances_update(id: String, patch: Value) -> Result<Value, String> {
    instances::update(&id, &patch)
}

#[tauri::command]
fn instances_open_folder(id: String) -> Result<(), String> {
    let dir = paths::Paths::get().instance_dir(&id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    open::that(dir).map_err(|e| e.to_string())
}

#[tauri::command]
fn instances_status(id: String) -> Value {
    json!({ "running": runtime::is_running(&id) })
}

#[tauri::command]
async fn game_install(app: AppHandle, id: String) -> Result<Value, String> {
    begin_install(&id)?;
    let emit = emitter(app, id.clone());
    let result = minecraft::install_instance(&id, &emit).await;
    end_install(&id);
    result
}

#[tauri::command]
async fn game_launch(app: AppHandle, id: String, options: Option<Value>) -> Result<Value, String> {
    if runtime::is_running(&id) {
        return Err("Эта сборка уже запущена".into());
    }
    let emit = emitter(app.clone(), id.clone());
    minecraft::launch_instance(
        &id,
        &emit,
        &options.unwrap_or(json!({})),
        Some(&app),
    )
    .await
}

#[tauri::command]
fn game_kill(id: String) -> bool {
    runtime::kill(&id)
}

#[tauri::command]
fn stats_get(instance_id: Option<String>) -> Value {
    stats::get(instance_id.as_deref())
}

#[tauri::command]
fn stats_daily(instance_id: Option<String>, days: Option<i64>) -> Value {
    stats::daily(instance_id.as_deref(), days.unwrap_or(30))
}

#[tauri::command]
fn servers_list() -> Vec<Value> {
    servers::list()
}

#[tauri::command]
fn servers_add(input: Value) -> Result<Value, String> {
    servers::add(&input)
}

#[tauri::command]
fn servers_remove(id: String) -> Result<Vec<Value>, String> {
    servers::remove(&id)
}

#[tauri::command]
async fn servers_ping(host: String, port: Option<i64>) -> Value {
    servers::ping(host, port.unwrap_or(25565)).await
}

#[tauri::command]
fn backups_list(instance_id: String) -> Vec<Value> {
    backups::list(&instance_id)
}

#[tauri::command]
async fn backups_create(instance_id: String) -> Result<Vec<Value>, String> {
    backups::backup_worlds(&instance_id, Some(true)).await?;
    Ok(backups::list(&instance_id))
}

#[tauri::command]
fn backups_delete(instance_id: String, name: String) -> Result<Vec<Value>, String> {
    backups::delete(&instance_id, &name)
}

#[tauri::command]
async fn backups_restore(instance_id: String, name: String) -> Result<Value, String> {
    backups::restore(&instance_id, &name).await
}

#[tauri::command]
fn backups_open_folder(instance_id: String) -> Result<(), String> {
    let dir = paths::Paths::get().backups.join(&instance_id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    open::that(dir).map_err(|e| e.to_string())
}

#[tauri::command]
async fn content_categories(kind: Option<String>) -> Result<Value, String> {
    content::categories(kind.as_deref().unwrap_or("mod")).await
}

#[tauri::command]
async fn content_search(params: Option<Value>) -> Result<Value, String> {
    content::search(&params.unwrap_or(json!({}))).await
}

#[tauri::command]
async fn content_project(project_id: String, options: Option<Value>) -> Result<Value, String> {
    content::project(&project_id, &options.unwrap_or(json!({}))).await
}

#[tauri::command]
async fn content_install(
    app: AppHandle,
    instance_id: String,
    project_id: String,
    version_id: Option<String>,
) -> Result<Value, String> {
    let emit = emitter(app, instance_id.clone());
    content::install(&instance_id, &project_id, version_id.as_deref(), &emit).await
}

#[tauri::command]
async fn content_install_modpack(
    app: AppHandle,
    project_id: String,
    version_id: Option<String>,
) -> Result<Value, String> {
    let emit = emitter(app, format!("modpack-{project_id}"));
    content::install_modpack(&project_id, version_id.as_deref(), &emit).await
}

#[tauri::command]
async fn mods_search(params: Option<Value>) -> Result<Value, String> {
    mods::search(&params.unwrap_or(json!({}))).await
}

#[tauri::command]
async fn mods_install(app: AppHandle, instance_id: String, project_id: String) -> Result<Value, String> {
    let emit = emitter(app, instance_id.clone());
    mods::install(&instance_id, &project_id, &emit).await
}

#[tauri::command]
fn mods_list(instance_id: Option<String>) -> Vec<Value> {
    instance_id
        .as_deref()
        .map(mods::list)
        .unwrap_or_default()
}

#[tauri::command]
fn mods_remove(instance_id: String, filename: String) -> Result<Vec<Value>, String> {
    mods::remove(&instance_id, &filename)
}

#[tauri::command]
async fn mods_check_updates(instance_id: String) -> Result<Value, String> {
    mods::check_updates(&instance_id).await
}

#[tauri::command]
async fn mods_update_all(
    app: AppHandle,
    instance_id: String,
    updates: Value,
) -> Result<Vec<Value>, String> {
    let emit = emitter(app, instance_id.clone());
    mods::update_all(&instance_id, &updates, &emit).await
}

#[tauri::command]
async fn horizon_mods_catalog(params: Option<Value>) -> Result<Value, String> {
    horizon_mods::search(&params.unwrap_or(json!({}))).await
}

#[tauri::command]
async fn horizon_mods_project(project_id: String) -> Result<Value, String> {
    horizon_mods::project(&project_id).await
}

#[tauri::command]
async fn horizon_mods_install(
    app: AppHandle,
    instance_id: String,
    project_id: String,
) -> Result<Value, String> {
    let emit = emitter(app, instance_id.clone());
    horizon_mods::install(&instance_id, &project_id, &emit).await
}

#[tauri::command]
fn horizon_mods_list(instance_id: Option<String>) -> Result<Vec<Value>, String> {
    match instance_id {
        Some(id) => horizon_mods::list(&id),
        None => Ok(Vec::new()),
    }
}

#[tauri::command]
fn horizon_mods_remove(instance_id: String, filename: String) -> Result<Vec<Value>, String> {
    horizon_mods::remove(&instance_id, &filename)
}

#[tauri::command]
fn horizon_mods_toggle(
    instance_id: String,
    filename: String,
    enabled: bool,
) -> Result<Vec<Value>, String> {
    horizon_mods::set_enabled_command(&instance_id, &filename, enabled)
}

#[tauri::command]
fn shots_list(instance_id: Option<String>) -> Vec<Value> {
    screenshots::list(instance_id.as_deref())
}

#[tauri::command]
fn shots_thumb(file: String) -> Result<Option<String>, String> {
    screenshots::thumbnail(&file)
}

#[tauri::command]
fn shots_delete(file: String) -> Result<bool, String> {
    screenshots::delete(&file)
}

#[tauri::command]
fn shots_open(file: String) -> Result<(), String> {
    screenshots::open(&file)
}

#[tauri::command]
async fn skins_state(account_id: Option<String>) -> Result<Value, String> {
    skins::state(account_id.as_deref()).await
}

#[tauri::command]
fn skins_texture(account_id: Option<String>) -> Result<Value, String> {
    skins::texture(account_id.as_deref())
}

#[tauri::command]
async fn skins_upload(
    app: AppHandle,
    account_id: String,
    variant: Option<String>,
    offline: Option<bool>,
) -> Result<Option<Value>, String> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app
        .dialog()
        .file()
        .add_filter("PNG", &["png"])
        .blocking_pick_file();
    let Some(path) = picked else { return Ok(None) };
    let path = path.to_string();
    if offline.unwrap_or(false) {
        return skins::set_offline(&account_id, &path).map(Some);
    }
    skins::upload(
        &account_id,
        &path,
        variant.as_deref().unwrap_or("classic"),
    )
    .await
    .map(Some)
}

#[tauri::command]
async fn skins_reset(account_id: String) -> Result<Value, String> {
    skins::reset(&account_id).await
}

#[tauri::command]
async fn skins_cape(account_id: String, cape_id: Option<String>) -> Result<Value, String> {
    skins::cape(&account_id, cape_id.as_deref()).await
}

#[tauri::command]
async fn updates_check() -> Result<Value, String> {
    updates::check().await
}

#[tauri::command]
async fn bedrock_status() -> Result<Value, String> {
    bedrock::status().await
}

#[tauri::command]
async fn bedrock_launch(server: Option<Value>) -> Result<Value, String> {
    bedrock::launch(server.as_ref()).await
}

#[tauri::command]
fn bedrock_open_store() -> Result<(), String> {
    bedrock::open_store()
}

#[tauri::command]
async fn bedrock_install_appx(app: AppHandle) -> Result<Value, String> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app
        .dialog()
        .file()
        .add_filter(
            "Пакет приложения",
            &["appx", "msix", "appxbundle", "msixbundle"],
        )
        .blocking_pick_file();
    let Some(path) = picked else {
        return Ok(json!({ "canceled": true }));
    };
    bedrock::install_appx(&path.to_string()).await
}

#[tauri::command]
async fn updates_apply(info: Value) -> Result<Value, String> {
    updates::apply(&info).await
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Открыть CINDER LAUNCHER", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;
    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("CINDER LAUNCHER")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "quit" => {
                QUITTING.store(true, std::sync::atomic::Ordering::SeqCst);
                runtime::kill_all();
                app.exit(0);
            }
            _ => {
                show_main_window(app);
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn close_to_tray() -> bool {
    settings::load()
        .get("closeToTray")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let paths = paths::Paths::get();
            paths.ensure();
            let handle = app.handle().clone();
            runtime::init(handle.clone());
            if let Some(window) = app.get_webview_window("main") {
                let values = settings::load();
                if let Some(always) = values.get("alwaysOnTop").and_then(Value::as_bool) {
                    let _ = window.set_always_on_top(always);
                }
                apply_ui_scale(&window, &values);
                apply_opacity(&window, &values);
                apply_window_size(&window, &values);
            }
            let _ = build_tray(&handle);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if !QUITTING.load(std::sync::atomic::Ordering::SeqCst) && close_to_tray() {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            system_info,
            pick_folder,
            settings_get,
            settings_save,
            window_minimize,
            window_toggle_maximize,
            window_is_maximized,
            window_close,
            shell_open_external,
            shell_open_path,
            appearance_read_background,
            appearance_clear_background,
            appearance_save_background,
            appearance_pick_background,
            accounts_list,
            accounts_add_offline,
            accounts_remove,
            accounts_select,
            accounts_ely_authenticate,
            auth_ms_start,
            auth_ms_poll,
            versions_list,
            loaders_list,
            java_scan,
            java_browse,
            instances_list,
            instances_create,
            instances_delete,
            instances_update,
            instances_open_folder,
            instances_status,
            game_install,
            game_launch,
            game_kill,
            stats_get,
            stats_daily,
            servers_list,
            servers_add,
            servers_remove,
            servers_ping,
            backups_list,
            backups_create,
            backups_delete,
            backups_restore,
            backups_open_folder,
            updates_check,
            updates_apply,
            bedrock_status,
            bedrock_launch,
            bedrock_open_store,
            bedrock_install_appx,
            content_categories,
            content_search,
            content_project,
            content_install,
            content_install_modpack,
            mods_search,
            mods_install,
            mods_list,
            mods_remove,
            mods_check_updates,
            mods_update_all,
            horizon_mods_catalog,
            horizon_mods_project,
            horizon_mods_install,
            horizon_mods_list,
            horizon_mods_remove,
            horizon_mods_toggle,
            shots_list,
            shots_thumb,
            shots_delete,
            shots_open,
            skins_state,
            skins_texture,
            skins_upload,
            skins_reset,
            skins_cape
        ])
        .run(tauri::generate_context!())
        .expect("error while running CINDER LAUNCHER");
}
