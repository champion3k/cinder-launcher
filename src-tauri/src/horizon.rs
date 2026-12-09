use crate::instances;
use crate::minecraft::{self, Emit};
use crate::paths::Paths;
use crate::runtime;
use crate::stats;
use crate::util::{http, now_iso, now_ms, safe_name, sha256_bytes};
use base64::Engine;
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MIRROR: &str = "https://horizon-mirror.nikitagrimm.de";
const SIGNED_MANIFEST: &str = "https://horizon-mirror.nikitagrimm.de/nightly";
const BUNDLE_NAME: &str = "Horizon-Offline-Windows-x64.zip";
const GAME_ASSET: &str = "horizon-windows-x64.zip";
const RELEASE_TAG: &str = "nightly-2026-11-22-f1bb66f";
const RELEASE_KEYS: [&str; 1] = ["MU4oiIQcCxkZvbwSjjXs7SySCuM6ywRQ3nGaJYZG0gw="];
const PISTON_PACKAGES: &str = "https://piston-meta.mojang.com/v1/packages";
const MAX_BUNDLE: u64 = 160 * 1024 * 1024;
const MAX_GAME_ZIP: u64 = 120 * 1024 * 1024;

struct Build {
    tag: String,
    dir: PathBuf,
    client: PathBuf,
    prepare: PathBuf,
}

pub struct Prepared {
    build: Build,
    resources: PathBuf,
    minecraft: String,
}

fn horizon_root() -> PathBuf {
    Paths::get().root.join("horizon")
}

fn downloads_dir() -> PathBuf {
    horizon_root().join("downloads")
}

fn versions_dir() -> PathBuf {
    horizon_root().join("versions")
}

fn server_jar_path(mc_version: &str) -> PathBuf {
    horizon_root()
        .join("servers")
        .join(mc_version)
        .join("server.jar")
}

fn emit_log(emit: &Emit, line: &str) {
    emit(json!({ "type": "log", "line": line }));
}

fn emit_progress(emit: &Emit, stage: &str, done: u64, total: u64) {
    emit(json!({
        "type": "progress",
        "stage": stage,
        "progress": done,
        "total": total
    }));
}

fn verify_signed_release(tag: &str, sums: &str, signatures: &str) -> Result<(), String> {
    use ed25519_dalek::{Signature, VerifyingKey};
    let engine = base64::engine::general_purpose::STANDARD;
    let message = format!("horizon release {tag}\n{sums}");
    let keys: Vec<VerifyingKey> = RELEASE_KEYS
        .iter()
        .filter_map(|value| {
            let raw = engine.decode(value).ok()?;
            if raw.len() != 32 {
                return None;
            }
            let bytes: [u8; 32] = raw.try_into().ok()?;
            VerifyingKey::from_bytes(&bytes).ok()
        })
        .collect();
    for line in signatures.lines() {
        let Ok(raw) = engine.decode(line.trim()) else {
            continue;
        };
        if raw.len() != 64 {
            continue;
        }
        let Ok(bytes) = <[u8; 64]>::try_from(raw.as_slice()) else {
            continue;
        };
        let signature = Signature::from_bytes(&bytes);
        if keys
            .iter()
            .any(|key| key.verify_strict(message.as_bytes(), &signature).is_ok())
        {
            return Ok(());
        }
    }
    Err("Подпись релиза Horizon не прошла проверку — установка отменена".into())
}

