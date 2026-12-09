use crate::accounts;
use crate::instances;
use crate::java;
use crate::paths::{read_json, write_json, Paths};
use crate::settings;
use crate::stats;
use crate::util::{
    download_file, extract_zip, http, maven_path, now_iso, now_ms, safe_name, sha1_bytes,
};
use crate::versions;
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tauri::Manager;

pub type Emit = Arc<dyn Fn(Value) + Send + Sync>;

pub struct Resolved {
    pub id: String,
    pub data: Value,
    pub jar_id: String,
}

fn version_json_path(root: &Path, id: &str) -> PathBuf {
    root.join("versions").join(id).join(format!("{id}.json"))
}

fn load_chain(root: &Path, id: &str) -> Result<Vec<Value>, String> {
    let mut chain = Vec::new();
    let mut current = id.to_string();
    for _ in 0..10 {
        let path = version_json_path(root, &current);
        let data = read_json(&path);
        if !data.is_object() {
            return Err(format!(
                "Описание версии {current} не найдено. Установите сборку заново."
            ));
        }
        chain.push(data.clone());
        match data.get("inheritsFrom").and_then(Value::as_str) {
            Some(parent) if !parent.is_empty() => current = parent.to_string(),
            _ => break,
        }
    }
    Ok(chain)
}

pub fn resolve_version(root: &Path, id: &str) -> Result<Resolved, String> {
    let chain = load_chain(root, id)?;
    let mut merged = chain
        .last()
        .cloned()
        .ok_or_else(|| "Пустая цепочка версий".to_string())?;
    let mut libraries: Vec<Value> = Vec::new();
    let mut jvm_args: Vec<Value> = Vec::new();
    let mut game_args: Vec<Value> = Vec::new();
    let mut jar_id = id.to_string();
    let mut jar_found = false;

    // Child-most version wins for scalar fields and libraries.
    for node in chain.iter() {
        if let Some(items) = node.get("libraries").and_then(Value::as_array) {
            for library in items {
                let key = library
                    .get("name")
                    .and_then(Value::as_str)
                    .map(maven_key)
                    .unwrap_or_default();
                if key.is_empty()
                    || libraries.iter().any(|existing| {
                        existing
                            .get("name")
                            .and_then(Value::as_str)
                            .map(maven_key)
                            .as_deref()
                            == Some(key.as_str())
                    })
                {
                    continue;
                }
                libraries.push(library.clone());
            }
        }
        if !jar_found
            && node
                .get("downloads")
                .and_then(|d| d.get("client"))
                .and_then(|c| c.get("url"))
                .and_then(Value::as_str)
                .map(|url| !url.is_empty())
                .unwrap_or(false)
        {
            jar_found = true;
            jar_id = node
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or(id)
                .to_string();
        }
    }
    // Parent arguments come first, child arguments are appended.
    for node in chain.iter().rev() {
        if let Some(items) = node
            .get("arguments")
            .and_then(|a| a.get("jvm"))
            .and_then(Value::as_array)
        {
            jvm_args.extend(items.iter().cloned());
        }
        if let Some(items) = node
            .get("arguments")
            .and_then(|a| a.get("game"))
            .and_then(Value::as_array)
        {
            game_args.extend(items.iter().cloned());
        }
    }
    let mut seen_fields: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for node in chain.iter() {
        for key in [
            "mainClass",
            "assets",
            "assetIndex",
            "downloads",
            "javaVersion",
            "logging",
            "type",
            "minecraftArguments",
        ] {
            if let Some(value) = node.get(key) {
                if !value.is_null() && seen_fields.insert(key) {
                    merged[key] = value.clone();
                }
            }
        }
    }
    merged["id"] = Value::String(id.to_string());
    merged["libraries"] = Value::Array(libraries);
    if !jvm_args.is_empty() {
        merged["arguments"]["jvm"] = Value::Array(jvm_args);
    }
    if !game_args.is_empty() {
        merged["arguments"]["game"] = Value::Array(game_args);
    }
    Ok(Resolved {
        id: id.to_string(),
        data: merged,
        jar_id,
    })
}

fn maven_key(name: &str) -> String {
    let body = name.split('@').next().unwrap_or(name);
    let parts: Vec<&str> = body.split(':').collect();
    if parts.len() >= 2 {
        let mut key = format!("{}:{}", parts[0], parts[1]);
        if parts.len() >= 4 {
            key.push(':');
            key.push_str(parts[3]);
        }
        key
    } else {
        body.to_string()
    }
}

fn emit_progress(emit: &Emit, stage: &str, done: u64, total: u64) {
    emit(json!({
        "type": "progress",
        "stage": stage,
        "progress": done,
        "total": total
    }));
}

fn emit_log(emit: &Emit, line: &str) {
    emit(json!({ "type": "log", "line": line }));
    if crate::settings::load()
        .get("eventJournal")
        .and_then(Value::as_str)
        .unwrap_or("off")
        == "file"
    {
        let path = Paths::get().logs.join("events.log");
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(&path)
        {
            use std::io::Write;
            let _ = writeln!(file, "{} {}", now_iso(), line);
        }
    }
}

