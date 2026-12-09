use crate::content;
use crate::instances;
use crate::minecraft::Emit;
use crate::paths::Paths;
use crate::util::now_iso;
use serde_json::{json, Value};
use std::path::Path;

pub async fn search(params: &Value) -> Result<Value, String> {
    let instance_id = params
        .get("instanceId")
        .and_then(Value::as_str)
        .ok_or("Сборка не найдена")?;
    let instance = instances::get(instance_id).ok_or("Сборка не найдена")?;
    let mc_version = instance
        .get("mcVersion")
        .and_then(Value::as_str)
        .unwrap_or("");
    let loader = instance
        .get("loader")
        .and_then(Value::as_str)
        .unwrap_or("vanilla");
    let mut facets: Vec<Vec<String>> = vec![
        vec!["project_type:mod".into()],
        vec![format!("versions:{mc_version}")],
    ];
    if loader != "vanilla" {
        facets.push(vec![format!("categories:{loader}")]);
    }
    let facets_text = serde_json::to_string(&facets).unwrap_or_else(|_| "[]".into());
    let query = params
        .get("query")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let offset = params
        .get("offset")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0);
    let limit = params
        .get("limit")
        .and_then(Value::as_i64)
        .unwrap_or(20)
        .clamp(1, 50);
    let url = reqwest::Url::parse_with_params(
        "https://api.modrinth.com/v2/search",
        &[
            ("query", query.as_str()),
            ("facets", facets_text.as_str()),
            ("offset", &offset.to_string()),
            ("limit", &limit.to_string()),
            ("index", "relevance"),
        ],
    )
    .map_err(|e| e.to_string())?;
    let result = content::get_json(url.as_str()).await?;
    let hits: Vec<Value> = result
        .get("hits")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|hit| {
                    json!({
                        "id": hit.get("project_id").cloned().unwrap_or(Value::Null),
                        "slug": hit.get("slug").cloned().unwrap_or(Value::Null),
                        "title": hit.get("title").cloned().unwrap_or(Value::Null),
                        "description": hit.get("description").cloned().unwrap_or(Value::Null),
                        "author": hit.get("author").cloned().unwrap_or(Value::Null),
                        "downloads": hit.get("downloads").cloned().unwrap_or(json!(0)),
                        "follows": hit.get("follows").cloned().unwrap_or(json!(0)),
                        "icon": hit.get("icon_url").cloned().unwrap_or(Value::Null),
                        "categories": hit.get("categories").cloned().unwrap_or(json!([])),
                        "versions": hit.get("versions").cloned().unwrap_or(json!([]))
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({
        "total": result.get("total_hits").cloned().unwrap_or(json!(0)),
        "hits": hits
    }))
}

async fn pick_version(instance: &Value, project_id: &str) -> Result<(Value, Value), String> {
    let mc_version = instance
        .get("mcVersion")
        .and_then(Value::as_str)
        .unwrap_or("");
    let loader = instance
        .get("loader")
        .and_then(Value::as_str)
        .unwrap_or("vanilla");
    let mut params: Vec<(String, String)> = vec![(
        "game_versions".into(),
        serde_json::to_string(&[mc_version]).unwrap_or_else(|_| "[]".into()),
    )];
    if loader != "vanilla" {
        params.push((
            "loaders".into(),
            serde_json::to_string(&[loader]).unwrap_or_else(|_| "[]".into()),
        ));
    }
    let query: Vec<(&str, &str)> = params
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    let url = reqwest::Url::parse_with_params(
        &format!("https://api.modrinth.com/v2/project/{project_id}/version"),
        &query,
    )
    .map_err(|e| e.to_string())?;
    let versions = content::get_json(url.as_str()).await?;
    let versions = versions
        .as_array()
        .cloned()
        .unwrap_or_default();
    if versions.is_empty() {
        return Err("У проекта нет версии для этой игры".into());
    }
    let version = versions
        .iter()
        .find(|version| version.get("version_type").and_then(Value::as_str) == Some("release"))
        .or_else(|| versions.first())
        .cloned()
        .ok_or("У проекта нет версии")?;
    let file = version
        .get("files")
        .and_then(Value::as_array)
        .and_then(|files| {
            files
                .iter()
                .find(|file| file.get("primary").and_then(Value::as_bool) == Some(true))
                .or_else(|| files.first())
        })
        .cloned()
        .ok_or("У версии нет файла")?;
    Ok((version, file))
}

pub async fn install(instance_id: &str, project_id: &str, emit: &Emit) -> Result<Value, String> {
    let instance = instances::get(instance_id).ok_or("Сборка не найдена")?;
    let (version, file) = pick_version(&instance, project_id).await?;
    let mods_dir = Paths::get().instance_dir(instance_id).join("mods");
    std::fs::create_dir_all(&mods_dir).map_err(|e| e.to_string())?;
    let filename = file
        .get("filename")
        .and_then(Value::as_str)
        .ok_or("Нет имени файла")?;
    let base = Path::new(filename)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .ok_or("Некорректное имя файла")?;

    let mut index = content::read_mods_index(instance_id);
    if let Some(map) = index.as_object_mut() {
        let stale: Vec<String> = map
            .iter()
            .filter(|(_, meta)| meta.get("projectId").and_then(Value::as_str) == Some(project_id))
            .map(|(name, _)| name.clone())
            .collect();
        for name in stale {
            let _ = std::fs::remove_file(mods_dir.join(&name));
            map.remove(&name);
        }
    }
    let version_name = version
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("мод");
    let stage = format!("Скачивание {version_name}");
    emit(json!({ "type": "progress", "stage": stage, "progress": 0, "total": 0 }));
    content::download_checked(
        file.get("url").and_then(Value::as_str).ok_or("Нет ссылки на файл")?,
        &mods_dir.join(&base),
        file.get("hashes").unwrap_or(&json!({})),
        emit,
        &stage,
    )
    .await?;

    let project = content::get_json(&format!(
        "https://api.modrinth.com/v2/project/{project_id}"
    ))
    .await
    .ok();
    let project_title = project
        .as_ref()
        .and_then(|p| p.get("title"))
        .and_then(Value::as_str)
        .unwrap_or(version_name);
    let icon = project
        .as_ref()
        .and_then(|p| p.get("icon_url"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if let Some(map) = index.as_object_mut() {
        map.insert(
            base.clone(),
            json!({
                "projectId": project_id,
                "title": project_title,
                "version": version.get("version_number").cloned().unwrap_or(Value::Null),
                "icon": icon,
                "installedAt": now_iso()
            }),
        );
    }
    content::write_mods_index(instance_id, &index)?;
    Ok(list(instance_id)
        .into_iter()
        .find(|item| item.get("filename").and_then(Value::as_str) == Some(base.as_str()))
        .unwrap_or(json!({ "filename": base })))
}

pub fn list(instance_id: &str) -> Vec<Value> {
    let mods_dir = Paths::get().instance_dir(instance_id).join("mods");
    let index = content::read_mods_index(instance_id);
    let Ok(entries) = std::fs::read_dir(&mods_dir) else {
        return Vec::new();
    };
    let mut items: Vec<Value> = entries
        .flatten()
        .filter_map(|entry| {
            let filename = entry.file_name().to_string_lossy().to_string();
            if !filename.to_ascii_lowercase().ends_with(".jar") {
                return None;
            }
            let meta = entry.metadata().ok()?;
            let installed_at = meta
                .modified()
                .ok()
                .map(|time| {
                    chrono::DateTime::<chrono::Local>::from(time)
                        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
                })
                .unwrap_or_default();
            let record = index.get(&filename);
            Some(json!({
                "filename": filename,
                "size": meta.len(),
                "installedAt": installed_at,
                "title": record
                    .and_then(|r| r.get("title"))
                    .and_then(Value::as_str)
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| {
                        filename
                            .trim_end_matches(".jar")
                            .trim_end_matches(".JAR")
                            .to_string()
                    }),
                "version": record.and_then(|r| r.get("version")).cloned().unwrap_or(json!("")),
                "icon": record.and_then(|r| r.get("icon")).cloned().unwrap_or(json!("")),
                "projectId": record.and_then(|r| r.get("projectId")).cloned().unwrap_or(Value::Null)
            }))
        })
        .collect();
    items.sort_by(|a, b| {
        a.get("filename")
            .and_then(Value::as_str)
            .unwrap_or("")
            .cmp(b.get("filename").and_then(Value::as_str).unwrap_or(""))
    });
    items
}

pub fn remove(instance_id: &str, filename: &str) -> Result<Vec<Value>, String> {
    let safe = Path::new(filename)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let mods_dir = Paths::get().instance_dir(instance_id).join("mods");
    let _ = std::fs::remove_file(mods_dir.join(&safe));
    let mut index = content::read_mods_index(instance_id);
    if let Some(map) = index.as_object_mut() {
        map.remove(&safe);
    }
    content::write_mods_index(instance_id, &index)?;
    Ok(list(instance_id))
}

pub async fn check_updates(instance_id: &str) -> Result<Value, String> {
    let instance = instances::get(instance_id).ok_or("Сборка не найдена")?;
    let index = content::read_mods_index(instance_id);
    let mc_version = instance
        .get("mcVersion")
        .and_then(Value::as_str)
        .unwrap_or("");
    let loader = instance
        .get("loader")
        .and_then(Value::as_str)
        .unwrap_or("vanilla");
    let mut result = Vec::new();
    for item in list(instance_id) {
        let filename = item
            .get("filename")
            .and_then(Value::as_str)
            .unwrap_or("");
        let Some(meta) = index.get(filename) else {
            continue;
        };
        let Some(project_id) = meta.get("projectId").and_then(Value::as_str) else {
            continue;
        };
        let mut params: Vec<(String, String)> = vec![(
            "game_versions".into(),
            serde_json::to_string(&[mc_version]).unwrap_or_else(|_| "[]".into()),
        )];
        if loader != "vanilla" {
            params.push((
                "loaders".into(),
                serde_json::to_string(&[loader]).unwrap_or_else(|_| "[]".into()),
            ));
        }
        let query: Vec<(&str, &str)> = params
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        let Ok(url) = reqwest::Url::parse_with_params(
            &format!("https://api.modrinth.com/v2/project/{project_id}/version"),
            &query,
        ) else {
            continue;
        };
        let Ok(versions) = content::get_json(url.as_str()).await else {
            continue;
        };
        let Some(versions) = versions.as_array() else {
            continue;
        };
        if versions.is_empty() {
            continue;
        }
        let latest = versions
            .iter()
            .find(|version| version.get("version_type").and_then(Value::as_str) == Some("release"))
            .or_else(|| versions.first());
        let Some(latest) = latest else { continue };
        let latest_number = latest
            .get("version_number")
            .and_then(Value::as_str)
            .unwrap_or("");
        let current = meta.get("version").and_then(Value::as_str).unwrap_or("");
        if !latest_number.is_empty() && latest_number != current {
            result.push(json!({
                "filename": filename,
                "projectId": project_id,
                "title": item.get("title").cloned().unwrap_or(Value::Null),
                "current": current,
                "latest": latest_number,
                "versionId": latest.get("id").cloned().unwrap_or(Value::Null)
            }));
        }
    }
    Ok(Value::Array(result))
}

pub async fn update_all(instance_id: &str, updates: &Value, emit: &Emit) -> Result<Vec<Value>, String> {
    let mut done = Vec::new();
    for update in updates.as_array().cloned().unwrap_or_default() {
        let project_id = update
            .get("projectId")
            .and_then(Value::as_str)
            .ok_or("Обновление без projectId")?;
        match install(instance_id, project_id, emit).await {
            Ok(item) => done.push(item),
            Err(error) => {
                let title = update
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or(project_id);
                return Err(format!("Не удалось обновить {title}: {error}"));
            }
        }
    }
    Ok(done)
}