fn checksum_for(sums: &str, filename: &str) -> Option<String> {
    for line in sums.lines() {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next().unwrap_or("").trim_start_matches('*');
        if name == filename && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

async fn fetch_text(url: &str) -> Result<String, String> {
    let response = http()
        .get(url)
        .send()
        .await
        .map_err(|e| format!("{url}: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("{url}: HTTP {}", response.status()));
    }
    response.text().await.map_err(|e| e.to_string())
}

async fn resolve_expected_hash(emit: &Emit) -> Result<String, String> {
    let marker = downloads_dir().join("bundle.sha256");
    let fetched = async {
        let sums_url = format!("{SIGNED_MANIFEST}/SHA256SUMS");
        let signatures_url = format!("{SIGNED_MANIFEST}/SHA256SUMS.v2.sig");
        let (sums, signatures) = tokio::try_join!(
            fetch_text(&sums_url),
            fetch_text(&signatures_url)
        )?;
        verify_signed_release(RELEASE_TAG, &sums, &signatures)?;
        let hash = checksum_for(&sums, GAME_ASSET)
            .ok_or_else(|| format!("В подписанном списке Horizon нет {GAME_ASSET}"))?;
        std::fs::create_dir_all(downloads_dir()).map_err(|e| e.to_string())?;
        let _ = std::fs::write(
            &marker,
            json!({ "hash": hash, "tag": RELEASE_TAG, "at": now_ms() }).to_string(),
        );
        Ok::<String, String>(hash)
    };
    match fetched.await {
        Ok(hash) => Ok(hash),
        Err(error) => {
            if let Ok(text) = std::fs::read_to_string(&marker) {
                if let Ok(saved) = serde_json::from_str::<Value>(&text) {
                    if let Some(hash) = saved
                        .get("hash")
                        .and_then(Value::as_str)
                        .filter(|hash| {
                            hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit())
                        })
                    {
                        emit_log(
                            emit,
                            "Сервер Horizon недоступен, использую ранее проверенную сборку",
                        );
                        return Ok(hash.to_string());
                    }
                }
            }
            Err(error)
        }
    }
}

fn list_builds() -> Vec<(String, PathBuf)> {
    let entries = match std::fs::read_dir(versions_dir()) {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };
    let mut out: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            !name.starts_with('.') && entry.path().is_dir()
        })
        .filter_map(|entry| {
            let dir = entry.path();
            if dir.join("horizon-client.exe").exists() && dir.join("horizon-prepare.exe").exists() {
                Some((entry.file_name().to_string_lossy().to_string(), dir))
            } else {
                None
            }
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out
}

fn build_from_dir(tag: &str, dir: &Path) -> Option<Build> {
    let client = dir.join("horizon-client.exe");
    let prepare = dir.join("horizon-prepare.exe");
    if !client.exists() || !prepare.exists() {
        return None;
    }
    Some(Build {
        tag: tag.to_string(),
        dir: dir.to_path_buf(),
        client,
        prepare,
    })
}

fn find_dir_with(root: &Path, file: &str, depth: i32) -> Option<PathBuf> {
    if root.join(file).exists() {
        return Some(root.to_path_buf());
    }
    if depth <= 0 {
        return None;
    }
    let entries = std::fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if let Some(found) = find_dir_with(&path, file, depth - 1) {
            return Some(found);
        }
    }
    None
}

async fn download_bundle(dest: &Path, emit: &Emit) -> Result<(), String> {
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;
    let stage = "Скачивание Horizon";
    emit_progress(emit, stage, 0, 0);
    let response = http()
        .get(format!("{MIRROR}/{BUNDLE_NAME}"))
        .send()
        .await
        .map_err(|e| format!("Скачивание Horizon не удалось: {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Скачивание Horizon не удалось (HTTP {})",
            response.status()
        ));
    }
    let total = response.content_length().unwrap_or(0);
    if total > MAX_BUNDLE {
        return Err("Файл Horizon больше ожидаемого размера".into());
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let part = dest.with_extension("zip.part");
    let mut file = tokio::fs::File::create(&part)
        .await
        .map_err(|e| e.to_string())?;
    let mut received: u64 = 0;
    let mut last = std::time::Instant::now();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        received += chunk.len() as u64;
        if last.elapsed() >= Duration::from_millis(200) {
            last = std::time::Instant::now();
            emit_progress(emit, stage, received, total);
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    if received < 1024 * 1024 {
        let _ = tokio::fs::remove_file(&part).await;
        return Err("Скачанный пакет Horizon слишком мал".into());
    }
    tokio::fs::rename(&part, dest)
        .await
        .map_err(|e| e.to_string())?;
    emit_progress(emit, stage, received, total.max(received));
    Ok(())
}

fn read_zip_entry(path: &Path, suffix: &str, limit: u64) -> Result<Vec<u8>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut found = None;
    for index in 0..zip.len() {
        let entry = zip.by_index(index).map_err(|e| e.to_string())?;
        if entry.name().replace('\\', "/").ends_with(suffix) {
            found = Some(index);
            break;
        }
    }
    let index = found.ok_or_else(|| format!("В архиве Horizon нет {suffix}"))?;
    let mut entry = zip.by_index(index).map_err(|e| e.to_string())?;
    if entry.size() > limit {
        return Err(format!("Файл {suffix} в архиве Horizon слишком большой"));
    }
    let mut out = Vec::new();
    entry.read_to_end(&mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

fn unpack_build(game_zip: &Path, hash: &str, emit: &Emit) -> Result<Build, String> {
    emit_progress(emit, "Распаковка Horizon", 0, 0);
    let tag = format!("nightly-{}", &hash[..12]);
    let final_dir = versions_dir().join(&tag);
    if let Some(build) = build_from_dir(&tag, &final_dir) {
        return Ok(build);
    }
    let tmp = versions_dir().join(format!(".{tag}.unpacking"));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;

    let file = std::fs::File::open(game_zip).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut prefix = None;
    for index in 0..zip.len() {
        let entry = zip.by_index(index).map_err(|e| e.to_string())?;
        let name = entry.name().replace('\\', "/");
        if let Some(pos) = name.find("horizon-client.exe") {
            let candidate = name[..pos].to_string();
            if candidate.is_empty() || candidate.ends_with('/') {
                prefix = Some(candidate);
                break;
            }
        }
    }
    let prefix = prefix.ok_or("В архиве Horizon нет horizon-client.exe")?;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|e| e.to_string())?;
        let name = entry.name().replace('\\', "/");
        if entry.is_dir() || !name.starts_with(&prefix) {
            continue;
        }
        let rel = &name[prefix.len()..];
        if rel.is_empty() {
            continue;
        }
        let rel_path = PathBuf::from(rel);
        if rel_path.is_absolute() || rel.contains("..") {
            return Err("Небезопасный путь в архиве Horizon".into());
        }
        let dest = tmp.join(&rel_path);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = std::fs::File::create(&dest).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
    }
    drop(zip);
    let top = find_dir_with(&tmp, "horizon-client.exe", 3)
        .ok_or("В архиве Horizon нет horizon-client.exe")?;
    let _ = std::fs::write(top.join(".installed"), "");
    let _ = std::fs::write(top.join(".sha256"), hash);
    let _ = std::fs::remove_dir_all(&final_dir);
    std::fs::rename(&top, &final_dir).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&tmp);
    emit_progress(emit, "Распаковка Horizon", 1, 1);
    build_from_dir(&tag, &final_dir).ok_or("Сборка Horizon не распаковалась".into())
}