fn rule_matches(rule: &Value) -> bool {
    let os = rule.get("os");
    if let Some(os) = os {
        if let Some(name) = os.get("name").and_then(Value::as_str) {
            let host = if cfg!(windows) {
                "windows"
            } else if cfg!(target_os = "macos") {
                "osx"
            } else {
                "linux"
            };
            if name != host {
                return false;
            }
        }
        if let Some(arch) = os.get("arch").and_then(Value::as_str) {
            let matches = match arch {
                "x86" => cfg!(target_arch = "x86"),
                "x86_64" | "amd64" => cfg!(target_arch = "x86_64"),
                "arm64" => cfg!(target_arch = "aarch64"),
                _ => false,
            };
            if !matches {
                return false;
            }
        }
        if let Some(version) = os.get("version").and_then(Value::as_str) {
            if !version.is_empty() {
                // Windows version regexes are rare in vanilla manifests; accept them.
            }
        }
    }
    if let Some(features) = rule.get("features").and_then(Value::as_object) {
        for (key, expected) in features {
            let actual = match key.as_str() {
                "is_demo_user" => false,
                "has_custom_resolution" => false,
                "has_quick_plays_support" => false,
                "is_quick_play_singleplayer" => false,
                "is_quick_play_multiplayer" => false,
                "is_quick_play_realms" => false,
                _ => false,
            };
            if expected.as_bool().unwrap_or(false) != actual {
                return false;
            }
        }
    }
    true
}

fn rules_allow(value: &Value) -> bool {
    let Some(rules) = value.get("rules").and_then(Value::as_array) else {
        return true;
    };
    let mut allowed = false;
    for rule in rules {
        if rule_matches(rule) {
            allowed = rule
                .get("action")
                .and_then(Value::as_str)
                .map(|action| action == "allow")
                .unwrap_or(false);
        }
    }
    allowed
}

fn library_artifact(library: &Value) -> Option<(String, String, Option<String>, Option<u64>)> {
    // returns (relative_path, url, sha1, size)
    if let Some(artifact) = library.get("downloads").and_then(|d| d.get("artifact")) {
        if let (Some(path), Some(url)) = (
            artifact.get("path").and_then(Value::as_str),
            artifact.get("url").and_then(Value::as_str),
        ) {
            if !url.is_empty() {
                return Some((
                    path.to_string(),
                    url.to_string(),
                    artifact.get("sha1").and_then(Value::as_str).map(|v| v.to_string()),
                    artifact.get("size").and_then(Value::as_u64),
                ));
            }
        }
    }
    let name = library.get("name").and_then(Value::as_str)?;
    let (path, _) = maven_path(name);
    let base = library
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or("https://libraries.minecraft.net/")
        .trim_end_matches('/');
    Some((path.clone(), format!("{base}/{path}"), None, None))
}

fn library_native(library: &Value) -> Option<(String, String, Option<String>, Option<u64>)> {
    let os_key = if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    };
    let natives = library.get("natives")?.get(os_key)?.as_str()?;
    let arch = if cfg!(target_arch = "x86") { "32" } else { "64" };
    let classifier = natives.replace("${arch}", arch);
    if let Some(download) = library
        .get("downloads")
        .and_then(|d| d.get("classifiers"))
        .and_then(|c| c.get(&classifier))
    {
        if let (Some(path), Some(url)) = (
            download.get("path").and_then(Value::as_str),
            download.get("url").and_then(Value::as_str),
        ) {
            return Some((
                path.to_string(),
                url.to_string(),
                download.get("sha1").and_then(Value::as_str).map(|v| v.to_string()),
                download.get("size").and_then(Value::as_u64),
            ));
        }
    }
    let name = library.get("name").and_then(Value::as_str)?;
    let with_classifier = format!("{name}:{classifier}");
    let (path, _) = maven_path(&with_classifier);
    let base = library
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or("https://libraries.minecraft.net/")
        .trim_end_matches('/');
    Some((path.clone(), format!("{base}/{path}"), None, None))
}

pub async fn install_dependencies(
    root: &Path,
    resolved: &Resolved,
    emit: &Emit,
) -> Result<(), String> {
    let libraries_dir = root.join("libraries");
    let natives_dir = root.join("versions").join(&resolved.id).join("natives");
    let libraries = resolved
        .data
        .get("libraries")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let total = libraries.len() as u64;
    for (index, library) in libraries.iter().enumerate() {
        if !rules_allow(library) {
            continue;
        }
        let stage = "Проверка библиотек и ресурсов";
        if let Some((rel, url, sha1, size)) = library_artifact(library) {
            let dest = libraries_dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
            download_file(&url, &dest, sha1.as_deref(), size, stage, |_, _, _| {}).await?;
        }
        if let Some((rel, url, sha1, size)) = library_native(library) {
            let archive = libraries_dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
            download_file(&url, &archive, sha1.as_deref(), size, stage, |_, _, _| {}).await?;
            let exclude: Vec<String> = library
                .get("extract")
                .and_then(|e| e.get("exclude"))
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(|v| v.to_string())
                        .collect()
                })
                .unwrap_or_default();
            extract_zip(&archive, &natives_dir, &exclude)?;
        }
        emit_progress(emit, stage, index as u64 + 1, total);
    }

    // Assets
    if let Some(asset_index) = resolved.data.get("assetIndex") {
        if let Some(url) = asset_index.get("url").and_then(Value::as_str) {
            let id = asset_index
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("legacy");
            let index_path = root.join("assets").join("indexes").join(format!("{id}.json"));
            let ok = index_path.exists()
                && index_path
                    .metadata()
                    .map(|m| m.len() > 0)
                    .unwrap_or(false)
                && sha1_file_matches(&index_path, asset_index.get("sha1").and_then(Value::as_str));
            if !ok {
                download_file(
                    url,
                    &index_path,
                    asset_index.get("sha1").and_then(Value::as_str),
                    asset_index.get("size").and_then(Value::as_u64),
                    "Загрузка индекса ресурсов",
                    |_, _, _| {},
                )
                .await?;
            }
            install_assets(root, id, &index_path, emit).await?;
        }
    }

    // Logging config
    if let Some(logging) = resolved.data.get("logging").and_then(|l| l.get("client")) {
        if let Some(file) = logging.get("file") {
            if let (Some(url), Some(id)) = (
                file.get("url").and_then(Value::as_str),
                file.get("id").and_then(Value::as_str),
            ) {
                let dest = root.join("assets").join("log_configs").join(id);
                download_file(
                    url,
                    &dest,
                    file.get("sha1").and_then(Value::as_str),
                    file.get("size").and_then(Value::as_u64),
                    "Загрузка конфигурации журнала",
                    |_, _, _| {},
                )
                .await?;
            }
        }
    }
    Ok(())
}

