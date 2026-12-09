use crate::instances;
use crate::minecraft::Emit;
use crate::paths::Paths;
use crate::util::{http, sha256_bytes};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const CATALOG_URL: &str = "https://dl.playhorizon.dev/mods/pages/index.json";
const MIRROR_FILE: &str = "https://horizonmc.info/files";
const GAME_VERSION: &str = "26.3";
const MAX_FILE: u64 = 64 * 1024 * 1024;

fn cache_slot() -> &'static Mutex<Option<(Instant, Value)>> {
    static CACHE: OnceLock<Mutex<Option<(Instant, Value)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn catalog_file() -> PathBuf {
    Paths::get().cache.join("horizon-mods-index.json")
}

pub async fn load_catalog(force: bool) -> Result<Value, String> {
    if !force {
        if let Ok(slot) = cache_slot().lock() {
            if let Some((at, data)) = slot.as_ref() {
                if at.elapsed() < Duration::from_secs(30 * 60) {
                    return Ok(data.clone());
                }
            }
        }
    }
    let fetched = async {
        let response = http()
            .get(CATALOG_URL)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !response.status().is_success() {
            return Err(format!("HTTP {}", response.status()));
        }
        let data = response.json::<Value>().await.map_err(|e| e.to_string())?;
        if !data.get("projects").map(Value::is_array).unwrap_or(false) {
            return Err("неожиданный формат каталога".into());
        }
        let _ = crate::paths::write_json(&catalog_file(), &data);
        Ok::<Value, String>(data)
    };
    match fetched.await {
        Ok(data) => {
            if let Ok(mut slot) = cache_slot().lock() {
                *slot = Some((Instant::now(), data.clone()));
            }
            Ok(data)
        }
        Err(error) => {
            let cached = crate::paths::read_json(&catalog_file());
            if cached.get("projects").map(Value::is_array).unwrap_or(false) {
                if let Ok(mut slot) = cache_slot().lock() {
                    *slot = Some((Instant::now(), cached.clone()));
                }
                return Ok(cached);
            }
            Err(format!("Не удалось получить каталог Horizon: {error}"))
        }
    }
}

fn latest_version<'a>(project: &'a Value, game_version: &str) -> Option<&'a Value> {
    let versions = project.get("versions")?.as_array()?;
    versions
        .iter()
        .find(|version| {
            version
                .get("game")
                .and_then(Value::as_str)
                .map(|game| game.is_empty() || game == game_version)
                .unwrap_or(true)
        })
        .or_else(|| versions.first())
}

fn public_project(project: &Value) -> Value {
    let version = latest_version(project, GAME_VERSION);
    let icon = project
        .get("icon")
        .and_then(Value::as_str)
        .unwrap_or("")
        .replace(
            "https://horizon-rust.github.io/horizon-mods/icons/",
            "https://dl.playhorizon.dev/mods/pages/icons/",
        );
    json!({
        "id": project.get("id").cloned().unwrap_or(Value::Null),
        "kind": project.get("kind").cloned().unwrap_or(Value::Null),
        "name": project.get("name").cloned().unwrap_or(Value::Null),
        "summary": project.get("summary").cloned().unwrap_or(json!("")),
        "authors": project.get("authors").cloned().unwrap_or(json!([])),
        "downloads": project.get("downloads").cloned().unwrap_or(json!(0)),
        "categories": project.get("categories").cloned().unwrap_or(json!([])),
        "icon": icon,
        "source": project.get("source").cloned().unwrap_or(json!("")),
        "version": version
            .and_then(|v| v.get("version"))
            .cloned()
            .unwrap_or(json!("")),
        "size": version
            .and_then(|v| v.get("file"))
            .and_then(|f| f.get("size"))
            .cloned()
            .unwrap_or(json!(0)),
        "supported": project.get("kind").and_then(Value::as_str) == Some("mod")
    })
}