async fn ensure_build(emit: &Emit) -> Result<Build, String> {
    if let Some((tag, dir)) = list_builds().first() {
        if let Some(build) = build_from_dir(tag, dir) {
            return Ok(build);
        }
    }
    std::fs::create_dir_all(downloads_dir()).map_err(|e| e.to_string())?;
    let expected = resolve_expected_hash(emit).await?;
    let bundle = downloads_dir().join(BUNDLE_NAME);
    if !bundle.exists() || bundle.metadata().map(|m| m.len()).unwrap_or(0) < 1024 * 1024 {
        download_bundle(&bundle, emit).await?;
    }
    emit_progress(emit, "Проверка подписи Horizon", 0, 1);
    let sums = String::from_utf8_lossy(&read_zip_entry(
        &bundle,
        "game-SHA256SUMS",
        16 * 1024,
    )?)
    .to_string();
    let signatures = String::from_utf8_lossy(&read_zip_entry(
        &bundle,
        "game-SHA256SUMS.sig",
        16 * 1024,
    )?)
    .to_string();
    verify_signed_release("nightly", &sums, &signatures)?;
    let inner_hash =
        checksum_for(&sums, GAME_ASSET).ok_or_else(|| format!("В наборе Horizon нет {GAME_ASSET}"))?;
    if inner_hash != expected {
        return Err("Резервный пакет содержит другую сборку Horizon".into());
    }
    let game_zip_bytes = read_zip_entry(&bundle, GAME_ASSET, MAX_GAME_ZIP)?;
    if sha256_bytes(&game_zip_bytes) != inner_hash {
        return Err("Контрольная сумма игрового архива Horizon не совпала".into());
    }
    let game_zip = downloads_dir().join(GAME_ASSET);
    std::fs::write(&game_zip, game_zip_bytes).map_err(|e| e.to_string())?;
    emit_progress(emit, "Проверка подписи Horizon", 1, 1);
    unpack_build(&game_zip, &expected, emit)
}

