use crate::paths::Paths;
use crate::settings;
use crate::util::http;
use futures_util::StreamExt;
use serde_json::{json, Value};
use sha2::Digest as _;
use std::time::Duration;
use tokio::io::AsyncWriteExt;

const MAX_SIZE: u64 = 300 * 1024 * 1024;

fn compare(a: &str, b: &str) -> i64 {
    let parse = |text: &str| -> Vec<i64> {
        text.split('.')
            .map(|part| part.parse::<i64>().unwrap_or(0))
            .collect()
    };
    let left = parse(a);
    let right = parse(b);
    for index in 0..left.len().max(right.len()) {
        let l = left.get(index).copied().unwrap_or(0);
        let r = right.get(index).copied().unwrap_or(0);
        if l != r {
            return l - r;
        }
    }
    0
}

pub async fn check() -> Result<Value, String> {
    let current = env!("CARGO_PKG_VERSION");
    let values = settings::load();
    let feed = values
        .get("updateFeedUrl")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let repo = values
        .get("githubRepo")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if !feed.is_empty() {
        if !feed.starts_with("https://") {
            return Err("Адрес обновлений должен быть HTTPS".into());
        }
        return check_feed(&feed, current).await;
    }
    if !repo.is_empty() {
        let valid = repo.split('/').collect::<Vec<_>>().len() == 2
            && repo
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '/'))
            && !repo.contains("//");
        if !valid {
            return Err("Формат GitHub: owner/repo".into());
        }
        return check_github(&repo, current).await;
    }
    Ok(json!({
        "configured": false,
        "current": current,
        "available": false
    }))
}

async fn check_feed(feed: &str, current: &str) -> Result<Value, String> {
    let response = http()
        .get(feed)
        .header("User-Agent", format!("CinderLauncher/{current}"))
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| format!("Не удалось проверить обновления: {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Сервер обновлений ответил {}",
            response.status().as_u16()
        ));
    }
    let data = response
        .json::<Value>()
        .await
        .map_err(|e| e.to_string())?;
    release_info(data, current)
}

async fn check_github(repo: &str, current: &str) -> Result<Value, String> {
    let response = http()
        .get(format!("https://api.github.com/repos/{repo}/releases/latest"))
        .header("User-Agent", format!("CinderLauncher/{current}"))
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| format!("Не удалось проверить обновления: {e}"))?;
    let status = response.status().as_u16();
    if status == 404 {
        return Err("Релизов пока нет — обновления недоступны".into());
    }
    if status == 403 {
        return Err("GitHub ограничил запросы — попробуйте позже".into());
    }
    if !(200..300).contains(&status) {
        return Err(format!("GitHub ответил {status}"));
    }
    let release = response.json::<Value>().await.map_err(|e| e.to_string())?;
    let tag = release
        .get("tag_name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .trim_start_matches('v')
        .to_string();
    let assets = release
        .get("assets")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    // Preferred: a latest.json manifest asset (version, url, sha256, notes).
    let manifest_asset = assets
        .iter()
        .find(|asset| asset.get("name").and_then(Value::as_str) == Some("latest.json"))
        .cloned();
    if let Some(manifest_asset) = manifest_asset {
        let url = manifest_asset
            .get("browser_download_url")
            .and_then(Value::as_str)
            .ok_or("latest.json без ссылки")?;
        let response = http()
            .get(url)
            .header("User-Agent", format!("CinderLauncher/{current}"))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if response.status().is_success() {
            let data = response.json::<Value>().await.unwrap_or(json!({}));
            let mut info = release_info(data, current)?;
            if let Some(map) = info.as_object_mut() {
                map.insert("source".into(), json!("github"));
                map.insert("tag".into(), json!(tag));
            }
            return Ok(info);
        }
    }

    let installer = assets
        .iter()
        .filter(|asset| {
            asset
                .get("name")
                .and_then(Value::as_str)
                .map(|name| name.to_ascii_lowercase().ends_with(".exe"))
                .unwrap_or(false)
        })
        .min_by_key(|asset| {
            let name = asset
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_ascii_lowercase();
            if name.contains("setup") || name.contains("installer") {
                0
            } else {
                1
            }
        })
        .cloned()
        .ok_or("В релизе нет установщика .exe и файла latest.json")?;
    let url = installer
        .get("browser_download_url")
        .and_then(Value::as_str)
        .ok_or("Установщик без ссылки")?
        .to_string();
    let sha256 = installer
        .get("digest")
        .and_then(Value::as_str)
        .and_then(|value| value.strip_prefix("sha256:"))
        .map(|value| value.to_ascii_lowercase())
        .unwrap_or_default();
    let notes: String = release
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or("")
        .chars()
        .take(2000)
        .collect();
    Ok(json!({
        "configured": true,
        "current": current,
        "latest": tag,
        "available": compare(&tag, current) > 0,
        "url": url,
        "sha256": sha256,
        "notes": notes,
        "source": "github",
        "tag": tag
    }))
}

fn release_info(data: Value, current: &str) -> Result<Value, String> {
    let latest = data
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let url = data
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if latest.is_empty() || url.is_empty() {
        return Err("В файле обновления нет version или url".into());
    }
    let notes: String = data
        .get("notes")
        .and_then(Value::as_str)
        .unwrap_or("")
        .chars()
        .take(2000)
        .collect();
    Ok(json!({
        "configured": true,
        "current": current,
        "latest": latest,
        "available": compare(&latest, current) > 0,
        "url": url,
        "sha256": data
            .get("sha256")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase(),
        "notes": notes
    }))
}

pub async fn apply(info: &Value) -> Result<Value, String> {
    if info.get("available").and_then(Value::as_bool) != Some(true) {
        return Err("Обновление недоступно".into());
    }
    let url = info.get("url").and_then(Value::as_str).unwrap_or("");
    if !url.starts_with("https://") {
        return Err("Ссылка обновления должна быть HTTPS".into());
    }
    let sha256 = info
        .get("sha256")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    if sha256.len() != 64 || !sha256.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(
            "В релизе нет SHA-256: приложите к релизу latest.json с полем sha256".into(),
        );
    }
    let latest = info
        .get("latest")
        .and_then(Value::as_str)
        .unwrap_or("new");
    let response = http()
        .get(url)
        .header("User-Agent", format!("CinderLauncher/{}", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(10 * 60))
        .send()
        .await
        .map_err(|e| format!("Скачивание обновления не удалось: {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Скачивание обновления не удалось (HTTP {})",
            response.status().as_u16()
        ));
    }
    let total = response.content_length().unwrap_or(0);
    if total > MAX_SIZE {
        return Err("Установщик обновления больше 300 МБ".into());
    }
    let dir = Paths::get().cache.join("updates");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dest = dir.join(format!("CINDER-LAUNCHER-Setup-{latest}.exe"));
    let mut file = tokio::fs::File::create(&dest)
        .await
        .map_err(|e| e.to_string())?;
    let mut hasher = sha2::Sha256::new();
    let mut received: u64 = 0;
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        received += chunk.len() as u64;
        if received > MAX_SIZE {
            drop(file);
            let _ = tokio::fs::remove_file(&dest).await;
            return Err("Установщик обновления больше 300 МБ".into());
        }
        hasher.update(&chunk);
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    let digest = hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    if digest != sha256 {
        let _ = tokio::fs::remove_file(&dest).await;
        return Err("SHA-256 обновления не совпал".into());
    }
    open::that(&dest).map_err(|e| e.to_string())?;
    Ok(json!({
        "path": dest.to_string_lossy(),
        "size": received
    }))
}
