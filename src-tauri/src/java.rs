use crate::paths::Paths;
use crate::util::{download_file, extract_zip_all, fetch_json, sha256_bytes};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const MOJANG_RUNTIME_ALL: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

fn cache() -> &'static Mutex<Option<(Instant, Vec<Value>)>> {
    static CACHE: OnceLock<Mutex<Option<(Instant, Vec<Value>)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

pub fn javaw_of(java: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let name = java
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if name == "java.exe" {
            return java.with_file_name("javaw.exe");
        }
    }
    java.to_path_buf()
}

fn java_bin_name() -> &'static str {
    if cfg!(windows) {
        "java.exe"
    } else {
        "java"
    }
}

fn is_java_exe(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(|name| {
            if cfg!(windows) {
                name.eq_ignore_ascii_case("java.exe")
            } else {
                name == "java"
            }
        })
        .unwrap_or(false)
}

fn mojang_target_key() -> &'static str {
    if cfg!(windows) {
        "windows-x64"
    } else if cfg!(target_os = "macos") {
        "mac-os"
    } else {
        "linux"
    }
}

#[cfg(windows)]
fn java_home_candidates() -> Vec<PathBuf> {
    let program_files =
        std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".into());
    let program_files_x86 = std::env::var("ProgramFiles(x86)")
        .unwrap_or_else(|_| "C:\\Program Files (x86)".into());
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let appdata = std::env::var("APPDATA").unwrap_or_default();
    let mut roots = vec![
        PathBuf::from(&program_files).join("Java"),
        PathBuf::from(&program_files).join("Eclipse Adoptium"),
        PathBuf::from(&program_files).join("Eclipse Foundation"),
        PathBuf::from(&program_files).join("Microsoft"),
        PathBuf::from(&program_files).join("Zulu"),
        PathBuf::from(&program_files).join("Amazon Corretto"),
        PathBuf::from(&program_files).join("BellSoft"),
        PathBuf::from(&program_files).join("Semeru"),
        PathBuf::from(&program_files).join("JetBrains"),
        PathBuf::from(&program_files_x86).join("Java"),
        PathBuf::from(&local).join("Programs").join("Eclipse Adoptium"),
        PathBuf::from(&appdata).join(".minecraft").join("runtime"),
        Paths::get().java,
    ];
    roots.retain(|root| root.exists());
    roots
}

#[cfg(not(windows))]
fn java_home_candidates() -> Vec<PathBuf> {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut roots = vec![
        PathBuf::from("/usr/lib/jvm"),
        PathBuf::from("/usr/lib64/jvm"),
        PathBuf::from("/opt/java"),
        PathBuf::from("/opt/jdk"),
        PathBuf::from(&home).join(".jdks"),
        PathBuf::from(&home).join(".sdkman").join("candidates").join("java"),
        PathBuf::from(&home).join(".local").join("share").join("java"),
        Paths::get().java,
    ];
    if let Ok(java_home) = std::env::var("JAVA_HOME") {
        roots.push(PathBuf::from(java_home));
    }
    roots.retain(|root| root.exists());
    roots
}

fn find_java_exes(root: &Path, depth: i32, out: &mut Vec<PathBuf>) {
    if depth < 0 {
        return;
    }
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if entry
            .file_name()
            .to_string_lossy()
            .eq_ignore_ascii_case("bin")
        {
            let exe = path.join(java_bin_name());
            if exe.exists() {
                out.push(exe);
            }
            continue;
        }
        find_java_exes(&path, depth - 1, out);
    }
}

fn parse_java_version(output: &str) -> Option<(String, i64)> {
    let mut version = None;
    for line in output.lines() {
        if let Some(start) = line.find('"') {
            if let Some(end) = line[start + 1..].find('"') {
                let value = &line[start + 1..start + 1 + end];
                if value
                    .chars()
                    .next()
                    .map(|c| c.is_ascii_digit())
                    .unwrap_or(false)
                {
                    version = Some(value.to_string());
                    break;
                }
            }
        }
    }
    let version = version?;
    let major = if version.starts_with("1.") {
        version
            .split('.')
            .nth(1)
            .and_then(|part| part.parse::<i64>().ok())
            .unwrap_or(0)
    } else {
        version
            .split(['.', '-', '+'])
            .next()
            .and_then(|part| part.parse::<i64>().ok())
            .unwrap_or(0)
    };
    Some((version, major))
}