async fn run_collect(exe: &Path, args: &[&str], timeout: Duration) -> Result<(i32, String), String> {
    let mut command = tokio::process::Command::new(exe);
    command.args(args);
    #[cfg(windows)]
    {
        command.creation_flags(0x08000000);
    }
    let output = tokio::time::timeout(timeout, command.output())
        .await
        .map_err(|_| "horizon-prepare не ответил вовремя".to_string())?
        .map_err(|e| e.to_string())?;
    Ok((
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
    ))
}

async fn prepare_info(build: &Build) -> Result<Value, String> {
    let (code, out) = run_collect(
        &build.prepare,
        &["--launch-api"],
        Duration::from_secs(120),
    )
    .await?;
    if code != 0 {
        return Err(format!("horizon-prepare --launch-api: код {code}"));
    }
    let info: Value = serde_json::from_str(&out)
        .map_err(|_| "Неожиданный ответ horizon-prepare --launch-api".to_string())?;
    let launch_api = info
        .get("launch_api")
        .and_then(Value::as_str)
        .unwrap_or("");
    if !launch_api.starts_with("0.1.") {
        return Err(format!(
            "Horizon требует Launch API {launch_api}, лаунчер поддерживает 0.1.x"
        ));
    }
    let minecraft = info
        .get("minecraft")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or("horizon-prepare не назвал версию Minecraft")?;
    let _ = minecraft;
    if info.get("java_major").and_then(Value::as_i64).is_none() {
        return Err("horizon-prepare не назвал версию Java".into());
    }
    Ok(info)
}

async fn resources_ready(build: &Build, resources: &Path) -> bool {
    run_collect(
        &build.prepare,
        &[
            "--check",
            "--output",
            &resources.to_string_lossy(),
        ],
        Duration::from_secs(120),
    )
    .await
    .map(|(code, _)| code == 0)
    .unwrap_or(false)
}

fn read_lock(build_dir: &Path, version: &str) -> Option<Value> {
    let text = std::fs::read_to_string(build_dir.join("research-lock.json")).ok()?;
    let lock: Value = serde_json::from_str(&text).ok()?;
    let mc = lock.get("minecraft")?;
    if mc.get("version").and_then(Value::as_str) != Some(version) {
        return None;
    }
    for key in ["manifest_sha1", "client_sha1", "server_sha1"] {
        let value = mc.get(key).and_then(Value::as_str).unwrap_or("");
        if value.len() != 40 || !value.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
    }
    Some(mc.clone())
}

fn sha1_file(path: &Path) -> Option<String> {
    crate::util::sha1_file(path)
}