fn sha1_file_matches(path: &Path, expected: Option<&str>) -> bool {
    match expected {
        Some(expected) if !expected.is_empty() => crate::util::sha1_file(path)
            .map(|actual| actual == expected)
            .unwrap_or(false),
        _ => true,
    }
}

async fn install_assets(
    root: &Path,
    index_id: &str,
    index_path: &Path,
    emit: &Emit,
) -> Result<(), String> {
    let index = read_json(index_path);
    let objects = index
        .get("objects")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let total = objects.len() as u64;
    if total == 0 {
        return Ok(());
    }
    let done = Arc::new(AtomicU64::new(0));
    let objects_dir = root.join("assets").join("objects");
    let is_legacy = index_id == "legacy" || index_id == "pre-1.6";
    let mut entries: Vec<(String, String, Option<u64>)> = Vec::new();
    for (name, object) in objects.iter() {
        let Some(hash) = object.get("hash").and_then(Value::as_str) else {
            continue;
        };
        let size = object.get("size").and_then(Value::as_u64);
        let rel = format!("{}/{}", &hash[..2], hash);
        let dest = objects_dir.join(&rel);
        if !dest.exists() {
            entries.push((name.clone(), hash.to_string(), size));
        }
    }
    let pending = entries.len() as u64;
    if pending > 0 {
        emit_progress(emit, "Загрузка ресурсов Minecraft", 0, pending);
    }
    let index_name = index_id.to_string();
    let emit_clone = emit.clone();
    let done_clone = done.clone();
    futures_util::stream::iter(entries.into_iter().map(move |(name, hash, size)| {
        let objects_dir = objects_dir.clone();
        let emit = emit_clone.clone();
        let counter = done_clone.clone();
        let index_name = index_name.clone();
        async move {
            let rel = format!("{}/{}", &hash[..2], hash);
            let dest = objects_dir.join(&rel);
            let url = format!("https://resources.download.minecraft.net/{rel}");
            let result = download_file(&url, &dest, Some(&hash), size, "Загрузка ресурсов Minecraft", |_, _, _| {}).await;
            if result.is_ok() && (index_name == "legacy" || index_name == "pre-1.6") {
                let _ = copy_legacy_asset(root, &index_name, &name, &dest);
            }
            if result.is_ok() {
                let current = counter.fetch_add(1, Ordering::Relaxed) + 1;
                if current % 50 == 0 || current == pending {
                    emit_progress(&emit, "Загрузка ресурсов Minecraft", current, pending);
                }
            }
            result
        }
    }))
    .buffer_unordered(8)
    .collect::<Vec<Result<(), String>>>()
    .await
    .into_iter()
    .collect::<Result<Vec<_>, _>>()?;
    if is_legacy {
        let done = done.load(Ordering::Relaxed);
        emit_progress(emit, "Загрузка ресурсов Minecraft", done, total);
    }
    Ok(())
}

