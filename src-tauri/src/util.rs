use futures_util::StreamExt;
use sha1::Digest as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub fn now_iso() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn safe_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    let sliced: String = trimmed.chars().take(60).collect();
    if sliced.is_empty() {
        "instance".into()
    } else {
        sliced
    }
}

pub fn user_agent() -> &'static str {
    "CinderLauncher/2.6"
}

pub fn http() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent(user_agent())
            .connect_timeout(Duration::from_secs(30))
            .timeout(Duration::from_secs(15 * 60))
            .build()
            .expect("http client")
    })
}

pub fn sha1_bytes(bytes: &[u8]) -> String {
    let mut hasher = sha1::Sha1::new();
    hasher.update(bytes);
    hex(&hasher.finalize())
}

pub fn sha256_bytes(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    let mut hasher = sha2::Sha256::new();
    hasher.update(bytes);
    hex(&hasher.finalize())
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{:02x}", byte));
    }
    out
}

pub fn sha1_file(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    Some(sha1_bytes(&bytes))
}

/// Verify an existing file: existence and, when a hash/size is known, its contents.
pub fn file_matches(path: &Path, sha1: Option<&str>, size: Option<u64>) -> bool {
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(_) => return false,
    };
    if let Some(size) = size {
        if meta.len() != size {
            return false;
        }
    }
    if let Some(expected) = sha1 {
        if !expected.is_empty() {
            return sha1_file(path).map(|actual| actual == expected).unwrap_or(false);
        }
    }
    true
}

pub async fn download_file(
    url: &str,
    dest: &Path,
    sha1: Option<&str>,
    size: Option<u64>,
    stage: &str,
    mut progress: impl FnMut(&str, u64, u64),
) -> Result<(), String> {
    if file_matches(dest, sha1, size) {
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| e.to_string())?;
    }
    progress(stage, 0, size.unwrap_or(0));
    let response = http()
        .get(url)
        .send()
        .await
        .map_err(|e| format!("{stage}: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("{stage}: HTTP {}", response.status()));
    }
    let total = response.content_length().or(size).unwrap_or(0);
    let part = dest.with_extension(format!(
        "{}part",
        dest.extension()
            .and_then(|e| e.to_str())
            .map(|e| format!("{e}."))
            .unwrap_or_default()
    ));
    let mut file = tokio::fs::File::create(&part)
        .await
        .map_err(|e| e.to_string())?;
    let mut received: u64 = 0;
    let mut last = Instant::now();
    let mut stream = response.bytes_stream();
    let mut hasher = sha1::Sha1::new();
    use tokio::io::AsyncWriteExt;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("{stage}: {e}"))?;
        hasher.update(&chunk);
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        received += chunk.len() as u64;
        if last.elapsed() >= Duration::from_millis(200) {
            last = Instant::now();
            progress(stage, received, total);
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    let actual = hex(&hasher.finalize());
    if let Some(expected) = sha1 {
        if !expected.is_empty() && actual != expected {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(format!(
                "Контрольная сумма {} не совпала",
                dest.file_name().and_then(|n| n.to_str()).unwrap_or("файла")
            ));
        }
    }
    if let Some(size) = size {
        if size > 0 && received != size {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(format!(
                "Размер {} не совпал",
                dest.file_name().and_then(|n| n.to_str()).unwrap_or("файла")
            ));
        }
    }
    tokio::fs::rename(&part, dest)
        .await
        .map_err(|e| e.to_string())?;
    progress(stage, received, total.max(received));
    Ok(())
}

pub fn maven_path(name: &str) -> (String, String) {
    // group:artifact:version[:classifier][@extension]
    let (body, extension) = match name.split_once('@') {
        Some((body, ext)) => (body, ext.to_string()),
        None => (name, "jar".to_string()),
    };
    let parts: Vec<&str> = body.split(':').collect();
    if parts.len() < 3 {
        return (format!("{}.jar", body.replace(':', "/")), extension);
    }
    let group = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    let classifier = parts.get(3).copied();
    let file = match classifier {
        Some(classifier) => format!("{artifact}-{version}-{classifier}.{extension}"),
        None => format!("{artifact}-{version}.{extension}"),
    };
    (format!("{group}/{artifact}/{version}/{file}"), extension)
}

pub fn read_zip_entry(path: &Path, name: &str) -> Result<Vec<u8>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut entry = zip.by_name(name).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    std::io::Read::read_to_end(&mut entry, &mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

pub fn extract_zip(path: &Path, dest: &Path, exclude: &[String]) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|e| e.to_string())?;
        let name = entry.name().replace('\\', "/");
        if name.is_empty() || entry.is_dir() {
            continue;
        }
        if name.starts_with("META-INF/") {
            continue;
        }
        if exclude.iter().any(|prefix| name.starts_with(prefix)) {
            continue;
        }
        let rel = PathBuf::from(&name);
        if rel.is_absolute() || name.contains("..") {
            continue;
        }
        let out_path = dest.join(&rel);
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn extract_zip_all(path: &Path, dest: &Path) -> Result<(), String> {
    extract_zip(path, dest, &[])
}

pub async fn fetch_json(url: &str) -> Result<serde_json::Value, String> {
    let response = http()
        .get(url)
        .send()
        .await
        .map_err(|e| format!("{url}: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("{url}: HTTP {}", response.status()));
    }
    response
        .json::<serde_json::Value>()
        .await
        .map_err(|e| format!("{url}: {e}"))
}

pub async fn fetch_text(url: &str) -> Result<String, String> {
    let response = http()
        .get(url)
        .send()
        .await
        .map_err(|e| format!("{url}: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("{url}: HTTP {}", response.status()));
    }
    response.text().await.map_err(|e| format!("{url}: {e}"))
}