async fn ensure_minecraft_files(
    info: &Value,
    build: &Build,
    emit: &Emit,
) -> Result<(String, PathBuf, i64), String> {
    let version = info
        .get("minecraft")
        .and_then(Value::as_str)
        .ok_or("Horizon не назвал версию Minecraft")?
        .to_string();
    let java_major = info
        .get("java_major")
        .and_then(Value::as_i64)
        .unwrap_or(21);
    let root = Paths::get().minecraft;
    let lock = read_lock(&build.dir, &version)
        .ok_or_else(|| format!("В сборке Horizon нет проверочных данных для Minecraft {version}"))?;
    let manifest_sha1 = lock.get("manifest_sha1").and_then(Value::as_str).unwrap_or("");
    let client_sha1 = lock.get("client_sha1").and_then(Value::as_str).unwrap_or("");
    let server_sha1 = lock.get("server_sha1").and_then(Value::as_str).unwrap_or("");

    let version_dir = root.join("versions").join(&version);
    let json_path = version_dir.join(format!("{version}.json"));
    let mut pinned = None;
    if json_path.exists() {
        if sha1_file(&json_path).as_deref() == Some(manifest_sha1) {
            pinned = std::fs::read_to_string(&json_path).ok();
        }
    }
    if pinned.is_none() {
        emit_progress(
            emit,
            &format!("Получение описания Minecraft {version}"),
            0,
            0,
        );
        let url = format!("{PISTON_PACKAGES}/{manifest_sha1}/{version}.json");
        let response = http()
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Mojang: {e}"))?;
        if !response.status().is_success() {
            return Err(format!(
                "Mojang не отдал версию {version} (HTTP {})",
                response.status()
            ));
        }
        let bytes = response
            .bytes()
            .await
            .map_err(|e| e.to_string())?
            .to_vec();
        if crate::util::sha1_bytes(&bytes) != manifest_sha1 {
            return Err("Описание версии Minecraft не совпало с подписанным Horizon".into());
        }
        std::fs::create_dir_all(&version_dir).map_err(|e| e.to_string())?;
        std::fs::write(&json_path, &bytes).map_err(|e| e.to_string())?;
        pinned = Some(String::from_utf8_lossy(&bytes).to_string());
    }
    let pinned = pinned.unwrap_or_default();
    let meta: Value = serde_json::from_str(&pinned).map_err(|e| e.to_string())?;
    if meta
        .get("downloads")
        .and_then(|d| d.get("client"))
        .and_then(|c| c.get("sha1"))
        .and_then(Value::as_str)
        != Some(client_sha1)
    {
        return Err("Клиент Minecraft у Mojang изменился — дождитесь новой сборки Horizon".into());
    }
    if meta
        .get("downloads")
        .and_then(|d| d.get("server"))
        .and_then(|c| c.get("sha1"))
        .and_then(Value::as_str)
        != Some(server_sha1)
    {
        return Err("Сервер Minecraft у Mojang изменился — дождитесь новой сборки Horizon".into());
    }

    emit_progress(
        emit,
        &format!("Загрузка клиента Minecraft {version}"),
        0,
        0,
    );
    let client = meta
        .get("downloads")
        .and_then(|d| d.get("client"))
        .cloned()
        .ok_or("Нет клиента Minecraft")?;
    crate::util::download_file(
        client.get("url").and_then(Value::as_str).unwrap_or(""),
        &version_dir.join(format!("{version}.jar")),
        Some(client_sha1),
        client.get("size").and_then(Value::as_u64),
        &format!("Загрузка клиента Minecraft {version}"),
        |name, done, total| emit_progress(emit, name, done, total),
    )
    .await?;
    let server = meta
        .get("downloads")
        .and_then(|d| d.get("server"))
        .cloned()
        .ok_or("Нет сервера Minecraft")?;
    crate::util::download_file(
        server.get("url").and_then(Value::as_str).unwrap_or(""),
        &server_jar_path(&version),
        Some(server_sha1),
        server.get("size").and_then(Value::as_u64),
        &format!("Загрузка сервера Minecraft {version}"),
        |name, done, total| emit_progress(emit, name, done, total),
    )
    .await?;

    emit_progress(
        emit,
        "Проверка библиотек и ресурсов Minecraft",
        0,
        0,
    );
    let resolved = minecraft::resolve_version(&root, &version)?;
    minecraft::install_dependencies(&root, &resolved, emit).await?;
    Ok((version, root, java_major))
}

async fn ensure_jdk(
    major: i64,
    explicit: &str,
    emit: &Emit,
) -> Result<PathBuf, String> {
    let check_jdk = |info: &Value| -> Option<PathBuf> {
        let path = PathBuf::from(info.get("path")?.as_str()?);
        let home = path.parent()?.parent()?.to_path_buf();
        if home.join("bin").join("javac.exe").exists() {
            Some(home)
        } else {
            None
        }
    };
    if !explicit.trim().is_empty() {
        let info = crate::java::ensure(major, Some(explicit), &mut |stage| {
            emit_progress(emit, stage, 0, 0)
        })
        .await?;
        return check_jdk(&info).ok_or_else(|| {
            "Указанная Java не содержит javac.exe. Выберите JDK 25.".to_string()
        });
    }
    let list = crate::java::scan(false).await;
    for info in &list {
        if info.get("majorVersion").and_then(Value::as_i64) == Some(major) {
            if let Some(home) = check_jdk(info) {
                return Ok(home);
            }
        }
    }
    let info = crate::java::ensure(major, None, &mut |stage| {
        emit_progress(emit, stage, 0, 0)
    })
    .await?;
    check_jdk(&info).ok_or_else(|| {
        format!("Для подготовки Horizon нужен JDK {major} с javac.exe. Укажите JDK в настройках сборки.")
    })
}

