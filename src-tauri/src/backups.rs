use crate::paths::Paths;
use crate::settings;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn backup_root(instance_id: &str) -> PathBuf {
    Paths::get().backups.join(instance_id)
}

fn stamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

pub fn list(instance_id: &str) -> Vec<Value> {
    let dir = backup_root(instance_id);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out: Vec<Value> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.ends_with(".zip") {
                return None;
            }
            let meta = entry.metadata().ok()?;
            let modified = meta
                .modified()
                .ok()
                .map(|time| {
                    chrono::DateTime::<chrono::Local>::from(time)
                        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
                })
                .unwrap_or_default();
            Some(json!({
                "name": name,
                "path": entry.path().to_string_lossy(),
                "size": meta.len(),
                "mtime": modified
            }))
        })
        .collect();
    out.sort_by(|a, b| {
        let am = a.get("mtime").and_then(Value::as_str).unwrap_or("");
        let bm = b.get("mtime").and_then(Value::as_str).unwrap_or("");
        bm.cmp(am)
    });
    out
}

pub async fn backup_worlds(instance_id: &str, force: Option<bool>) -> Result<Option<Value>, String> {
    let force = force.unwrap_or(false);
    let settings = settings::load();
    let enabled = settings
        .get("backupWorlds")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    if !enabled && !force {
        return Ok(None);
    }
    let game_dir = Paths::get().instance_dir(instance_id);
    let saves = game_dir.join("saves");
    if !saves.exists() {
        return Ok(None);
    }
    let empty = std::fs::read_dir(&saves)
        .map(|mut entries| entries.next().is_none())
        .unwrap_or(true);
    if empty {
        return Ok(None);
    }
    let dir = backup_root(instance_id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let existing = list(instance_id);
    if !force {
        if let Some(latest) = existing.first() {
            let recent = latest
                .get("mtime")
                .and_then(Value::as_str)
                .and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok())
                .map(|time| {
                    chrono::Local::now().signed_duration_since(time).num_minutes() < 30
                })
                .unwrap_or(false);
            if recent {
                return Ok(Some(latest.clone()));
            }
        }
    }
    let dest = dir.join(format!("worlds-{}.zip", stamp()));
    let output = tokio::process::Command::new("tar")
        .args([
            "-a",
            "-c",
            "-f",
            &dest.to_string_lossy(),
            "-C",
            &game_dir.to_string_lossy(),
            "saves",
        ])
        .output()
        .await;
    let ok = matches!(&output, Ok(out) if out.status.success() && dest.exists());
    if !ok {
        let error = match output {
            Ok(out) => String::from_utf8_lossy(&out.stderr).trim().to_string(),
            Err(error) => error.to_string(),
        };
        let _ = pack_zip(&saves, &dest);
        if !dest.exists() {
            return Err(format!("Резервное копирование миров не удалось: {error}"));
        }
    }
    let keep = settings
        .get("backupKeep")
        .and_then(Value::as_i64)
        .unwrap_or(5)
        .clamp(1, 20) as usize;
    prune(&dir, keep);
    let meta = std::fs::metadata(&dest).map_err(|e| e.to_string())?;
    let modified = meta
        .modified()
        .ok()
        .map(|time| {
            chrono::DateTime::<chrono::Local>::from(time)
                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
        })
        .unwrap_or_default();
    Ok(Some(json!({
        "name": dest.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        "path": dest.to_string_lossy(),
        "size": meta.len(),
        "mtime": modified
    })))
}

fn pack_zip(source: &Path, dest: &Path) -> Result<(), String> {
    use zip::write::SimpleFileOptions;
    use zip::CompressionMethod;
    let file = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut writer = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    fn walk(
        writer: &mut zip::ZipWriter<std::fs::File>,
        root: &Path,
        current: &Path,
        options: SimpleFileOptions,
    ) -> Result<(), String> {
        let entries = std::fs::read_dir(current).map_err(|e| e.to_string())?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(writer, root, &path, options)?;
                continue;
            }
            let relative = path
                .strip_prefix(root)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            writer
                .start_file(format!("saves/{relative}"), options)
                .map_err(|e| e.to_string())?;
            let mut source = std::fs::File::open(&path).map_err(|e| e.to_string())?;
            std::io::copy(&mut source, writer).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    walk(&mut writer, source, source, options)?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(())
}

fn prune(dir: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(PathBuf, std::time::SystemTime)> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.ends_with(".zip") {
                return None;
            }
            let modified = entry.metadata().ok()?.modified().ok()?;
            Some((entry.path(), modified))
        })
        .collect();
    files.sort_by(|a, b| b.1.cmp(&a.1));
    for (path, _) in files.into_iter().skip(keep) {
        let _ = std::fs::remove_file(path);
    }
}

pub fn delete(instance_id: &str, name: &str) -> Result<Vec<Value>, String> {
    let safe = Path::new(name)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let _ = std::fs::remove_file(backup_root(instance_id).join(safe));
    Ok(list(instance_id))
}

pub async fn restore(instance_id: &str, name: &str) -> Result<Value, String> {
    let safe = Path::new(name)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let source = backup_root(instance_id).join(&safe);
    if !source.exists() {
        return Err("Резервная копия не найдена".into());
    }
    let game_dir = Paths::get().instance_dir(instance_id);
    let saves = game_dir.join("saves");
    let _ = backup_worlds(instance_id, Some(true)).await;
    let tmp = game_dir.join(format!(".restore-{}", chrono::Utc::now().timestamp_millis()));
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let file = std::fs::File::open(&source).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|e| e.to_string())?;
        let name = entry.name().replace('\\', "/");
        if name.starts_with('/') || name.contains("..") {
            return Err("Опасный путь в резервной копии".into());
        }
        let Some(rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let out_path = tmp.join(rel);
        if entry.is_dir() {
            let _ = std::fs::create_dir_all(&out_path);
            continue;
        }
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
    }
    let restored = tmp.join("saves");
    if !restored.exists() {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err("В копии нет папки saves".into());
    }
    let _ = std::fs::remove_dir_all(&saves);
    std::fs::rename(&restored, &saves).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(json!({ "restored": true }))
}