fn author_links(project: &Value) -> Vec<Value> {
    let source = project.get("source").and_then(Value::as_str).unwrap_or("");
    let mut host = String::new();
    let mut source_owner = String::new();
    if let Some(rest) = source
        .strip_prefix("https://")
        .or_else(|| source.strip_prefix("http://"))
    {
        if let Some((host_part, tail)) = rest.split_once('/') {
            if host_part.eq_ignore_ascii_case("github.com")
                || host_part.eq_ignore_ascii_case("gitlab.com")
            {
                host = host_part.to_ascii_lowercase();
                source_owner = tail
                    .split(['/', '?', '#'])
                    .next()
                    .unwrap_or("")
                    .to_string();
            }
        }
    }
    let owners: Vec<String> = project
        .get("owners")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(|value| value.to_string())
                .collect()
        })
        .unwrap_or_default();
    project
        .get("authors")
        .and_then(Value::as_array)
        .map(|authors| {
            authors
                .iter()
                .filter_map(Value::as_str)
                .map(|name| {
                    let owner = owners
                        .iter()
                        .find(|owner| owner.eq_ignore_ascii_case(name))
                        .cloned()
                        .or_else(|| {
                            if owners.len() == 1 {
                                Some(owners[0].clone())
                            } else {
                                None
                            }
                        })
                        .or_else(|| {
                            if source_owner.is_empty() {
                                None
                            } else {
                                Some(source_owner.clone())
                            }
                        })
                        .or_else(|| {
                            if !name.contains(' ') && !host.is_empty() {
                                Some(name.to_string())
                            } else {
                                None
                            }
                        });
                    let Some(owner) = owner else {
                        return json!({ "name": name, "url": "" });
                    };
                    if owner.eq_ignore_ascii_case("horizon-rust") {
                        return json!({
                            "name": name,
                            "url": "https://gitlab.com/horizon-rust"
                        });
                    }
                    json!({
                        "name": name,
                        "url": format!(
                            "https://{}/{}",
                            if host.is_empty() { "github.com" } else { &host },
                            crate::content::urlencoding(&owner)
                        )
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn detail_project(project: &Value) -> Value {
    let mut base = public_project(project);
    let screenshots: Vec<String> = project
        .get("screenshots")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(|url| {
                    url.replace(
                        "https://horizon-rust.github.io/horizon-mods/screenshots/",
                        "https://dl.playhorizon.dev/mods/screenshots/",
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let versions: Vec<Value> = project
        .get("versions")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|version| {
                    json!({
                        "version": version.get("version").cloned().unwrap_or(json!("")),
                        "published": version.get("published").cloned().unwrap_or(json!("")),
                        "changelog": version.get("changelog").cloned().unwrap_or(json!("")),
                        "game": version.get("game").cloned().unwrap_or(json!("")),
                        "api": version.get("api").cloned().unwrap_or(json!("")),
                        "size": version.get("file").and_then(|f| f.get("size")).cloned().unwrap_or(json!(0)),
                        "sha256": version.get("file").and_then(|f| f.get("sha256")).cloned().unwrap_or(json!(""))
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    if let Some(map) = base.as_object_mut() {
        map.insert(
            "description".into(),
            project.get("description").cloned().unwrap_or(json!("")),
        );
        map.insert(
            "license".into(),
            project.get("license").cloned().unwrap_or(json!("")),
        );
        map.insert(
            "owners".into(),
            project.get("owners").cloned().unwrap_or(json!([])),
        );
        map.insert("tags".into(), project.get("tags").cloned().unwrap_or(json!([])));
        map.insert("screenshots".into(), json!(screenshots));
        map.insert("versions".into(), json!(versions));
        map.insert("authorLinks".into(), json!(author_links(project)));
    }
    base
}

pub async fn search(params: &Value) -> Result<Value, String> {
    let catalog = load_catalog(false).await?;
    let query = params
        .get("query")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_lowercase();
    let category = params
        .get("category")
        .and_then(Value::as_str)
        .unwrap_or("");
    let kind = params.get("kind").and_then(Value::as_str).unwrap_or("all");
    let offset = params
        .get("offset")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0) as usize;
    let limit = params
        .get("limit")
        .and_then(Value::as_i64)
        .unwrap_or(40)
        .clamp(1, 200) as usize;
    let mut categories = std::collections::BTreeSet::new();
    let mut items: Vec<Value> = Vec::new();
    for project in catalog
        .get("projects")
        .and_then(Value::as_array)
        .map(|items| items.as_slice())
        .unwrap_or_default()
    {
        let project_kind = project.get("kind").and_then(Value::as_str).unwrap_or("");
        if !matches!(project_kind, "mod" | "native-mod") {
            continue;
        }
        if latest_version(project, GAME_VERSION).is_none() {
            continue;
        }
        if kind == "supported" && project_kind != "mod" {
            continue;
        }
        if kind == "native" && project_kind != "native-mod" {
            continue;
        }
        if let Some(list) = project.get("categories").and_then(Value::as_array) {
            for category_value in list {
                if let Some(value) = category_value.as_str() {
                    categories.insert(value.to_string());
                }
            }
        }
        if !category.is_empty()
            && !project
                .get("categories")
                .and_then(Value::as_array)
                .map(|list| list.iter().any(|value| value.as_str() == Some(category)))
                .unwrap_or(false)
        {
            continue;
        }
        if !query.is_empty() {
            let mut haystack = String::new();
            for key in ["name", "summary"] {
                if let Some(value) = project.get(key).and_then(Value::as_str) {
                    haystack.push_str(value);
                    haystack.push(' ');
                }
            }
            for key in ["authors", "categories"] {
                if let Some(list) = project.get(key).and_then(Value::as_array) {
                    for value in list {
                        if let Some(value) = value.as_str() {
                            haystack.push_str(value);
                            haystack.push(' ');
                        }
                    }
                }
            }
            if !haystack.to_lowercase().contains(&query) {
                continue;
            }
        }
        items.push(public_project(project));
    }
    items.sort_by(|a, b| {
        b.get("downloads")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .cmp(&a.get("downloads").and_then(Value::as_i64).unwrap_or(0))
    });
    let total = items.len();
    let page: Vec<Value> = items.into_iter().skip(offset).take(limit).collect();
    Ok(json!({
        "total": total,
        "offset": offset,
        "items": page,
        "categories": categories.into_iter().collect::<Vec<_>>()
    }))
}

pub async fn project(project_id: &str) -> Result<Value, String> {
    let catalog = load_catalog(false).await?;
    let found = catalog
        .get("projects")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|project| project.get("id").and_then(Value::as_str) == Some(project_id))
        })
        .ok_or("Мода нет в каталоге Horizon")?;
    Ok(detail_project(found))
}

fn mods_txt(dir: &Path) -> PathBuf {
    dir.join("horizon-mods.txt")
}

fn read_lines(file: &Path) -> Vec<String> {
    std::fs::read_to_string(file)
        .map(|text| text.lines().map(|line| line.to_string()).collect())
        .unwrap_or_default()
}

fn write_lines(file: &Path, lines: &[String]) -> Result<(), String> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut text = lines.join("\n");
    text.push('\n');
    std::fs::write(file, text).map_err(|e| e.to_string())
}

fn is_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn is_enabled(dir: &Path, id: &str) -> bool {
    let key = format!("mod.{id}:");
    read_lines(&mods_txt(dir))
        .iter()
        .rev()
        .find(|line| line.starts_with(&key))
        .map(|line| line[key.len()..].trim() == "true")
        .unwrap_or(false)
}

fn set_enabled(dir: &Path, id: &str, enabled: bool) -> Result<(), String> {
    if !is_id(id) {
        return Err("Недопустимый id мода Horizon".into());
    }
    let key = format!("mod.{id}:");
    let mut lines: Vec<String> = read_lines(&mods_txt(dir))
        .into_iter()
        .filter(|line| !line.starts_with(&key))
        .collect();
    lines.push(format!("{key}{}", if enabled { "true" } else { "false" }));
    write_lines(&mods_txt(dir), &lines)
}

fn parse_toml(text: &str) -> Value {
    let mut root = serde_json::Map::new();
    let mut section = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_string();
            root.entry(section.clone())
                .or_insert_with(|| json!({}));
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        let value = if value.starts_with('"') && value.ends_with('"') && value.len() >= 2 {
            Value::String(value[1..value.len() - 1].to_string())
        } else {
            Value::String(value.to_string())
        };
        if section.is_empty() {
            root.insert(key.to_string(), value);
        } else if let Some(Value::Object(map)) = root.get_mut(&section) {
            map.insert(key.to_string(), value);
        }
    }
    Value::Object(root)
}

fn read_manifest(file: &Path) -> Option<Value> {
    let file_handle = std::fs::File::open(file).ok()?;
    let mut zip = zip::ZipArchive::new(file_handle).ok()?;
    let mut entry = zip.by_name("horizon-mod.toml").ok()?;
    if entry.size() > 256 * 1024 {
        return None;
    }
    let mut text = String::new();
    use std::io::Read;
    entry.read_to_string(&mut text).ok()?;
    let toml = parse_toml(&text);
    let module = toml.get("mod").cloned().unwrap_or(toml.clone());
    let id = module.get("id").and_then(Value::as_str).unwrap_or("");
    if !is_id(id) {
        return None;
    }
    Some(json!({
        "id": id,
        "name": module.get("name").and_then(Value::as_str).unwrap_or(id),
        "version": module.get("version").and_then(Value::as_str).unwrap_or(""),
        "native": toml.get("native").map(Value::is_object).unwrap_or(false),
        "wasm": toml.get("wasm").map(Value::is_object).unwrap_or(false)
    }))
}

pub fn list(instance_id: &str) -> Result<Vec<Value>, String> {
    if instances::get(instance_id).is_none() {
        return Err("Сборка не найдена".into());
    }
    let dir = Paths::get().instance_dir(instance_id);
    let mods_dir = dir.join("horizon-mods");
    let Ok(entries) = std::fs::read_dir(&mods_dir) else {
        return Ok(Vec::new());
    };
    let mut items: Vec<Value> = Vec::new();
    for entry in entries.flatten() {
        let filename = entry.file_name().to_string_lossy().to_string();
        if !filename.to_ascii_lowercase().ends_with(".hmod") {
            continue;
        }
        let file = entry.path();
        let Some(manifest) = read_manifest(&file) else {
            continue;
        };
        let meta = match entry.metadata() {
            Ok(meta) => meta,
            Err(_) => continue,
        };
        let id = manifest.get("id").and_then(Value::as_str).unwrap_or("");
        items.push(json!({
            "filename": filename,
            "id": id,
            "name": manifest.get("name").cloned().unwrap_or(Value::Null),
            "version": manifest.get("version").cloned().unwrap_or(Value::Null),
            "native": manifest.get("native").cloned().unwrap_or(json!(false)),
            "wasm": manifest.get("wasm").cloned().unwrap_or(json!(false)),
            "enabled": is_enabled(&dir, id),
            "size": meta.len(),
            "installedAt": meta
                .modified()
                .ok()
                .map(|time| chrono::DateTime::<chrono::Local>::from(time)
                    .to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
                .unwrap_or_default()
        }));
    }
    items.sort_by(|a, b| {
        a.get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .cmp(b.get("name").and_then(Value::as_str).unwrap_or(""))
    });
    Ok(items)
}

pub fn set_enabled_command(instance_id: &str, filename: &str, enabled: bool) -> Result<Vec<Value>, String> {
    let safe = Path::new(filename)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let installed = list(instance_id)?;
    let item = installed
        .iter()
        .find(|item| item.get("filename").and_then(Value::as_str) == Some(safe.as_str()))
        .ok_or("Мод не найден в этой сборке")?;
    let id = item
        .get("id")
        .and_then(Value::as_str)
        .ok_or("У мода нет id")?;
    set_enabled(&Paths::get().instance_dir(instance_id), id, enabled)?;
    list(instance_id)
}

pub fn remove(instance_id: &str, filename: &str) -> Result<Vec<Value>, String> {
    let safe = Path::new(filename)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let dir = Paths::get().instance_dir(instance_id);
    let installed = list(instance_id)?;
    let item = installed
        .iter()
        .find(|item| item.get("filename").and_then(Value::as_str) == Some(safe.as_str()))
        .ok_or("Мод не найден в этой сборке")?;
    let _ = std::fs::remove_file(dir.join("horizon-mods").join(&safe));
    if let Some(id) = item.get("id").and_then(Value::as_str) {
        let key = format!("mod.{id}:");
        let lines: Vec<String> = read_lines(&mods_txt(&dir))
            .into_iter()
            .filter(|line| !line.starts_with(&key))
            .collect();
        write_lines(&mods_txt(&dir), &lines)?;
    }
    list(instance_id)
}

async fn download_checked(
    urls: &[String],
    dest: &Path,
    sha256: &str,
    emit: &Emit,
) -> Result<(), String> {
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;
    let mut last_error = String::new();
    for url in urls {
        let attempt = async {
            let response = http()
                .get(url)
                .send()
                .await
                .map_err(|e| e.to_string())?;
            if !response.status().is_success() {
                return Err(format!("HTTP {}", response.status()));
            }
            let total = response.content_length().unwrap_or(0);
            if total > MAX_FILE {
                return Err("файл больше 64 МБ".into());
            }
            let mut file = tokio::fs::File::create(dest)
                .await
                .map_err(|e| e.to_string())?;
            let mut received: u64 = 0;
            let mut last = Instant::now();
            let mut stream = response.bytes_stream();
            let mut bytes = Vec::new();
            while let Some(chunk) = stream.next().await {
                let chunk = chunk.map_err(|e| e.to_string())?;
                received += chunk.len() as u64;
                if received > MAX_FILE {
                    return Err("файл больше 64 МБ".into());
                }
                bytes.extend_from_slice(&chunk);
                file.write_all(&chunk).await.map_err(|e| e.to_string())?;
                if last.elapsed() >= Duration::from_millis(200) {
                    last = Instant::now();
                    emit(json!({
                        "type": "progress", "stage": "Скачивание мода",
                        "progress": received, "total": total
                    }));
                }
            }
            file.flush().await.map_err(|e| e.to_string())?;
            if sha256_bytes(&bytes) != sha256 {
                return Err("контрольная сумма не совпала".into());
            }
            Ok(())
        }
        .await;
        match attempt {
            Ok(()) => return Ok(()),
            Err(error) => last_error = error,
        }
    }
    Err(format!(
        "Скачивание мода не удалось: {}",
        if last_error.is_empty() {
            "нет доступных зеркал".into()
        } else {
            last_error
        }
    ))
}

pub async fn install(instance_id: &str, project_id: &str, emit: &Emit) -> Result<Value, String> {
    if instances::get(instance_id).is_none() {
        return Err("Сборка не найдена".into());
    }
    let catalog = load_catalog(false).await?;
    let project = catalog
        .get("projects")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|project| project.get("id").and_then(Value::as_str) == Some(project_id))
        })
        .ok_or("Мода нет в каталоге Horizon")?
        .clone();
    if project.get("kind").and_then(Value::as_str) != Some("mod") {
        let name = project.get("name").and_then(Value::as_str).unwrap_or(project_id);
        return Err(format!(
            "{name}: нативный мод требует компиляции в Horizon Launcher. Установка нативных модов в CINDER LAUNCHER пока не поддерживается."
        ));
    }
    let version = latest_version(&project, GAME_VERSION)
        .ok_or("Нет версии мода для Minecraft 26.3")?
        .clone();
    let file = version
        .get("file")
        .cloned()
        .ok_or("У версии нет файла")?;
    if !is_id(project_id) {
        return Err("Недопустимый id мода".into());
    }
    let sha256 = file
        .get("sha256")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    if sha256.len() != 64 || !sha256.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("В каталоге нет контрольной суммы мода".into());
    }
    let size = file.get("size").and_then(Value::as_u64).unwrap_or(0);
    if size > MAX_FILE {
        return Err("Файл мода больше 64 МБ".into());
    }
    let version_tag = version.get("version").and_then(Value::as_str).unwrap_or("");
    let file_name = file.get("name").and_then(Value::as_str).unwrap_or("mod.hmod");
    let dir = Paths::get().instance_dir(instance_id);
    let mods_dir = dir.join("horizon-mods");
    std::fs::create_dir_all(&mods_dir).map_err(|e| e.to_string())?;
    let dest = mods_dir.join(format!("{project_id}.hmod"));
    let tmp = mods_dir.join(format!("{project_id}.hmod.part"));
    let cdn = format!(
        "https://dl.playhorizon.dev/mods/releases/{}-{}/{}",
        project_id,
        crate::content::urlencoding(version_tag),
        crate::content::urlencoding(file_name)
    );
    let mirror = format!(
        "{MIRROR_FILE}/{project_id}/{}/",
        crate::content::urlencoding(version_tag)
    );
    let mut urls = vec![cdn, mirror];
    if let Some(url) = file
        .get("url")
        .and_then(Value::as_str)
        .filter(|url| url.starts_with("https://"))
    {
        urls.push(url.to_string());
    }
    let name = project.get("name").and_then(Value::as_str).unwrap_or(project_id);
    emit(json!({
        "type": "progress", "stage": format!("Скачивание {name}"),
        "progress": 0, "total": 0
    }));
    download_checked(&urls, &tmp, &sha256, emit).await?;
    let manifest = read_manifest(&tmp)
        .ok_or("Скачанный файл не похож на мод Horizon")?;
    if manifest.get("native").and_then(Value::as_bool).unwrap_or(false) {
        let _ = std::fs::remove_file(&tmp);
        return Err("Это нативный мод Horizon: нужна компиляция, установка пока не поддерживается".into());
    }
    if manifest.get("id").and_then(Value::as_str) != Some(project_id) {
        let _ = std::fs::remove_file(&tmp);
        return Err("Манифест мода не совпал с каталогом".into());
    }
    std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
    set_enabled(&dir, project_id, true)?;
    emit(json!({ "type": "progress", "stage": "Готово", "progress": 1, "total": 1 }));
    let item = list(instance_id)?
        .into_iter()
        .find(|item| item.get("id").and_then(Value::as_str) == Some(project_id));
    Ok(json!({ "item": item, "project": public_project(&project) }))
}