pub async fn resolve_one(path: &Path) -> Option<Value> {
    let mut command = tokio::process::Command::new(path);
    command.arg("-version");
    #[cfg(windows)]
    {
        command.creation_flags(0x08000000);
    }
    let output = tokio::time::timeout(Duration::from_secs(10), command.output())
        .await
        .ok()?
        .ok()?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let (version, major) = parse_java_version(&text)?;
    let path_string = path.to_string_lossy().to_string();
    Some(json!({
        "path": path_string,
        "javaw": javaw_of(path).to_string_lossy().to_string(),
        "version": version,
        "majorVersion": major
    }))
}

pub async fn scan(force: bool) -> Vec<Value> {
    if !force {
        if let Ok(lock) = cache().lock() {
            if let Some((at, list)) = lock.as_ref() {
                if at.elapsed() < Duration::from_secs(30) {
                    return list.clone();
                }
            }
        }
    }
    let mut paths: Vec<PathBuf> = Vec::new();
    let locator = if cfg!(windows) { "where" } else { "which" };
    if let Ok(output) = tokio::process::Command::new(locator)
        .arg("java")
        .output()
        .await
    {
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            let line = line.trim();
            if is_java_exe(Path::new(line)) {
                paths.push(PathBuf::from(line));
            }
        }
    }
    for root in java_home_candidates() {
        let mut found = Vec::new();
        find_java_exes(&root, 6, &mut found);
        paths.extend(found);
    }
    let mut seen = std::collections::HashSet::new();
    let mut list: Vec<Value> = Vec::new();
    for path in paths {
        let key = path.to_string_lossy().to_ascii_lowercase();
        if !seen.insert(key) {
            continue;
        }
        if let Some(info) = resolve_one(&path).await {
            list.push(info);
        }
    }
    list.sort_by(|a, b| {
        b.get("majorVersion")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .cmp(&a.get("majorVersion").and_then(Value::as_i64).unwrap_or(0))
    });
    if let Ok(mut lock) = cache().lock() {
        *lock = Some((Instant::now(), list.clone()));
    }
    list
}

fn clear_cache() {
    if let Ok(mut lock) = cache().lock() {
        *lock = None;
    }
}

pub async fn ensure(
    major: i64,
    explicit_path: Option<&str>,
    stage: &mut (dyn FnMut(&str) + Send),
) -> Result<Value, String> {
    let required = if major > 0 { major } else { 21 };
    if let Some(explicit) = explicit_path.filter(|p| !p.trim().is_empty()) {
        let path = PathBuf::from(explicit);
        if path.exists() {
            if let Some(info) = resolve_one(&path).await {
                let found = info
                    .get("majorVersion")
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                if found == required || (required >= 16 && found > required) {
                    let mut info = info;
                    info["auto"] = json!(false);
                    return Ok(info);
                }
                stage(&format!(
                    "Java {found} не подходит для Java {required} — ищу подходящую"
                ));
            } else {
                stage("Указанная Java не запускается — ищу другую");
            }
        }
    }
    stage(&format!("Поиск Java {required}"));
    let list = scan(false).await;
    if let Some(exact) = list
        .iter()
        .find(|j| j.get("majorVersion").and_then(Value::as_i64) == Some(required))
    {
        let mut info = exact.clone();
        info["auto"] = json!(false);
        return Ok(info);
    }
    if required >= 16 {
        let mut newer: Vec<&Value> = list
            .iter()
            .filter(|j| j.get("majorVersion").and_then(Value::as_i64).unwrap_or(0) >= required)
            .collect();
        newer.sort_by_key(|j| j.get("majorVersion").and_then(Value::as_i64).unwrap_or(0));
        if let Some(found) = newer.first() {
            let mut info = (*found).clone();
            info["auto"] = json!(false);
            info["fallback"] = json!(true);
            stage(&format!(
                "Java {required} не найдена, используется Java {}",
                info.get("majorVersion").and_then(Value::as_i64).unwrap_or(0)
            ));
            return Ok(info);
        }
    }
    stage(&format!("Java {required} не найдена — загрузка JRE"));
    let mojang_error = match download_mojang_runtime(required, stage).await {
        Ok(info) => {
            clear_cache();
            return Ok(info);
        }
        Err(error) => error,
    };
    match download_temurin(required, stage).await {
        Ok(info) => {
            clear_cache();
            Ok(info)
        }
        Err(error) => Err(format!(
            "Не удалось установить Java {required}. Укажите Java в настройках или установите вручную. {mojang_error} / {error}"
        )),
    }
}