async fn run_prepare(
    build: &Build,
    server_jar: &Path,
    minecraft_dir: &Path,
    java_home: &Path,
    resources: &Path,
    emit: &Emit,
) -> Result<(), String> {
    let mut command = tokio::process::Command::new(&build.prepare);
    command
        .args([
            "--prepare",
            "--server-jar",
            &server_jar.to_string_lossy(),
            "--minecraft-dir",
            &minecraft_dir.to_string_lossy(),
            "--java-home",
            &java_home.to_string_lossy(),
            "--output",
            &resources.to_string_lossy(),
            "--complete",
            "--progress",
            "json",
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        command.creation_flags(0x08000000);
    }
    emit_progress(emit, "Подготовка ресурсов Horizon", 0, 0);
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let stdout = child.stdout.take().ok_or("Нет вывода horizon-prepare")?;
    let mut stderr = child.stderr.take();
    let mut lines = tokio::io::BufReader::new(stdout).lines();
    let mut last_error: Option<String> = None;
    let mut stderr_text = String::new();
    use tokio::io::AsyncBufReadExt;
    while let Ok(Some(line)) = lines.next_line().await {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if let Some(error) = value.get("error").and_then(Value::as_str) {
            last_error = Some(error.to_string());
        }
        let fraction = value.get("fraction").and_then(Value::as_f64);
        let message = value.get("message").and_then(Value::as_str).unwrap_or("");
        emit_progress(
            emit,
            &if message.is_empty() {
                "Подготовка ресурсов Horizon".to_string()
            } else {
                format!("Подготовка ресурсов Horizon: {message}")
            },
            fraction.map(|f| (f * 100.0).round() as u64).unwrap_or(0),
            if fraction.is_some() { 100 } else { 0 },
        );
    }
    if let Some(stderr) = stderr.as_mut() {
        use tokio::io::AsyncReadExt;
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text).await;
        stderr_text = text;
    }
    let status = child.wait().await.map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        let tail: String = stderr_text
            .chars()
            .rev()
            .take(500)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        Err(format!(
            "Подготовка ресурсов Horizon не удалась: {}",
            last_error.unwrap_or_else(|| {
                if tail.trim().is_empty() {
                    format!("код {}", status.code().unwrap_or(-1))
                } else {
                    tail.trim().to_string()
                }
            })
        ))
    }
}

pub async fn prepare(inst: &Value, emit: &Emit) -> Result<Prepared, String> {
    if !cfg!(windows) {
        return Err("Horizon в этом лаунчере поддерживается только на Windows".into());
    }
    let build = ensure_build(emit).await?;
    let info = prepare_info(&build).await?;
    let horizon_version = info
        .get("horizon")
        .and_then(Value::as_str)
        .unwrap_or("");
    emit_progress(emit, &format!("Horizon {horizon_version}"), 0, 0);
    let (minecraft_version, root, _) = ensure_minecraft_files(&info, &build, emit).await?;
    let java_major = info
        .get("java_major")
        .and_then(Value::as_i64)
        .unwrap_or(21);
    let explicit = inst
        .get("javaPath")
        .and_then(Value::as_str)
        .unwrap_or("");
    let java_home = ensure_jdk(java_major, explicit, emit).await?;
    let resources = build
        .dir
        .join(".local")
        .join("horizon-client")
        .join(&minecraft_version);
    if !resources_ready(&build, &resources).await {
        run_prepare(
            &build,
            &server_jar_path(&minecraft_version),
            &root,
            &java_home,
            &resources,
            emit,
        )
        .await?;
        if !resources_ready(&build, &resources).await {
            return Err("Horizon не подтвердил готовность ресурсов после подготовки".into());
        }
    }
    emit_progress(emit, "Horizon готов", 1, 1);
    Ok(Prepared {
        build,
        resources,
        minecraft: minecraft_version,
    })
}

