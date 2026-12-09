use crate::instances;
use crate::minecraft::{self, Emit};
use crate::paths::Paths;
use crate::settings;
use crate::util::{http, now_iso};
use futures_util::StreamExt;
use serde_json::{json, Value};
use sha2::Digest as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;

const API: &str = "https://api.modrinth.com/v2";
const TYPES: [&str; 4] = ["modpack", "mod", "resourcepack", "shader"];
const SORTS: [&str; 5] = ["relevance", "downloads", "follows", "newest", "updated"];
const MAX_FILE: u64 = 150 * 1024 * 1024;

fn user_agent() -> String {
    format!("CinderLauncher/{}", env!("CARGO_PKG_VERSION"))
}

pub async fn get_json(url: &str) -> Result<Value, String> {
    let response = http()
        .get(url)
        .header("User-Agent", user_agent())
        .send()
        .await
        .map_err(|e| format!("{url}: {e}"))?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        let short: String = text.chars().take(200).collect();
        return Err(format!("Modrinth: HTTP {} {short}", status.as_u16()));
    }
    serde_json::from_str(&text).map_err(|e| format!("Modrinth: {e}"))
}

fn facets_for(params: &Value) -> String {
    let kind = params
        .get("type")
        .and_then(Value::as_str)
        .filter(|value| TYPES.contains(value))
        .unwrap_or("mod");
    let mut facets: Vec<Vec<String>> = vec![vec![format!("project_type:{kind}")]];
    if let Some(version) = params.get("gameVersion").and_then(Value::as_str) {
        if !version.is_empty() {
            facets.push(vec![format!("versions:{version}")]);
        }
    }
    if let Some(loader) = params.get("loader").and_then(Value::as_str) {
        if !loader.is_empty() && (kind == "mod" || kind == "modpack") {
            facets.push(vec![format!("categories:{loader}")]);
        }
    }
    match params.get("environment").and_then(Value::as_str) {
        Some("client") => facets.push(vec!["client_side:required".into()]),
        Some("server") => facets.push(vec!["server_side:required".into()]),
        _ => {}
    }
    if let Some(category) = params.get("category").and_then(Value::as_str) {
        if !category.is_empty() {
            facets.push(vec![format!("categories:{category}")]);
        }
    }
    serde_json::to_string(&facets).unwrap_or_else(|_| "[]".into())
}

