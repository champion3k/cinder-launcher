use crate::instances;
use crate::paths::Paths;
use base64::Engine;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn roots() -> Vec<(String, String, PathBuf)> {
    instances::list()
        .into_iter()
        .filter_map(|instance| {
            let id = instance.get("id").and_then(Value::as_str)?.to_string();
            let name = instance
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let root = Paths::get().instance_dir(&id).join("screenshots");
            Some((id, name, root))
        })
        .collect()
}

pub fn list(instance_id: Option<&str>) -> Vec<Value> {
    let mut result = Vec::new();
    for (id, name, root) in roots() {
        if let Some(filter) = instance_id {
            if filter != id {
                continue;
            }
        }
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let filename = entry.file_name().to_string_lossy().to_string();
            let lower = filename.to_ascii_lowercase();
            if !(lower.ends_with(".png")
                || lower.ends_with(".jpg")
                || lower.ends_with(".jpeg")
                || lower.ends_with(".webp"))
            {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            result.push(json!({
                "instanceId": id,
                "instanceName": name,
                "name": filename,
                "path": entry.path().to_string_lossy(),
                "size": meta.len(),
                "mtime": meta
                    .modified()
                    .ok()
                    .map(|time| chrono::DateTime::<chrono::Local>::from(time)
                        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
                    .unwrap_or_default()
            }));
        }
    }
    result.sort_by(|a, b| {
        b.get("mtime")
            .and_then(Value::as_str)
            .unwrap_or("")
            .cmp(a.get("mtime").and_then(Value::as_str).unwrap_or(""))
    });
    result.truncate(300);
    result
}

fn assert_allowed(file: &str) -> Result<PathBuf, String> {
    let resolved = Path::new(file)
        .canonicalize()
        .map_err(|_| "Файл не найден".to_string())?;
    let allowed = roots().into_iter().any(|(_, _, root)| {
        root.canonicalize()
            .map(|base| resolved == base || resolved.starts_with(&base))
            .unwrap_or(false)
    });
    if !allowed {
        return Err("Файл вне папки скриншотов".into());
    }
    Ok(resolved)
}

pub fn thumbnail(file: &str) -> Result<Option<String>, String> {
    let target = assert_allowed(file)?;
    let image = image::open(&target).map_err(|e| e.to_string())?;
    let preview = image.thumbnail(480, 270).to_rgb8();
    let mut bytes = Vec::new();
    let mut encoder =
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 78);
    encoder
        .encode(
            preview.as_raw(),
            preview.width(),
            preview.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|e| e.to_string())?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(Some(format!("data:image/jpeg;base64,{encoded}")))
}

pub fn delete(file: &str) -> Result<bool, String> {
    let target = assert_allowed(file)?;
    std::fs::remove_file(target).map_err(|e| e.to_string())?;
    Ok(true)
}

pub fn open(file: &str) -> Result<(), String> {
    let target = assert_allowed(file)?;
    open::that(target).map_err(|e| e.to_string())
}