fn copy_legacy_asset(root: &Path, index_id: &str, name: &str, source: &Path) -> Result<(), String> {
    let target_root = if index_id == "pre-1.6" {
        root.join("assets").join("resources")
    } else {
        root.join("assets").join("virtual").join(index_id)
    };
    let target = target_root.join(name.replace('/', std::path::MAIN_SEPARATOR_STR));
    if target.exists() {
        return Ok(());
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::copy(source, &target).map_err(|e| e.to_string())?;
    Ok(())
}

pub async fn install_vanilla(root: &Path, mc_version: &str, emit: &Emit) -> Result<Value, String> {
    let meta = versions::find_version_meta(mc_version).await?;
    let dir = root.join("versions").join(mc_version);
    let json_path = dir.join(format!("{mc_version}.json"));
    let jar_path = dir.join(format!("{mc_version}.jar"));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    if !json_path.exists() {
        emit_progress(emit, &format!("Получение описания Minecraft {mc_version}"), 0, 0);
        let url = meta
            .get("url")
            .and_then(Value::as_str)
            .ok_or("Нет ссылки на описание версии")?;
        let response = http().get(url).send().await.map_err(|e| e.to_string())?;
        if !response.status().is_success() {
            return Err(format!("Описание версии: HTTP {}", response.status()));
        }
        let bytes = response.bytes().await.map_err(|e| e.to_string())?;
        let expected = meta.get("sha1").and_then(Value::as_str).unwrap_or("");
        if !expected.is_empty() && sha1_bytes(&bytes) != expected {
            return Err("Описание версии повреждено".into());
        }
        std::fs::write(&json_path, &bytes).map_err(|e| e.to_string())?;
    }
    let data = read_json(&json_path);
    if !jar_path.exists() {
        emit_progress(emit, &format!("Установка Minecraft {mc_version}"), 0, 0);
        if let Some(client) = data
            .get("downloads")
            .and_then(|d| d.get("client"))
            .cloned()
        {
            if let Some(url) = client.get("url").and_then(Value::as_str) {
                let stage = format!("Загрузка клиента Minecraft {mc_version}");
                download_file(
                    url,
                    &jar_path,
                    client.get("sha1").and_then(Value::as_str),
                    client.get("size").and_then(Value::as_u64),
                    &stage,
                    |name, done, total| emit_progress(emit, name, done, total),
                )
                .await?;
            }
        }
    }
    if !jar_path.exists() {
        return Err(format!("Клиент Minecraft {mc_version} не загрузился"));
    }
    Ok(data)
}

fn write_version_json(root: &Path, id: &str, data: &Value) -> Result<(), String> {
    let dir = root.join("versions").join(id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    write_json(&dir.join(format!("{id}.json")), data)
}

async fn install_fabric(
    root: &Path,
    mc_version: &str,
    loader_version: &str,
    emit: &Emit,
) -> Result<String, String> {
    emit_progress(emit, &format!("Установка Fabric {loader_version}"), 0, 0);
    let profile = versions::fabric_profile(mc_version, loader_version).await?;
    let id = profile
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("fabric-loader")
        .to_string();
    write_version_json(root, &id, &profile)?;
    Ok(id)
}

async fn install_quilt(
    root: &Path,
    mc_version: &str,
    loader_version: &str,
    emit: &Emit,
) -> Result<String, String> {
    emit_progress(emit, &format!("Установка Quilt {loader_version}"), 0, 0);
    let profile = versions::quilt_profile(mc_version, loader_version).await?;
    let id = profile
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("quilt-loader")
        .to_string();
    write_version_json(root, &id, &profile)?;
    Ok(id)
}

fn installer_url(loader: &str, mc_version: &str, loader_version: &str) -> (String, String) {
    match loader {
        "forge" => (
            format!(
                "https://maven.minecraftforge.net/net/minecraftforge/forge/{mc_version}-{loader_version}/forge-{mc_version}-{loader_version}-installer.jar"
            ),
            format!("forge-{mc_version}-{loader_version}-installer.jar"),
        ),
        "neoforge" if mc_version == "1.20.1" => {
            let full = if loader_version.starts_with(&format!("{mc_version}-")) {
                loader_version.to_string()
            } else {
                format!("{mc_version}-{loader_version}")
            };
            (
                format!(
                    "https://maven.neoforged.net/releases/net/neoforged/forge/{full}/forge-{full}-installer.jar"
                ),
                format!("forge-{full}-installer.jar"),
            )
        }
        _ => (
            format!(
                "https://maven.neoforged.net/releases/net/neoforged/neoforge/{loader_version}/neoforge-{loader_version}-installer.jar"
            ),
            format!("neoforge-{loader_version}-installer.jar"),
        ),
    }
}

async fn install_forge_like(
    root: &Path,
    mc_version: &str,
    loader: &str,
    loader_version: &str,
    java_path: &str,
    emit: &Emit,
) -> Result<String, String> {
    emit_progress(emit, &format!("Установка {loader} {loader_version}"), 0, 0);
    let (url, filename) = installer_url(loader, mc_version, loader_version);
    let jar_path = Paths::get().installer_cache.join(&filename);
    download_file(&url, &jar_path, None, None, &format!("Скачивание {loader} {loader_version}"), |_, _, _| {})
        .await?;

    let launcher_profiles = root.join("launcher_profiles.json");
    if !launcher_profiles.exists() {
        let _ = std::fs::write(
            &launcher_profiles,
            r#"{"profiles":{},"settings":{},"version":3}"#,
        );
    }

    let mut command = tokio::process::Command::new(java_path);
    let java_home = Path::new(java_path)
        .parent()
        .and_then(|bin| bin.parent())
        .map(|home| home.to_path_buf());
    command
        .arg("-jar")
        .arg(&jar_path)
        .arg("--installClient")
        .arg(root)
        .current_dir(root);
    if let Some(java_home) = &java_home {
        command.env("JAVA_HOME", java_home);
        let mut paths = vec![java_home.join("bin")];
        if let Some(existing) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&existing));
        }
        if let Ok(joined) = std::env::join_paths(paths) {
            command.env("PATH", joined);
        }
    }
    #[cfg(windows)]
    {
        command.creation_flags(0x08000000);
    }
    let output = command
        .output()
        .await
        .map_err(|e| format!("Запуск установщика {loader}: {e}"))?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() {
        let tail = format!("{stdout}\n{stderr}");
        let tail: String = tail
            .lines()
            .rev()
            .take(6)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        return Err(format!("Установщик {loader} завершился с ошибкой:\n{tail}"));
    }
    let profile_bytes = crate::util::read_zip_entry(&jar_path, "install_profile.json")
        .map_err(|e| format!("Установщик {loader} повреждён: {e}"))?;
    let profile: Value = serde_json::from_slice(&profile_bytes)
        .map_err(|e| format!("install_profile.json: {e}"))?;
    let version_id = profile
        .get("version")
        .and_then(Value::as_str)
        .map(|v| v.to_string())
        .or_else(|| {
            profile
                .get("versionInfo")
                .and_then(|v| v.get("id"))
                .and_then(Value::as_str)
                .map(|v| v.to_string())
        })
        .ok_or("Установщик не назвал версию")?;
    if !version_json_path(root, &version_id).exists() {
        return Err(format!(
            "Установщик {loader} не создал версию {version_id}"
        ));
    }
    Ok(version_id)
}