async fn download_mojang_runtime(
    major: i64,
    stage: &mut (dyn FnMut(&str) + Send),
) -> Result<Value, String> {
    let index = fetch_json(MOJANG_RUNTIME_ALL).await?;
    let target_key = mojang_target_key();
    let targets = index
        .get(target_key)
        .and_then(Value::as_object)
        .ok_or_else(|| format!("В индексе Mojang нет {target_key}"))?;
    let mut options: Vec<(i64, String, String)> = Vec::new();
    for (_target, entries) in targets {
        if let Some(items) = entries.as_array() {
            for entry in items {
                let name = entry
                    .get("version")
                    .and_then(|v| v.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let parsed: i64 = name
                    .split(['.', '-', '+'])
                    .next()
                    .and_then(|p| p.parse().ok())
                    .unwrap_or(0);
                let manifest = entry
                    .get("manifest")
                    .and_then(|m| m.get("url"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if parsed > 0 && !manifest.is_empty() {
                    options.push((parsed, name.to_string(), manifest.to_string()));
                }
            }
        }
    }
    let picked = options
        .iter()
        .find(|(m, _, _)| *m == major)
        .or_else(|| {
            options
                .iter()
                .filter(|(m, _, _)| *m >= major)
                .min_by_key(|(m, _, _)| *m)
        })
        .ok_or_else(|| format!("У Mojang нет JRE для Java {major}"))?;
    let (_, name, manifest_url) = picked;
    let manifest = fetch_json(manifest_url).await?;
    let safe_version = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect::<String>();
    let target = targets
        .iter()
        .find(|(_, entries)| {
            entries
                .as_array()
                .map(|items| {
                    items.iter().any(|entry| {
                        entry.get("manifest").and_then(|m| m.get("url")).and_then(Value::as_str)
                            == Some(manifest_url)
                    })
                })
                .unwrap_or(false)
        })
        .map(|(key, _)| key.clone())
        .unwrap_or_else(|| "runtime".into());
    let dest = Paths::get()
        .java
        .join(format!("mojang-{target}-{safe_version}"));

    let files = manifest
        .get("files")
        .and_then(Value::as_object)
        .ok_or("Пустой манифест Java от Mojang")?;
    let mut downloaded = 0u64;
    let total = files.len() as u64;
    for (relative, entry) in files {
        let kind = entry.get("type").and_then(Value::as_str).unwrap_or("file");
        if kind != "file" {
            continue;
        }
        let Some(download) = entry
            .get("downloads")
            .and_then(|d| d.get("raw"))
            .cloned()
        else {
            continue;
        };
        let url = download
            .get("url")
            .and_then(Value::as_str)
            .ok_or("Нет ссылки на файл Java")?;
        let sha1 = download.get("sha1").and_then(Value::as_str);
        let size = download.get("size").and_then(Value::as_u64);
        let target_path = dest.join(relative.replace('/', std::path::MAIN_SEPARATOR_STR));
        download_file(url, &target_path, sha1, size, &format!("Загрузка Java {major}"), |stage_name, done, all| {
            stage(&format!("{stage_name} — {}%", percent(done, all)));
        })
        .await?;
        #[cfg(unix)]
        if entry
            .get("executable")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(
                &target_path,
                std::fs::Permissions::from_mode(0o755),
            );
        }
        downloaded += 1;
        if downloaded % 20 == 0 {
            stage(&format!(
                "Загрузка Java {major} — {}%",
                percent(downloaded, total)
            ));
        }
    }
    let exe = find_java_exes(&dest, 6, &mut Vec::new());
    let _ = exe;
    let mut found = Vec::new();
    find_java_exes(&dest, 6, &mut found);
    let exe = found
        .into_iter()
        .find(|p| is_java_exe(p))
        .ok_or("В JRE от Mojang нет java")?;
    let info = resolve_one(&exe)
        .await
        .ok_or("Загруженная Java не запускается")?;
    let mut info = info;
    info["auto"] = json!(true);
    Ok(info)
}

async fn download_temurin(
    major: i64,
    stage: &mut (dyn FnMut(&str) + Send),
) -> Result<Value, String> {
    let os = if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "mac"
    } else {
        "linux"
    };
    let url = format!(
        "https://api.adoptium.net/v3/assets/latest/{major}/hotspot?architecture=x64&image_type=jre&os={os}&vendor=eclipse"
    );
    let assets = fetch_json(&url).await?;
    let asset = assets
        .as_array()
        .and_then(|items| items.first())
        .ok_or_else(|| format!("Adoptium не предложил Java {major}"))?;
    let package = asset
        .get("binary")
        .and_then(|b| b.get("package"))
        .ok_or("Adoptium не вернул пакет")?;
    let link = package
        .get("link")
        .and_then(Value::as_str)
        .ok_or("Adoptium не вернул ссылку")?;
    let name = package
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("temurin.zip");
    let checksum = package
        .get("checksum")
        .and_then(Value::as_str)
        .unwrap_or("");

    let cache_dir = Paths::get().cache;
    std::fs::create_dir_all(&cache_dir).map_err(|e| e.to_string())?;
    let zip_path = cache_dir.join(name);
    if !zip_path.exists() {
        stage(&format!("Загрузка Java {major} с Adoptium"));
        download_file(link, &zip_path, None, None, &format!("Загрузка Java {major}"), |name, done, all| {
            stage(&format!("{name} — {}%", percent(done, all)));
        })
        .await?;
        if !checksum.is_empty() {
            let bytes = std::fs::read(&zip_path).map_err(|e| e.to_string())?;
            if sha256_bytes(&bytes) != checksum {
                let _ = std::fs::remove_file(&zip_path);
                return Err("Контрольная сумма Java не совпала".into());
            }
        }
    }
    let base = name
        .trim_end_matches(".zip")
        .trim_end_matches(".tar.gz");
    let dest = Paths::get().java.join(base);
    stage(&format!("Распаковка Java {major}"));
    std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    extract_java_archive(&zip_path, &dest)?;
    let mut found = Vec::new();
    find_java_exes(&dest, 6, &mut found);
    let exe = found
        .into_iter()
        .find(|p| is_java_exe(p))
        .ok_or("В архиве Java нет java")?;
    let info = resolve_one(&exe)
        .await
        .ok_or("Распакованная Java не запускается")?;
    let mut info = info;
    info["auto"] = json!(true);
    Ok(info)
}

fn extract_java_archive(archive: &Path, dest: &Path) -> Result<(), String> {
    let name = archive
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if name.ends_with(".zip") {
        return extract_zip_all(archive, dest);
    }
    extract_tar(archive, dest)
}

#[cfg(unix)]
fn extract_tar(archive: &Path, dest: &Path) -> Result<(), String> {
    let status = std::process::Command::new("tar")
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(dest)
        .status()
        .map_err(|e| format!("tar: {e}"))?;
    if !status.success() {
        return Err("Не удалось распаковать архив Java".into());
    }
    Ok(())
}

#[cfg(not(unix))]
fn extract_tar(_archive: &Path, _dest: &Path) -> Result<(), String> {
    Err("Неподдерживаемый формат архива Java".into())
}

fn percent(done: u64, total: u64) -> u64 {
    if total == 0 {
        0
    } else {
        (done.saturating_mul(100) / total).min(100)
    }
}

