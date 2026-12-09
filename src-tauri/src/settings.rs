use crate::paths::{read_json, write_json, Paths};
use serde_json::{json, Value};

fn defaults() -> Value {
    json!({
        "clientId": "",
        "memoryMb": 4096,
        "javaPath": "",
        "autoJava": true,
        "closeOnLaunch": false,
        "keepConsole": true,
        "backupWorlds": true,
        "backupKeep": 5,
        "discordClientId": "",
        "updateFeedUrl": "",
        "githubRepo": "champion3k/cinder-launcher",
        "gameWidth": 1280,
        "gameHeight": 720,
        "forceFullscreen": false,
        "useCommonGameDir": false,
        "commonGameDir": "",
        "gpuPreference": "auto",
        "autoMemory": false,
        "eventJournal": "off",
        "showFullCommand": false,
        "onLaunchAction": "none",
        "crashAnalysis": true,
        "launcherWidth": 0,
        "launcherHeight": 0,
        "versionFilters": {
            "snapshots": true,
            "old": false,
            "experimental": false
        },
        "notifyNew": {
            "releases": true,
            "snapshots": false,
            "mods": false
        },
        "renderDistance": 12,
        "guiScale": 2,
        "maxFps": 120,
        "fullscreen": false,
        "theme": "cinder",
        "scene": "cinder",
        "accentColor": "#e2591f",
        "bgImage": "",
        "bgDim": 45,
        "bgBlur": 0,
        "glassOpacity": 62,
        "glassBlur": 22,
        "uiScale": 100,
        "density": "normal",
        "interfaceStyle": "classic",
        "reduceMotion": false,
        "pauseInBackground": true,
        "alwaysOnTop": false,
        "windowOpacity": 100,
        "closeToTray": false,
        "launchAtStartup": false,
        "navVisibility": {
            "search": true,
            "mods": true,
            "skins": true,
            "gallery": true,
            "stats": true,
            "servers": true
        }
    })
}

pub fn load() -> Value {
    let paths = Paths::get();
    let stored = read_json(&paths.settings);
    let mut merged = defaults();
    if let (Some(target), Some(source)) = (merged.as_object_mut(), stored.as_object()) {
        for (key, value) in source {
            target.insert(key.clone(), value.clone());
        }
    }
    merged
}

pub fn save(patch: &Value) -> Result<Value, String> {
    let paths = Paths::get();
    paths.ensure();
    let mut current = load();
    if let (Some(target), Some(source)) = (current.as_object_mut(), patch.as_object()) {
        for (key, value) in source {
            target.insert(key.clone(), value.clone());
        }
    }
    write_json(&paths.settings, &current)?;
    Ok(current)
}