pub fn guess_java_major(mc_version: &str) -> i64 {
    let prefix = |list: &[&str]| list.iter().any(|p| mc_version.starts_with(p));
    if prefix(&[
        "1.6.", "1.7.", "1.8", "1.9", "1.10", "1.11", "1.12", "1.13", "1.14", "1.15", "1.16",
    ]) {
        return 8;
    }
    if prefix(&["1.17", "1.18", "1.19"]) {
        return 17;
    }
    if prefix(&["1.20.1", "1.20.2", "1.20.3", "1.20.4"]) {
        return 17;
    }
    21
}

pub async fn install_instance(id: &str, emit: &Emit) -> Result<Value, String> {
    let instance = instances::get(id).ok_or("Сборка не найдена")?;
    let loader = instance
        .get("loader")
        .and_then(Value::as_str)
        .unwrap_or("vanilla")
        .to_string();
    if loader == "horizon" {
        if cfg!(not(windows)) {
            return Err("Horizon-сборки доступны только на Windows".into());
        }
        return crate::horizon::install(&instance, id, emit).await;
    }
    let mc_version = instance
        .get("mcVersion")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let loader_version = instance
        .get("loaderVersion")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let root = Paths::get().minecraft;
    let settings = settings::load();
    let vanilla = install_vanilla(&root, &mc_version, emit).await?;

    let java_major = vanilla
        .get("javaVersion")
        .and_then(|j| j.get("majorVersion"))
        .and_then(Value::as_i64)
        .unwrap_or_else(|| guess_java_major(&mc_version));
    let explicit = instance
        .get("javaPath")
        .and_then(Value::as_str)
        .filter(|p| !p.is_empty())
        .map(|p| p.to_string())
        .or_else(|| {
            settings
                .get("javaPath")
                .and_then(Value::as_str)
                .filter(|p| !p.is_empty())
                .map(|p| p.to_string())
        });
    let java_info = java::ensure(java_major, explicit.as_deref(), &mut |stage| {
        emit_log(emit, stage);
        emit_progress(emit, stage, 0, 0);
    })
    .await?;
    let java_path = java_info
        .get("path")
        .and_then(Value::as_str)
        .unwrap_or("java")
        .to_string();
    emit_log(
        emit,
        &format!(
            "Java: {java_path} ({}){}",
            java_info
                .get("version")
                .and_then(Value::as_str)
                .unwrap_or(""),
            if java_info.get("auto").and_then(Value::as_bool).unwrap_or(false) {
                " — скачана автоматически"
            } else {
                ""
            }
        ),
    );

    let version_id = match loader.as_str() {
        "fabric" => {
            install_fabric(&root, &mc_version, &loader_version, emit).await?
        }
        "quilt" => install_quilt(&root, &mc_version, &loader_version, emit).await?,
        "forge" => {
            install_forge_like(
                &root,
                &mc_version,
                "forge",
                &loader_version,
                &java_path,
                emit,
            )
            .await?
        }
        "neoforge" => {
            install_forge_like(
                &root,
                &mc_version,
                "neoforge",
                &loader_version,
                &java_path,
                emit,
            )
            .await?
        }
        _ => mc_version.clone(),
    };

    emit_progress(emit, "Проверка библиотек и ресурсов", 0, 0);
    let resolved = resolve_version(&root, &version_id)?;
    install_dependencies(&root, &resolved, emit).await?;
    let updated = instances::update(
        id,
        &json!({ "versionId": version_id, "installed": true }),
    )?;
    emit_progress(emit, "Готово", 1, 1);
    Ok(updated)
}

struct AuthInfo {
    name: String,
    uuid: String,
    access_token: String,
    user_type: String,
    ely: bool,
}

async fn auth_for_launch(emit: &Emit) -> Result<AuthInfo, String> {
    let account = accounts::selected_account()
        .ok_or("Сначала добавьте аккаунт на вкладке «Аккаунты»")?;
    let account_type = account
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("offline")
        .to_string();
    let name = account
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("Player")
        .to_string();
    let uuid_value = account
        .get("uuid")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let (access_token, _) = accounts::secrets(&account);
    if account_type == "offline" {
        let uuid = if uuid_value.is_empty() {
            accounts::offline_uuid(&name)
        } else {
            uuid_value
        };
        return Ok(AuthInfo {
            name,
            uuid,
            access_token: access_token.unwrap_or_else(|| "0".into()),
            user_type: "legacy".into(),
            ely: false,
        });
    }
    if account_type == "ely" {
        emit_log(emit, "Проверка сессии Ely.by…");
        let session = crate::ely::ensure_valid(&account).await?;
        return Ok(AuthInfo {
            name: if session.name.is_empty() { name } else { session.name },
            uuid: if session.uuid.is_empty() { uuid_value } else { session.uuid },
            access_token: session.access_token,
            user_type: "mojang".into(),
            ely: true,
        });
    }
    emit_log(emit, "Обновление входа Microsoft…");
    let fresh = crate::msauth::ensure_fresh(&account).await?;
    accounts::update_tokens(
        account.get("id").and_then(Value::as_str).unwrap_or(""),
        Some(&fresh.access_token),
        Some(&fresh.refresh_token),
        Some(now_ms() + 12 * 3600 * 1000),
        Some(&fresh.name),
        Some(&fresh.uuid),
    )?;
    Ok(AuthInfo {
        name: fresh.name,
        uuid: fresh.uuid,
        access_token: fresh.access_token,
        user_type: "msa".into(),
        ely: false,
    })
}

