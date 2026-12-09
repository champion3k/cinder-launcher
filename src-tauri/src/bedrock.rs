use serde_json::{json, Value};
use std::path::Path;

const STORE_URI: &str = "ms-windows-store://pdp/?productid=9NBLGGH2JHXJ";
const IDENTITIES: [&str; 2] = [
    "Microsoft.MinecraftUWP",
    "Microsoft.MinecraftWindowsBeta",
];

async fn run_powershell(script: &str) -> Result<String, String> {
    let mut command = tokio::process::Command::new("powershell");
    command.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        script,
    ]);
    #[cfg(windows)]
    {
        command.creation_flags(0x08000000);
    }
    let output = command
        .output()
        .await
        .map_err(|e| format!("PowerShell: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail: String = stderr
            .lines()
            .rev()
            .take(4)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join(" | ");
        return Err(if tail.trim().is_empty() {
            format!("PowerShell: код {}", output.status.code().unwrap_or(-1))
        } else {
            tail.trim().to_string()
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn parse_packages(text: &str) -> Vec<Value> {
    let text = text.trim();
    if text.is_empty() || text == "null" {
        return Vec::new();
    }
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let items: Vec<Value> = match value {
        Value::Array(items) => items,
        Value::Object(_) => vec![value],
        _ => return Vec::new(),
    };
    items
        .into_iter()
        .filter_map(|item| {
            let name = item.get("Name").and_then(Value::as_str)?;
            let version = item.get("Version").and_then(Value::as_str)?;
            Some(json!({
                "identity": name,
                "version": version,
                "location": item.get("InstallLocation").cloned().unwrap_or(Value::Null)
            }))
        })
        .collect()
}

pub async fn status() -> Result<Value, String> {
    if cfg!(not(windows)) {
        return Err("Bedrock Edition доступен только на Windows".into());
    }
    let script = format!(
        "$ErrorActionPreference='SilentlyContinue'; \
         $p = Get-AppxPackage {}; \
         @($p) | Select-Object Name,Version,InstallLocation | ConvertTo-Json -Compress",
        IDENTITIES.join(", ")
    );
    let text = run_powershell(&script).await?;
    let packages = parse_packages(&text);
    Ok(json!({
        "installed": !packages.is_empty(),
        "packages": packages
    }))
}

fn external_server_uri(server: &Value) -> Result<String, String> {
    let name = server
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("Server")
        .trim();
    let host = server
        .get("host")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let port = server
        .get("port")
        .and_then(Value::as_i64)
        .unwrap_or(19132)
        .clamp(1, 65535);
    if host.is_empty() {
        return Err("Укажите адрес сервера".into());
    }
    Ok(format!(
        "minecraft://?addExternalServer={}|{}:{}",
        name.replace('|', " "),
        host,
        port
    ))
}

pub async fn launch(server: Option<&Value>) -> Result<Value, String> {
    if cfg!(not(windows)) {
        return Err("Bedrock Edition доступен только на Windows".into());
    }
    let state = status().await?;
    if !state.get("installed").and_then(Value::as_bool).unwrap_or(false) {
        return Err(
            "Minecraft Bedrock не установлена. Установите игру из Microsoft Store или из файла .appx"
                .into(),
        );
    }
    let uri = match server {
        Some(server) if !server.is_null() => external_server_uri(server)?,
        _ => "minecraft://".to_string(),
    };
    open::that(&uri).map_err(|e| format!("Не удалось открыть Bedrock: {e}"))?;
    if server.is_some() {
        // The addExternalServer URI adds the server and opens the game.
        tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
        let _ = open::that("minecraft://");
    }
    Ok(json!({ "launched": true, "uri": uri }))
}

pub fn open_store() -> Result<(), String> {
    if cfg!(not(windows)) {
        return Err("Microsoft Store доступен только на Windows".into());
    }
    open::that(STORE_URI).map_err(|e| format!("Не удалось открыть Microsoft Store: {e}"))
}

pub async fn install_appx(path: &str) -> Result<Value, String> {
    if cfg!(not(windows)) {
        return Err("Установка .appx доступна только на Windows".into());
    }
    let source = Path::new(path);
    if !source.exists() {
        return Err("Файл не найден".into());
    }
    let ext = source
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(ext.as_str(), "appx" | "msix" | "appxbundle" | "msixbundle") {
        return Err("Нужен файл .appx, .msix, .appxbundle или .msixbundle".into());
    }
    let escaped = path.replace('\'', "''");
    let script = format!(
        "$ErrorActionPreference='Stop'; Add-AppxPackage -Path '{escaped}' -ErrorAction Stop"
    );
    run_powershell(&script).await?;
    status().await
}
