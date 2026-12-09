use base64::Engine;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct Paths {
    pub root: PathBuf,
    pub settings: PathBuf,
    pub accounts: PathBuf,
    pub instances_file: PathBuf,
    pub stats_file: PathBuf,
    pub servers_file: PathBuf,
    pub instances: PathBuf,
    pub minecraft: PathBuf,
    pub versions: PathBuf,
    pub cache: PathBuf,
    pub java: PathBuf,
    pub backups: PathBuf,
    pub skins: PathBuf,
    pub backgrounds: PathBuf,
    pub installer_cache: PathBuf,
    pub logs: PathBuf,
}

#[cfg(windows)]
fn data_root() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

#[cfg(not(windows))]
fn data_root() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| {
                PathBuf::from(home)
                    .join(".local")
                    .join("share")
            })
        })
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

impl Paths {
    pub fn get() -> Self {
        let root = data_root().join("CINDER LAUNCHER");
        Self {
            settings: root.join("settings.json"),
            accounts: root.join("accounts.json"),
            instances_file: root.join("instances.json"),
            stats_file: root.join("stats.json"),
            servers_file: root.join("servers.json"),
            instances: root.join("instances"),
            minecraft: root.join("minecraft"),
            versions: root.join("minecraft").join("versions"),
            cache: root.join("cache"),
            java: root.join("java"),
            backups: root.join("backups"),
            skins: root.join("skins"),
            backgrounds: root.join("backgrounds"),
            installer_cache: root.join("cache").join("installers"),
            logs: root.join("logs"),
            root,
        }
    }

    pub fn ensure(&self) {
        for dir in [
            &self.root,
            &self.instances,
            &self.minecraft,
            &self.versions,
            &self.cache,
            &self.java,
            &self.backups,
            &self.skins,
            &self.backgrounds,
            &self.installer_cache,
            &self.logs,
        ] {
            let _ = fs::create_dir_all(dir);
        }
    }

    pub fn instance_dir(&self, id: &str) -> PathBuf {
        self.instances.join(id)
    }

    pub fn value(&self) -> serde_json::Value {
        serde_json::json!({
            "root": self.root,
            "settings": self.settings,
            "accounts": self.accounts,
            "instancesFile": self.instances_file,
            "statsFile": self.stats_file,
            "serversFile": self.servers_file,
            "instances": self.instances,
            "minecraft": self.minecraft,
            "versions": self.versions,
            "cache": self.cache,
            "java": self.java,
            "backups": self.backups,
            "skins": self.skins,
            "backgrounds": self.backgrounds,
            "installerCache": self.installer_cache,
            "logs": self.logs
        })
    }
}

pub fn read_json(path: &Path) -> serde_json::Value {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

pub fn write_json(path: &Path, value: &serde_json::Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, text).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

pub fn background_data_url(path: &Path) -> Result<Option<String>, String> {
    let backgrounds = Paths::get().backgrounds;
    let resolved = path.canonicalize().map_err(|e| e.to_string())?;
    let base = backgrounds.canonicalize().map_err(|e| e.to_string())?;
    if !resolved.starts_with(&base) || !resolved.is_file() {
        return Ok(None);
    }
    let bytes = fs::read(&resolved).map_err(|e| e.to_string())?;
    if bytes.len() > 25 * 1024 * 1024 {
        return Ok(None);
    }
    let mime = match resolved
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        _ => return Ok(None),
    };
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(Some(format!("data:{mime};base64,{encoded}")))
}