fn replace_placeholders(text: &str, values: &HashMap<&str, String>) -> String {
    let mut out = text.to_string();
    for (key, value) in values {
        out = out.replace(&format!("${{{key}}}"), value);
    }
    out
}

fn expand_arguments(arguments: &[Value], values: &HashMap<&str, String>) -> Vec<String> {
    let mut out = Vec::new();
    for argument in arguments {
        match argument {
            Value::String(text) => out.push(replace_placeholders(text, values)),
            Value::Object(_) => {
                if !rules_allow(argument) {
                    continue;
                }
                if let Some(value) = argument.get("value") {
                    match value {
                        Value::String(text) => {
                            out.push(replace_placeholders(text, values))
                        }
                        Value::Array(items) => {
                            for item in items {
                                if let Some(text) = item.as_str() {
                                    out.push(replace_placeholders(text, values));
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn split_legacy_arguments(text: &str) -> Vec<String> {
    text.split_whitespace().map(|part| part.to_string()).collect()
}

fn classpath_of(root: &Path, resolved: &Resolved) -> Result<String, String> {
    let mut entries: Vec<String> = Vec::new();
    let libraries = resolved
        .data
        .get("libraries")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for library in &libraries {
        if !rules_allow(library) {
            continue;
        }
        if let Some((rel, _, _, _)) = library_artifact(library) {
            let path = root
                .join("libraries")
                .join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
            if path.exists() {
                entries.push(path.to_string_lossy().to_string());
            }
        }
    }
    let jar = root
        .join("versions")
        .join(&resolved.jar_id)
        .join(format!("{}.jar", resolved.jar_id));
    entries.push(jar.to_string_lossy().to_string());
    let separator = if cfg!(windows) { ";" } else { ":" };
    Ok(entries.join(separator))
}

pub async fn launch_instance(
    id: &str,
    emit: &Emit,
    options: &Value,
    app: Option<&tauri::AppHandle>,
) -> Result<Value, String> {
    let mut instance = instances::get(id).ok_or("Сборка не найдена")?;
    if !instance
        .get("installed")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        emit_log(emit, "Сборка ещё не установлена — устанавливаю");
        install_instance(id, emit).await?;
        instance = instances::get(id).ok_or("Сборка не найдена")?;
    }
    let loader = instance
        .get("loader")
        .and_then(Value::as_str)
        .unwrap_or("vanilla")
        .to_string();
    let auth = auth_for_launch(emit).await?;
    let instance_name = instance
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("instance")
        .to_string();
    let launch_settings = settings::load();
    let game_dir = if launch_settings
        .get("useCommonGameDir")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        let custom = launch_settings
            .get("commonGameDir")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        if custom.is_empty() {
            Paths::get().instance_dir(id)
        } else {
            std::path::PathBuf::from(custom)
        }
    } else {
        Paths::get().instance_dir(id)
    };
    std::fs::create_dir_all(&game_dir).map_err(|e| e.to_string())?;
    let log_file = Paths::get().logs.join(format!("{}.log", safe_name(&instance_name)));
    std::fs::create_dir_all(Paths::get().logs).map_err(|e| e.to_string())?;
    let _ = std::fs::write(
        &log_file,
        format!("=== {} {} ===\n", now_iso(), instance_name),
    );
    let _ = crate::backups::backup_worlds(id, None).await;

    if loader == "horizon" {
        if cfg!(not(windows)) {
            return Err("Horizon-сборки доступны только на Windows".into());
        }
        if auth.ely {
            return Err(
                "Ely.by не поддерживается в Horizon-сборках: выберите Microsoft или офлайн-аккаунт"
                    .into(),
            );
        }
        let online = auth.user_type == "msa";
        return crate::horizon::launch(
            &instance,
            id,
            emit,
            crate::horizon::HorizonAuth {
                online,
                name: &auth.name,
                uuid: &auth.uuid,
                access_token: &auth.access_token,
                server: None,
            },
            options,
            &game_dir,
        )
        .await;
    }

    let root = Paths::get().minecraft;
    let version_id = instance
        .get("versionId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let resolved = resolve_version(&root, &version_id)?;
    let mc_version = instance
        .get("mcVersion")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let required = resolved
        .data
        .get("javaVersion")
        .and_then(|j| j.get("majorVersion"))
        .and_then(Value::as_i64)
        .unwrap_or_else(|| guess_java_major(&mc_version));
    let explicit = instance
        .get("javaPath")
        .and_then(Value::as_str)
        .filter(|p| !p.is_empty())
        .map(|p| p.to_string())
        .or_else(|| {
            launch_settings
                .get("javaPath")
                .and_then(Value::as_str)
                .filter(|p| !p.is_empty())
                .map(|p| p.to_string())
        });
    let java_info = java::ensure(required, explicit.as_deref(), &mut |stage| {
        emit_log(emit, stage);
    })
    .await?;
    let java_path = java_info
        .get("path")
        .and_then(Value::as_str)
        .unwrap_or("java")
        .to_string();
    let memory = instance
        .get("memoryMb")
        .and_then(Value::as_i64)
        .unwrap_or(4096)
        .clamp(1024, 32768);

    let natives_dir = root.join("versions").join(&resolved.id).join("natives");
    std::fs::create_dir_all(&natives_dir).map_err(|e| e.to_string())?;
    let assets_index = resolved
        .data
        .get("assetIndex")
        .and_then(|a| a.get("id"))
        .and_then(Value::as_str)
        .unwrap_or("legacy")
        .to_string();
    let assets_root = root.join("assets");

    let mut values: HashMap<&str, String> = HashMap::new();
    let launcher_version = env!("CARGO_PKG_VERSION");
    let classpath = classpath_of(&root, &resolved)?;
    let values_list = vec![
        ("auth_player_name", auth.name.clone()),
        ("version_name", resolved.jar_id.clone()),
        ("game_directory", game_dir.to_string_lossy().to_string()),
        ("assets_root", assets_root.to_string_lossy().to_string()),
        ("assets_index_name", assets_index.clone()),
        ("auth_uuid", auth.uuid.clone()),
        ("auth_access_token", auth.access_token.clone()),
        ("clientid", String::new()),
        ("auth_xuid", String::new()),
        ("user_type", auth.user_type.clone()),
        ("version_type", resolved.data.get("type").and_then(Value::as_str).unwrap_or("release").to_string()),
        ("natives_directory", natives_dir.to_string_lossy().to_string()),
        ("launcher_name", "CINDER LAUNCHER".to_string()),
        ("launcher_version", launcher_version.to_string()),
        ("classpath", classpath.clone()),
        ("library_directory", root.join("libraries").to_string_lossy().to_string()),
        (
            "classpath_separator",
            if cfg!(windows) { ";" } else { ":" }.to_string(),
        ),
        (
            "resolution_width",
            launch_settings
                .get("gameWidth")
                .and_then(Value::as_i64)
                .filter(|value| *value > 0)
                .unwrap_or(1280)
                .to_string(),
        ),
        (
            "resolution_height",
            launch_settings
                .get("gameHeight")
                .and_then(Value::as_i64)
                .filter(|value| *value > 0)
                .unwrap_or(720)
                .to_string(),
        ),
        ("game_assets", if assets_index == "legacy" {
            assets_root.join("virtual").join("legacy").to_string_lossy().to_string()
        } else {
            assets_root.to_string_lossy().to_string()
        }),
        ("user_properties", "{}".to_string()),
        ("auth_session", auth.access_token.clone()),
    ];
    for (key, value) in values_list {
        values.insert(key, value);
    }

    let mut jvm_args: Vec<String> = Vec::new();
    if let Some(arguments) = resolved
        .data
        .get("arguments")
        .and_then(|a| a.get("jvm"))
        .and_then(Value::as_array)
    {
        jvm_args = expand_arguments(arguments, &values);
    } else {
        jvm_args.push(format!(
            "-Djava.library.path={}",
            natives_dir.to_string_lossy()
        ));
        jvm_args.push("-cp".into());
        jvm_args.push(classpath.clone());
    }

    let mut command_args: Vec<String> = vec![
        format!("-Xmx{memory}M"),
        "-Xms512M".into(),
        "-Dfile.encoding=UTF-8".into(),
        "-XX:+UseG1GC".into(),
        "-Dminecraft.launcher.brand=CINDER LAUNCHER".into(),
        format!("-Dminecraft.launcher.version={launcher_version}"),
    ];
    if auth.ely {
        let agent = crate::ely::ensure_agent()
            .await
            .map_err(|e| format!("Не удалось подготовить authlib-injector: {e}"))?;
        command_args.push(format!(
            "-javaagent:{}={agent}",
            crate::ely::AGENT_API,
            agent = agent.display()
        ));
        emit_log(emit, "Ely.by: authlib-injector подключён");
    }
    if let Some(logging) = resolved
        .data
        .get("logging")
        .and_then(|l| l.get("client"))
    {
        if let (Some(argument), Some(id)) = (
            logging.get("argument").and_then(Value::as_str),
            logging.get("file").and_then(|f| f.get("id")).and_then(Value::as_str),
        ) {
            let path = root.join("assets").join("log_configs").join(id);
            if path.exists() {
                let uri = format!(
                    "file:/{}",
                    path.to_string_lossy()
                        .replace('\\', "/")
                        .replace(' ', "%20")
                );
                command_args.push(argument.replace("${path}", &uri));
            }
        }
    }
    command_args.extend(jvm_args);
    let main_class = resolved
        .data
        .get("mainClass")
        .and_then(Value::as_str)
        .unwrap_or("net.minecraft.client.main.Main");
    command_args.push(main_class.to_string());

    if let Some(legacy) = resolved
        .data
        .get("minecraftArguments")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
    {
        for part in split_legacy_arguments(legacy) {
            command_args.push(replace_placeholders(&part, &values));
        }
    } else if let Some(game_arguments) = resolved
        .data
        .get("arguments")
        .and_then(|a| a.get("game"))
        .and_then(Value::as_array)
    {
        command_args.extend(expand_arguments(game_arguments, &values));
    }

    if launch_settings
        .get("forceFullscreen")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        command_args.push("--fullscreen".into());
    }

    if let Some(server) = options.get("server") {
        if let Some(host) = server.get("host").and_then(Value::as_str) {
            if !host.is_empty() {
                command_args.push("--server".into());
                command_args.push(host.to_string());
                command_args.push("--port".into());
                command_args.push(
                    server
                        .get("port")
                        .and_then(Value::as_i64)
                        .unwrap_or(25565)
                        .to_string(),
                );
            }
        }
    }

    if launch_settings
        .get("showFullCommand")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        let quoted = command_args
            .iter()
            .map(|arg| {
                if arg.contains(' ') {
                    format!("\"{arg}\"")
                } else {
                    arg.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        emit_log(emit, &format!("Полная команда: {java_path} {quoted}"));
    }
    emit_progress(emit, "Запуск Minecraft", 0, 0);
    apply_gpu_preference(&java_path, &launch_settings);

    let mut command = tokio::process::Command::new(&java_path);
    command
        .args(&command_args)
        .current_dir(&game_dir)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .stdin(std::process::Stdio::null());
    #[cfg(windows)]
    {
        command.creation_flags(0x08000000);
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("Не удалось запустить Minecraft: {e}"))?;
    let pid = child.id().unwrap_or(0);
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    crate::runtime::register(id, child, pid);
    stats::mark_launch(id)?;
    instances::update(id, &json!({ "lastPlayed": now_iso() }))?;
    emit(json!({ "type": "status", "status": "running", "pid": pid }));
    let loader_label = match loader.as_str() {
        "fabric" => "Fabric",
        "forge" => "Forge",
        "neoforge" => "NeoForge",
        "quilt" => "Quilt",
        "horizon" => "Horizon",
        _ => "Vanilla",
    };
    crate::discord::set_presence(
        &instance_name,
        &format!("{loader_label} · {mc_version}"),
    );
    if let Some(app) = app {
        let action = launch_settings
            .get("onLaunchAction")
            .and_then(Value::as_str)
            .unwrap_or("none");
        if let Some(window) = app.get_webview_window("main") {
            match action {
                "minimize" => {
                    let _ = window.minimize();
                }
                "hide" => {
                    let _ = window.hide();
                }
                _ => {}
            }
        }
    }

    if let Some(stdout) = stdout {
        spawn_log_reader(stdout, log_file.clone(), false, emit.clone());
    }
    if let Some(stderr) = stderr {
        spawn_log_reader(stderr, log_file, true, emit.clone());
    }
    crate::runtime::monitor(id.to_string(), pid, game_dir);
    Ok(json!({ "pid": pid }))
}

pub(crate) fn spawn_log_reader<R>(reader: R, log_file: PathBuf, is_error: bool, emit: Emit)
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        use tokio::io::AsyncBufReadExt;
        let mut lines = tokio::io::BufReader::new(reader).lines();
        let mut level = "INFO".to_string();
        let mut in_throwable = false;
        while let Ok(Some(raw)) = lines.next_line().await {
            let clean = strip_ansi(&raw);
            if in_throwable {
                if clean.contains("</log4j:Throwable>") {
                    in_throwable = false;
                }
                continue;
            }
            if clean.contains("<log4j:Throwable") {
                in_throwable = !clean.contains("</log4j:Throwable>");
                continue;
            }
            if let Some(start) = clean.find("level=\"") {
                let rest = &clean[start + 7..];
                if let Some(end) = rest.find('"') {
                    level = rest[..end].to_string();
                }
                continue;
            }
            let text = if let Some(start) = clean.find("<![CDATA[") {
                let after = &clean[start + 9..];
                if let Some(end) = after.find("]]>") {
                    format!("[{}] {}", level, after[..end].trim())
                } else {
                    clean.clone()
                }
            } else if clean.trim_start().starts_with("</log4j:")
                || clean.trim_start().starts_with("<log4j:")
            {
                continue;
            } else {
                clean.clone()
            };
            let trimmed = text.trim();
            if trimmed.is_empty() {
                continue;
            }
            let prefix = if is_error { "[err] " } else { "" };
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(&log_file)
            {
                use std::io::Write;
                let _ = writeln!(file, "{prefix}{trimmed}");
            }
            emit(json!({ "type": "log", "line": trimmed }));
        }
    });
}

/// Windows picks the GPU per executable via the DirectX UserGpuPreference registry key.
#[cfg(windows)]
fn apply_gpu_preference(java_path: &str, settings: &Value) {
    let preference = settings
        .get("gpuPreference")
        .and_then(Value::as_str)
        .unwrap_or("auto");
    if preference != "dedicated" && preference != "integrated" {
        return;
    }
    let value = if preference == "dedicated" { "2;" } else { "1;" };
    let mut command = std::process::Command::new("reg");
    command.args([
        "add",
        r"HKCU\Software\Microsoft\DirectX\UserGpuPreference",
        "/v",
        java_path,
        "/t",
        "REG_SZ",
        "/d",
        value,
        "/f",
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let _ = command.output();
}

#[cfg(not(windows))]
fn apply_gpu_preference(_java_path: &str, _settings: &Value) {}

fn strip_ansi(text: &str) -> String {    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                while let Some(next) = chars.next() {
                    if next.is_ascii_alphabetic() {
                        break;
                    }
                }
                continue;
            }
        }
        out.push(c);
    }
    out
}
