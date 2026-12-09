use crate::paths::{read_json, write_json, Paths};
use crate::settings;
use crate::util::now_iso;
use serde_json::{json, Value};
use std::fs;

const LOADERS: [&str; 6] = ["vanilla", "fabric", "forge", "neoforge", "quilt", "horizon"];

/// Auto memory: a quarter of the system RAM, clamped to 1–8 GB.
fn auto_memory_mb() -> i64 {
    use sysinfo::System;
    let mut system = System::new();
    system.refresh_memory();
    let total_mb = (system.total_memory() / 1024 / 1024) as i64;
    (total_mb / 4).clamp(1024, 8192)
}

pub fn load() -> Value {
    let mut store = read_json(&Paths::get().instances_file);
    if !store.is_object() {
        store = json!({ "instances": [] });
    }
    if !store.get("instances").map(Value::is_array).unwrap_or(false) {
        store["instances"] = json!([]);
    }
    store
}

fn save(store: &Value) -> Result<(), String> {
    write_json(&Paths::get().instances_file, store)
}

fn with_path(instance: &Value) -> Value {
    let mut out = instance.clone();
    if let Some(id) = instance.get("id").and_then(Value::as_str) {
        out["gamePath"] = Value::String(
            Paths::get()
                .instance_dir(id)
                .to_string_lossy()
                .to_string(),
        );
    }
    out
}

pub fn list() -> Vec<Value> {
    load()
        .get("instances")
        .and_then(Value::as_array)
        .map(|items| items.iter().map(with_path).collect())
        .unwrap_or_default()
}

pub fn get(id: &str) -> Option<Value> {
    load()
        .get("instances")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|i| i.get("id").and_then(Value::as_str) == Some(id))
                .map(with_path)
        })
}

pub fn create(input: &Value) -> Result<Value, String> {
    let name = input
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if name.is_empty() || name.chars().count() > 40 {
        return Err("Название сборки: от 1 до 40 символов".into());
    }
    let mc_version = input
        .get("mcVersion")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let version_valid = !mc_version.is_empty()
        && mc_version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if !version_valid {
        return Err("Некорректная версия Minecraft".into());
    }
    let loader = input
        .get("loader")
        .and_then(Value::as_str)
        .filter(|value| LOADERS.contains(value))
        .unwrap_or("vanilla")
        .to_string();
    let loader_version = input
        .get("loaderVersion")
        .and_then(Value::as_str)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    if loader != "vanilla" && loader != "horizon" && loader_version.is_none() {
        return Err("Укажите версию загрузчика".into());
    }
    let memory = match input.get("autoMemory").and_then(Value::as_bool) {
        Some(true) => auto_memory_mb(),
        _ => input
            .get("memoryMb")
            .and_then(Value::as_i64)
            .unwrap_or(4096)
            .clamp(1024, 32768),
    };
    let java_path = input
        .get("javaPath")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    let id = uuid::Uuid::new_v4().to_string();
    let is_horizon = loader == "horizon";
    let instance = json!({
        "id": id,
        "name": name,
        "mcVersion": if is_horizon { "26.3".to_string() } else { mc_version.clone() },
        "loader": loader,
        "loaderVersion": if is_horizon {
            Value::String("nightly".into())
        } else if loader == "vanilla" {
            Value::Null
        } else {
            Value::String(loader_version.clone().unwrap_or_default())
        },
        "versionId": if is_horizon { Value::String("horizon".into()) } else { Value::String(mc_version.clone()) },
        "memoryMb": memory,
        "javaPath": java_path,
        "installed": false,
        "createdAt": now_iso(),
        "lastPlayed": Value::Null
    });

    let dir = Paths::get().instance_dir(&id);
    fs::create_dir_all(dir.join("mods")).map_err(|e| e.to_string())?;
    fs::create_dir_all(dir.join("saves")).map_err(|e| e.to_string())?;
    if !is_horizon {
        let options_path = dir.join("options.txt");
        if !options_path.exists() {
            let settings = settings::load();
            let number = |key: &str, default: i64| -> i64 {
                settings.get(key).and_then(Value::as_i64).unwrap_or(default)
            };
            let boolean = |key: &str| settings.get(key).and_then(Value::as_bool).unwrap_or(false);
            let content = [
                "lang:ru_ru".to_string(),
                format!("renderDistance:{}", number("renderDistance", 12).clamp(2, 32)),
                format!("guiScale:{}", number("guiScale", 2).clamp(0, 4)),
                format!("maxFps:{}", number("maxFps", 120).clamp(30, 260)),
                format!("fullscreen:{}", boolean("fullscreen")),
                "enableVsync:true".to_string(),
                String::new(),
            ]
            .join("\n");
            fs::write(&options_path, content).map_err(|e| e.to_string())?;
        }
    }

    let mut store = load();
    store["instances"]
        .as_array_mut()
        .ok_or("Некорректный instances.json")?
        .push(instance.clone());
    save(&store)?;
    Ok(with_path(&instance))
}

pub fn update(id: &str, patch: &Value) -> Result<Value, String> {
    let mut store = load();
    let instance = store
        .get_mut("instances")
        .and_then(Value::as_array_mut)
        .and_then(|items| {
            items
                .iter_mut()
                .find(|i| i.get("id").and_then(Value::as_str) == Some(id))
        })
        .ok_or("Сборка не найдена")?;
    for key in [
        "name",
        "memoryMb",
        "javaPath",
        "versionId",
        "installed",
        "lastPlayed",
        "loaderVersion",
        "mcVersion",
        "loader",
    ] {
        if let Some(value) = patch.get(key) {
            instance[key] = value.clone();
        }
    }
    if patch.get("memoryMb").is_some() {
        let memory = instance
            .get("memoryMb")
            .and_then(Value::as_i64)
            .unwrap_or(4096)
            .clamp(1024, 32768);
        instance["memoryMb"] = json!(memory);
    }
    let updated = instance.clone();
    save(&store)?;
    Ok(with_path(&updated))
}

pub fn delete(id: &str) -> Result<(), String> {
    let mut store = load();
    if let Some(items) = store.get_mut("instances").and_then(Value::as_array_mut) {
        items.retain(|i| i.get("id").and_then(Value::as_str) != Some(id));
    }
    save(&store)?;
    let dir = Paths::get().instance_dir(id);
    let _ = fs::remove_dir_all(dir);
    Ok(())
}