pub async fn install(inst: &Value, id: &str, emit: &Emit) -> Result<Value, String> {
    let prepared = prepare(inst, emit).await?;
    let version_id = format!("horizon-{}", prepared.build.tag);
    let updated = instances::update(
        id,
        &json!({
            "installed": true,
            "mcVersion": prepared.minecraft,
            "versionId": version_id
        }),
    )?;
    emit_progress(emit, "Готово", 1, 1);
    Ok(updated)
}

pub struct HorizonAuth<'a> {
    pub online: bool,
    pub name: &'a str,
    pub uuid: &'a str,
    pub access_token: &'a str,
    pub server: Option<(String, i64)>,
}

pub async fn launch(
    inst: &Value,
    id: &str,
    emit: &Emit,
    auth: HorizonAuth<'_>,
    options: &Value,
    game_dir: &Path,
) -> Result<Value, String> {
    let prepared = prepare(inst, emit).await?;
    std::fs::create_dir_all(game_dir).map_err(|e| e.to_string())?;
    let instance_name = inst
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("instance");
    let log_file = Paths::get()
        .logs
        .join(format!("{}.log", safe_name(instance_name)));
    let _ = std::fs::create_dir_all(Paths::get().logs);
    let _ = std::fs::write(
        &log_file,
        format!("=== {} {} ===\n", now_iso(), instance_name),
    );

    let mut args: Vec<String> = vec![
        "--resources".into(),
        prepared.resources.to_string_lossy().to_string(),
        "--game-dir".into(),
        game_dir.to_string_lossy().to_string(),
        "--home".into(),
        game_dir.to_string_lossy().to_string(),
        "--width".into(),
        "1280".into(),
        "--height".into(),
        "720".into(),
    ];
    if auth.online {
        args.push("--session-stdin".into());
    } else {
        args.push("--name".into());
        args.push(auth.name.to_string());
    }
    let server = options
        .get("server")
        .and_then(|s| s.get("host"))
        .and_then(Value::as_str)
        .map(|host| {
            (
                host.to_string(),
                options
                    .get("server")
                    .and_then(|s| s.get("port"))
                    .and_then(Value::as_i64)
                    .unwrap_or(25565),
            )
        })
        .or(auth.server);
    if let Some((host, port)) = &server {
        if !host.is_empty() {
            args.push("--quickPlayMultiplayer".into());
            args.push(format!("{host}:{port}"));
        }
    }

    emit_progress(emit, "Запуск Horizon", 0, 0);
    let mut command = tokio::process::Command::new(&prepared.build.client);
    command
        .args(&args)
        .current_dir(&prepared.build.dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        command.creation_flags(0x08000000);
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("Не удалось запустить Horizon: {e}"))?;
    let pid = child.id().unwrap_or(0);
    if let Some(mut stdin) = child.stdin.take() {
        use tokio::io::AsyncWriteExt;
        let payload = if auth.online {
            json!({
                "name": auth.name,
                "uuid": auth.uuid,
                "access_token": auth.access_token,
                "user_type": "msa"
            })
            .to_string()
        } else {
            String::new()
        };
        let _ = stdin.write_all(payload.as_bytes()).await;
        let _ = stdin.shutdown().await;
    }
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    runtime::register(id, child, pid);
    stats::mark_launch(id)?;
    instances::update(id, &json!({ "lastPlayed": now_iso() }))?;
    emit(json!({ "type": "status", "status": "running", "pid": pid }));
    crate::discord::set_presence(
        instance_name,
        &format!("Horizon · {}", prepared.minecraft),
    );
    if let Some(stdout) = stdout {
        minecraft::spawn_log_reader(stdout, log_file.clone(), false, emit.clone());
    }
    if let Some(stderr) = stderr {
        minecraft::spawn_log_reader(stderr, log_file, true, emit.clone());
    }
    runtime::monitor(id.to_string(), pid, game_dir.to_path_buf());
    Ok(json!({ "pid": pid }))
}