pub async fn search(params: &Value) -> Result<Value, String> {
    let kind = params
        .get("type")
        .and_then(Value::as_str)
        .filter(|value| TYPES.contains(value))
        .unwrap_or("mod");
    let limit = params
        .get("limit")
        .and_then(Value::as_i64)
        .unwrap_or(24)
        .clamp(1, 50);
    let offset = params
        .get("offset")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0);
    let query = params
        .get("query")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let sort = params
        .get("sort")
        .and_then(Value::as_str)
        .filter(|value| SORTS.contains(value))
        .unwrap_or("relevance");
    let index = if sort == "relevance" && query.is_empty() {
        "downloads"
    } else {
        sort
    };
    let facets = facets_for(params);
    let url = reqwest::Url::parse_with_params(
        &format!("{API}/search"),
        &[
            ("query", query.as_str()),
            ("facets", facets.as_str()),
            ("index", index),
            ("offset", &offset.to_string()),
            ("limit", &limit.to_string()),
        ],
    )
    .map_err(|e| e.to_string())?;
    let result = get_json(url.as_str()).await?;
    let items: Vec<Value> = result
        .get("hits")
        .and_then(Value::as_array)
        .map(|hits| {
            hits.iter()
                .map(|hit| {
                    let author = hit
                        .get("author")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let author_url = if author.is_empty() {
                        String::new()
                    } else {
                        format!(
                            "https://modrinth.com/user/{}",
                            urlencoding(author)
                        )
                    };
                    let cover = hit
                        .get("featured_gallery")
                        .and_then(Value::as_str)
                        .filter(|value| !value.is_empty())
                        .map(|value| value.to_string())
                        .or_else(|| {
                            hit.get("gallery")
                                .and_then(Value::as_array)
                                .and_then(|items| items.first())
                                .and_then(Value::as_str)
                                .map(|value| value.to_string())
                        })
                        .or_else(|| {
                            hit.get("icon_url")
                                .and_then(Value::as_str)
                                .map(|value| value.to_string())
                        })
                        .unwrap_or_default();
                    json!({
                        "id": hit.get("project_id").cloned().unwrap_or(Value::Null),
                        "slug": hit.get("slug").cloned().unwrap_or(Value::Null),
                        "type": kind,
                        "title": hit.get("title").cloned().unwrap_or(Value::Null),
                        "author": author,
                        "authorUrl": author_url,
                        "description": hit.get("description").cloned().unwrap_or(Value::Null),
                        "categories": hit.get("categories").cloned().unwrap_or(json!([])),
                        "downloads": hit.get("downloads").cloned().unwrap_or(json!(0)),
                        "follows": hit.get("follows").cloned().unwrap_or(json!(0)),
                        "versions": hit.get("versions").cloned().unwrap_or(json!([])),
                        "latestVersion": hit.get("latest_version").cloned().unwrap_or(Value::Null),
                        "updated": hit.get("date_modified").cloned().unwrap_or(Value::Null),
                        "icon": hit.get("icon_url").cloned().unwrap_or(Value::Null),
                        "cover": cover,
                        "clientSide": hit.get("client_side").cloned().unwrap_or(Value::Null),
                        "serverSide": hit.get("server_side").cloned().unwrap_or(Value::Null)
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({
        "total": result.get("total_hits").cloned().unwrap_or(json!(0)),
        "offset": offset,
        "items": items
    }))
}

pub async fn categories(kind: &str) -> Result<Value, String> {
    let url = format!("{API}/tag/category");
    let data = get_json(&url).await?;
    let items: Vec<Value> = data
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter(|item| item.get("project_type").and_then(Value::as_str) == Some(kind))
                .map(|item| {
                    json!({
                        "name": item.get("name").cloned().unwrap_or(Value::Null),
                        "icon": item.get("icon").cloned().unwrap_or(Value::Null)
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Value::Array(items))
}

async fn project_versions(project_id: &str, loader: &str, game_version: &str) -> Vec<Value> {
    let mut url = format!("{API}/project/{project_id}/version");
    let mut params: Vec<(String, String)> = Vec::new();
    if !loader.is_empty() {
        params.push((
            "loaders".into(),
            serde_json::to_string(&[loader]).unwrap_or_else(|_| "[]".into()),
        ));
    }
    if !game_version.is_empty() {
        params.push((
            "game_versions".into(),
            serde_json::to_string(&[game_version]).unwrap_or_else(|_| "[]".into()),
        ));
    }
    if !params.is_empty() {
        let query: Vec<(&str, &str)> = params
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        if let Ok(parsed) = reqwest::Url::parse_with_params(&url, &query) {
            url = parsed.to_string();
        }
    }
    match get_json(&url).await {
        Ok(Value::Array(items)) => items,
        _ => Vec::new(),
    }
}

pub async fn project(project_id: &str, options: &Value) -> Result<Value, String> {
    let data = get_json(&format!("{API}/project/{project_id}")).await?;
    let loader = options.get("loader").and_then(Value::as_str).unwrap_or("");
    let game_version = options
        .get("gameVersion")
        .and_then(Value::as_str)
        .unwrap_or("");
    let members_url = format!("{API}/project/{project_id}/members");
    let (versions_result, members_result) = tokio::join!(
        project_versions(project_id, loader, game_version),
        get_json(&members_url)
    );
    let mut versions = versions_result;
    if versions.is_empty() {
        versions = project_versions(project_id, "", "").await;
    }
    let members = members_result.unwrap_or(json!([]));
    let team: Vec<Value> = members
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter(|member| member.get("accepted").and_then(Value::as_bool) != Some(false))
                .filter_map(|member| {
                    let user = member.get("user")?;
                    let name = user
                        .get("username")
                        .and_then(Value::as_str)
                        .or_else(|| user.get("name").and_then(Value::as_str))
                        .unwrap_or("");
                    Some(json!({
                        "name": name,
                        "avatar": user.get("avatar_url").cloned().unwrap_or(Value::Null),
                        "role": member.get("role").cloned().unwrap_or(Value::Null),
                        "url": if name.is_empty() {
                            String::new()
                        } else {
                            format!("https://modrinth.com/user/{}", urlencoding(name))
                        }
                    }))
                })
                .collect()
        })
        .unwrap_or_default();

    let gallery: Vec<Value> = data
        .get("gallery")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|item| {
                    json!({
                        "url": item.get("url").cloned().unwrap_or(Value::Null),
                        "featured": item.get("featured").cloned().unwrap_or(json!(false)),
                        "title": item.get("title").cloned().unwrap_or(Value::Null),
                        "description": item.get("description").cloned().unwrap_or(Value::Null)
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let version_values: Vec<Value> = versions
        .iter()
        .map(|version| {
            let files: Vec<Value> = version
                .get("files")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .map(|file| {
                            json!({
                                "filename": file.get("filename").cloned().unwrap_or(Value::Null),
                                "url": file.get("url").cloned().unwrap_or(Value::Null),
                                "size": file.get("size").cloned().unwrap_or(json!(0)),
                                "primary": file.get("primary").cloned().unwrap_or(json!(false)),
                                "hashes": file.get("hashes").cloned().unwrap_or(json!({}))
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            json!({
                "id": version.get("id").cloned().unwrap_or(Value::Null),
                "name": version.get("name").cloned().unwrap_or(Value::Null),
                "number": version.get("version_number").cloned().unwrap_or(Value::Null),
                "type": version.get("version_type").cloned().unwrap_or(Value::Null),
                "published": version.get("date_published").cloned().unwrap_or(Value::Null),
                "gameVersions": version.get("game_versions").cloned().unwrap_or(json!([])),
                "loaders": version.get("loaders").cloned().unwrap_or(json!([])),
                "files": files
            })
        })
        .collect();

    Ok(json!({
        "id": data.get("id").cloned().unwrap_or(Value::Null),
        "slug": data.get("slug").cloned().unwrap_or(Value::Null),
        "title": data.get("title").cloned().unwrap_or(Value::Null),
        "description": data.get("description").cloned().unwrap_or(Value::Null),
        "body": data.get("body").cloned().unwrap_or(json!("")),
        "projectType": data.get("project_type").cloned().unwrap_or(Value::Null),
        "icon": data.get("icon_url").cloned().unwrap_or(Value::Null),
        "gallery": gallery,
        "categories": data.get("categories").cloned().unwrap_or(json!([])),
        "loaders": data.get("loaders").cloned().unwrap_or(json!([])),
        "gameVersions": data.get("game_versions").cloned().unwrap_or(json!([])),
        "downloads": data.get("downloads").cloned().unwrap_or(json!(0)),
        "followers": data.get("followers").cloned().unwrap_or(json!(0)),
        "clientSide": data.get("client_side").cloned().unwrap_or(Value::Null),
        "serverSide": data.get("server_side").cloned().unwrap_or(Value::Null),
        "license": data.get("license").cloned().unwrap_or(Value::Null),
        "sourceUrl": data.get("source_url").cloned().unwrap_or(json!("")),
        "issuesUrl": data.get("issues_url").cloned().unwrap_or(json!("")),
        "wikiUrl": data.get("wiki_url").cloned().unwrap_or(json!("")),
        "discordUrl": data.get("discord_url").cloned().unwrap_or(json!("")),
        "published": data.get("published").cloned().unwrap_or(Value::Null),
        "updated": data.get("updated").cloned().unwrap_or(Value::Null),
        "team": team,
        "versions": version_values
    }))
}

pub fn urlencoding(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub async fn download_checked(
    url: &str,
    dest: &Path,
    hashes: &Value,
    emit: &Emit,
    stage: &str,
) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let response = http()
        .get(url)
        .header("User-Agent", user_agent())
        .send()
        .await
        .map_err(|e| format!("Скачивание не удалось: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("Скачивание не удалось (HTTP {})", response.status()));
    }
    let total = response.content_length().unwrap_or(0);
    if total > MAX_FILE {
        return Err("Файл больше 150 МБ".into());
    }
    let mut file = tokio::fs::File::create(dest)
        .await
        .map_err(|e| e.to_string())?;
    let mut sha512 = sha2::Sha512::new();
    let mut sha1 = sha1::Sha1::new();
    let mut received: u64 = 0;
    let mut last = Instant::now();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        sha512.update(&chunk);
        sha1.update(&chunk);
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        received += chunk.len() as u64;
        if received > MAX_FILE {
            drop(file);
            let _ = tokio::fs::remove_file(dest).await;
            return Err("Файл больше 150 МБ".into());
        }
        if last.elapsed() >= Duration::from_millis(250) {
            last = Instant::now();
            emit(json!({
                "type": "progress", "stage": stage,
                "progress": received, "total": total
            }));
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    let digest512 = hex(&sha512.finalize());
    let digest1 = hex(&sha1.finalize());
    if let Some(expected) = hashes.get("sha512").and_then(Value::as_str) {
        if !expected.is_empty() && expected != digest512 {
            let _ = tokio::fs::remove_file(dest).await;
            return Err("SHA-512 файла не совпал".into());
        }
    } else if let Some(expected) = hashes.get("sha1").and_then(Value::as_str) {
        if !expected.is_empty() && expected != digest1 {
            let _ = tokio::fs::remove_file(dest).await;
            return Err("SHA-1 файла не совпал".into());
        }
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn pick_version<'a>(project: &'a Value, requested: Option<&str>, instance: &Value) -> Option<&'a Value> {
    let versions = project.get("versions")?.as_array()?;
    if let Some(requested) = requested {
        if let Some(exact) = versions
            .iter()
            .find(|version| version.get("id").and_then(Value::as_str) == Some(requested))
        {
            return Some(exact);
        }
    }
    let loader = instance
        .get("loader")
        .and_then(Value::as_str)
        .filter(|value| *value != "vanilla");
    let mc = instance
        .get("mcVersion")
        .and_then(Value::as_str)
        .unwrap_or("");
    let has_game = |version: &&Value| {
        version
            .get("gameVersions")
            .and_then(Value::as_array)
            .map(|items| items.iter().any(|item| item.as_str() == Some(mc)))
            .unwrap_or(false)
    };
    let has_loader = |version: &&Value| match loader {
        Some(loader) => version
            .get("loaders")
            .and_then(Value::as_array)
            .map(|items| items.iter().any(|item| item.as_str() == Some(loader)))
            .unwrap_or(false),
        None => true,
    };
    versions
        .iter()
        .find(|version| {
            version.get("type").and_then(Value::as_str) == Some("release")
                && has_game(version)
                && has_loader(version)
        })
        .or_else(|| versions.iter().find(has_game))
        .or_else(|| {
            versions
                .iter()
                .find(|version| version.get("type").and_then(Value::as_str) == Some("release"))
        })
        .or_else(|| versions.first())
}

fn primary_file(version: &Value) -> Option<&Value> {
    let files = version.get("files")?.as_array()?;
    files
        .iter()
        .find(|file| file.get("primary").and_then(Value::as_bool) == Some(true))
        .or_else(|| files.first())
}

fn mods_index_path(instance_id: &str) -> PathBuf {
    Paths::get()
        .instance_dir(instance_id)
        .join("mods")
        .join(".rust-mods.json")
}

pub fn read_mods_index(instance_id: &str) -> Value {
    let data = crate::paths::read_json(&mods_index_path(instance_id));
    if data.is_object() {
        data
    } else {
        json!({})
    }
}

pub fn write_mods_index(instance_id: &str, index: &Value) -> Result<(), String> {
    crate::paths::write_json(&mods_index_path(instance_id), index)
}

async fn update_mods_metadata(
    instance_id: &str,
    project: &Value,
    version: &Value,
    filename: &str,
) -> Result<(), String> {
    let mut index = read_mods_index(instance_id);
    if let Some(map) = index.as_object_mut() {
        map.insert(
            filename.to_string(),
            json!({
                "projectId": project.get("id").cloned().unwrap_or(Value::Null),
                "title": project.get("title").cloned().unwrap_or(Value::Null),
                "version": version.get("number").cloned().unwrap_or(Value::Null),
                "icon": project.get("icon").cloned().unwrap_or(Value::Null),
                "installedAt": now_iso()
            }),
        );
    }
    write_mods_index(instance_id, &index)
}

pub async fn install(
    instance_id: &str,
    project_id: &str,
    version_id: Option<&str>,
    emit: &Emit,
) -> Result<Value, String> {
    let instance = instances::get(instance_id).ok_or("Сборка не найдена")?;
    let project = project(project_id, &json!({})).await?;
    let project_type = project
        .get("projectType")
        .and_then(Value::as_str)
        .unwrap_or("");
    if !TYPES.contains(&project_type) {
        return Err("Этот тип контента не поддерживается".into());
    }
    if project_type == "modpack" {
        return Err("Импорт модпаков идёт через отдельную команду".into());
    }
    let version = pick_version(&project, version_id, &instance)
        .ok_or("Нет подходящей версии")?
        .clone();
    let file = primary_file(&version).ok_or("У версии нет файлов")?.clone();
    let folder = match project_type {
        "mod" => "mods",
        "resourcepack" => "resourcepacks",
        "shader" => "shaderpacks",
        _ => return Err("Неизвестная папка установки".into()),
    };
    let filename = file
        .get("filename")
        .and_then(Value::as_str)
        .ok_or("Нет имени файла")?;
    let base = Path::new(filename)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .ok_or("Некорректное имя файла")?;
    let dest = Paths::get()
        .instance_dir(instance_id)
        .join(folder)
        .join(&base);
    let title = project
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("контент");
    let stage = format!("Скачивание {title}");
    emit(json!({ "type": "progress", "stage": stage, "progress": 0, "total": 0 }));
    let url = file
        .get("url")
        .and_then(Value::as_str)
        .ok_or("Нет ссылки на файл")?;
    let hashes = file.get("hashes").cloned().unwrap_or(json!({}));
    download_checked(url, &dest, &hashes, emit, &stage).await?;

    if project_type == "mod" {
        let mut index = read_mods_index(instance_id);
        let project_value = project.get("id").cloned().unwrap_or(Value::Null);
        if let Some(map) = index.as_object_mut() {
            let stale: Vec<String> = map
                .iter()
                .filter(|(name, meta)| {
                    meta.get("projectId") == Some(&project_value) && name.as_str() != base
                })
                .map(|(name, _)| name.clone())
                .collect();
            for name in stale {
                let _ = std::fs::remove_file(
                    Paths::get().instance_dir(instance_id).join("mods").join(&name),
                );
                map.remove(&name);
            }
        }
        write_mods_index(instance_id, &index)?;
        update_mods_metadata(instance_id, &project, &version, &base).await?;
    }
    emit(json!({ "type": "progress", "stage": "Готово", "progress": 1, "total": 1 }));
    Ok(json!({
        "filename": base,
        "path": dest.to_string_lossy(),
        "title": title,
        "version": version.get("number").cloned().unwrap_or(Value::Null),
        "folder": folder
    }))
}

fn safe_relative(rel: &str) -> Result<String, String> {
    let normalized = rel.replace('\\', "/");
    if normalized.is_empty()
        || normalized.starts_with('/')
        || normalized.split('/').any(|part| part == "..")
        || normalized.contains(':')
    {
        return Err("Небезопасный путь в модпаке".into());
    }
    Ok(normalized)
}

pub async fn install_modpack(
    project_id: &str,
    version_id: Option<&str>,
    emit: &Emit,
) -> Result<Value, String> {
    let project = project(project_id, &json!({})).await?;
    if project.get("projectType").and_then(Value::as_str) != Some("modpack") {
        return Err("Это не модпак".into());
    }
    let version = match version_id {
        Some(requested) => project
            .get("versions")
            .and_then(Value::as_array)
            .and_then(|items| {
                items
                    .iter()
                    .find(|version| version.get("id").and_then(Value::as_str) == Some(requested))
            })
            .cloned(),
        None => project
            .get("versions")
            .and_then(Value::as_array)
            .and_then(|items| items.first())
            .cloned(),
    }
    .ok_or("У модпака нет версий")?;
    let file = primary_file(&version).ok_or("У версии модпака нет файла")?.clone();
    let tmp_dir = Paths::get().cache.join("modpacks");
    std::fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;
    let filename = file
        .get("filename")
        .and_then(Value::as_str)
        .unwrap_or("pack.mrpack")
        .to_string();
    let archive = tmp_dir.join(format!(
        "{}-{}",
        chrono::Utc::now().timestamp_millis(),
        Path::new(&filename)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "pack.mrpack".into())
    ));
    let title = project
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("модпак");
    let stage = format!("Скачивание {title}");
    emit(json!({ "type": "progress", "stage": stage, "progress": 0, "total": 0 }));
    download_checked(
        file.get("url").and_then(Value::as_str).ok_or("Нет ссылки на файл")?,
        &archive,
        file.get("hashes").unwrap_or(&json!({})),
        emit,
        &stage,
    )
    .await?;

    let index_bytes = crate::util::read_zip_entry(&archive, "modrinth.index.json")
        .map_err(|_| "В файле нет modrinth.index.json".to_string())?;
    let index: Value = serde_json::from_slice(&index_bytes).map_err(|e| e.to_string())?;
    let dependencies = index.get("dependencies").cloned().unwrap_or(json!({}));
    let mc_version = dependencies
        .get("minecraft")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if mc_version.is_empty() {
        return Err("В модпаке не указана версия Minecraft".into());
    }
    let loader_pairs = [
        ("fabric-loader", "fabric"),
        ("forge", "forge"),
        ("neoforge", "neoforge"),
        ("quilt-loader", "quilt"),
    ];
    let mut loader = "vanilla".to_string();
    let mut loader_version: Option<String> = None;
    for (key, name) in loader_pairs {
        if let Some(value) = dependencies.get(key).and_then(Value::as_str) {
            loader = name.to_string();
            loader_version = Some(value.to_string());
            break;
        }
    }
    let settings = settings::load();
    let pack_name: String = index
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or(title)
        .chars()
        .take(40)
        .collect();
    let instance = instances::create(&json!({
        "name": if pack_name.is_empty() { title } else { &pack_name },
        "mcVersion": mc_version,
        "loader": loader,
        "loaderVersion": loader_version,
        "memoryMb": settings.get("memoryMb").cloned().unwrap_or(json!(4096))
    }))?;
    let instance_id = instance
        .get("id")
        .and_then(Value::as_str)
        .ok_or("Сборка не создалась")?
        .to_string();
    emit(json!({ "type": "progress", "stage": format!("Создана сборка {}", pack_name), "progress": 0, "total": 0 }));
    minecraft::install_instance(&instance_id, emit).await?;

    let target_dir = Paths::get().instance_dir(&instance_id);
    let files = index.get("files").and_then(Value::as_array).cloned().unwrap_or_default();
    for (position, item) in files.iter().enumerate() {
        if item
            .get("env")
            .and_then(|env| env.get("client"))
            .and_then(Value::as_str)
            == Some("unsupported")
        {
            continue;
        }
        let rel = safe_relative(
            item.get("path")
                .and_then(Value::as_str)
                .ok_or("Файл модпака без пути")?,
        )?;
        let url = item
            .get("downloads")
            .and_then(Value::as_array)
            .and_then(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .find(|url| url.starts_with("https://"))
            });
        let Some(url) = url else { continue };
        let dest = target_dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if !dest.starts_with(&target_dir) {
            return Err("Путь модпака вне сборки".into());
        }
        emit(json!({
            "type": "progress",
            "stage": format!("Файлы модпака {}/{}", position + 1, files.len()),
            "progress": position + 1,
            "total": files.len()
        }));
        download_checked(url, &dest, item.get("hashes").unwrap_or(&json!({})), emit, "Файлы модпака").await?;
    }

    let file_handle = std::fs::File::open(&archive).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file_handle).map_err(|e| e.to_string())?;
    use std::io::Read;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|e| e.to_string())?;
        let name = entry.name().replace('\\', "/");
        let Some(rel) = name
            .strip_prefix("overrides/")
            .or_else(|| name.strip_prefix("client-overrides/"))
            .map(|value| value.to_string())
        else {
            continue;
        };
        if entry.is_dir() || rel.is_empty() {
            continue;
        }
        let rel = safe_relative(&rel)?;
        let dest = target_dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if !dest.starts_with(&target_dir) {
            return Err("Путь overrides вне сборки".into());
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        std::fs::write(&dest, bytes).map_err(|e| e.to_string())?;
    }
    instances::update(&instance_id, &json!({ "installed": true }))?;
    let _ = std::fs::remove_file(&archive);
    emit(json!({ "type": "progress", "stage": "Готово", "progress": 1, "total": 1 }));
    instances::get(&instance_id).ok_or("Сборка не найдена".into())
}
