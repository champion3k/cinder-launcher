use crate::paths::{read_json, write_json, Paths};
use crate::util::{fetch_json, fetch_text, now_ms};
use serde_json::{json, Value};

const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const FABRIC_META: &str = "https://meta.fabricmc.net/v2";
const QUILT_META: &str = "https://meta.quiltmc.org/v3";

pub async fn get_manifest() -> Result<Value, String> {
    let cache_file = Paths::get().cache.join("version_manifest.json");
    let cached = read_json(&cache_file);
    let cached_at = cached.get("at").and_then(Value::as_i64).unwrap_or(0);
    if now_ms() - cached_at < 10 * 60_000 {
        if let Some(data) = cached.get("data") {
            if data
                .get("versions")
                .and_then(Value::as_array)
                .map(|v| !v.is_empty())
                .unwrap_or(false)
            {
                return Ok(data.clone());
            }
        }
    }
    match fetch_json(MANIFEST_URL).await {
        Ok(data) => {
            let _ = write_json(&cache_file, &json!({ "at": now_ms(), "data": data }));
            Ok(data)
        }
        Err(error) => {
            if let Some(data) = cached.get("data") {
                if data
                    .get("versions")
                    .and_then(Value::as_array)
                    .map(|v| !v.is_empty())
                    .unwrap_or(false)
                {
                    return Ok(data.clone());
                }
            }
            Err(format!(
                "Не удалось получить список версий Minecraft: {error}"
            ))
        }
    }
}

pub async fn list_versions() -> Result<Value, String> {
    let manifest = get_manifest().await?;
    let versions = manifest
        .get("versions")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|v| {
                    json!({
                        "id": v.get("id").cloned().unwrap_or(Value::Null),
                        "type": v.get("type").cloned().unwrap_or(Value::Null),
                        "releaseTime": v.get("releaseTime").cloned().unwrap_or(Value::Null)
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Ok(json!({
        "latest": manifest.get("latest").cloned().unwrap_or(json!({})),
        "versions": versions
    }))
}

pub async fn find_version_meta(mc_version: &str) -> Result<Value, String> {
    let manifest = get_manifest().await?;
    manifest
        .get("versions")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|v| v.get("id").and_then(Value::as_str) == Some(mc_version))
                .cloned()
        })
        .ok_or_else(|| format!("Версия Minecraft {mc_version} не найдена в официальном списке"))
}

pub async fn list_loaders(mc_version: &str, loader: &str) -> Result<Vec<Value>, String> {
    match loader {
        "fabric" => fabric_versions(mc_version).await,
        "quilt" => quilt_versions().await,
        "forge" => forge_versions(mc_version).await,
        "neoforge" => neoforge_versions(mc_version).await,
        _ => Ok(Vec::new()),
    }
}

async fn fabric_versions(mc_version: &str) -> Result<Vec<Value>, String> {
    let data = fetch_json(&format!("{FABRIC_META}/versions/loader/{mc_version}")).await?;
    let mut list: Vec<Value> = Vec::new();
    if let Some(items) = data.as_array() {
        for item in items {
            if let Some(version) = item
                .get("loader")
                .and_then(|l| l.get("version"))
                .and_then(Value::as_str)
            {
                if list
                    .iter()
                    .any(|v| v.get("version").and_then(Value::as_str) == Some(version))
                {
                    continue;
                }
                list.push(json!({
                    "version": version,
                    "stable": item.get("loader").and_then(|l| l.get("stable")).cloned().unwrap_or(json!(false))
                }));
            }
        }
    }
    list.sort_by(|a, b| {
        let sa = a.get("stable").and_then(Value::as_bool).unwrap_or(false);
        let sb = b.get("stable").and_then(Value::as_bool).unwrap_or(false);
        sb.cmp(&sa)
    });
    Ok(list)
}

async fn quilt_versions() -> Result<Vec<Value>, String> {
    let data = fetch_json(&format!("{QUILT_META}/versions/loader")).await?;
    let mut list: Vec<Value> = Vec::new();
    if let Some(items) = data.as_array() {
        for item in items {
            if let Some(version) = item.get("version").and_then(Value::as_str) {
                let stable = !version.contains('-');
                list.push(json!({ "version": version, "stable": stable }));
            }
        }
    }
    list.sort_by(|a, b| {
        let sa = a.get("stable").and_then(Value::as_bool).unwrap_or(false);
        let sb = b.get("stable").and_then(Value::as_bool).unwrap_or(false);
        if sa != sb {
            return sb.cmp(&sa);
        }
        let va = a.get("version").and_then(Value::as_str).unwrap_or("");
        let vb = b.get("version").and_then(Value::as_str).unwrap_or("");
        compare_versions_desc(va, vb)
    });
    Ok(list)
}

fn parse_maven_versions(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<version>") {
        let after = &rest[start + "<version>".len()..];
        if let Some(end) = after.find("</version>") {
            out.push(after[..end].trim().to_string());
            rest = &after[end + "</version>".len()..];
        } else {
            break;
        }
    }
    out
}

fn compare_versions_desc(a: &str, b: &str) -> std::cmp::Ordering {
    let pa: Vec<i64> = a
        .split(['.', '-'])
        .map(|part| part.parse::<i64>().unwrap_or(0))
        .collect();
    let pb: Vec<i64> = b
        .split(['.', '-'])
        .map(|part| part.parse::<i64>().unwrap_or(0))
        .collect();
    for i in 0..pa.len().max(pb.len()) {
        let left = pb.get(i).copied().unwrap_or(0);
        let right = pa.get(i).copied().unwrap_or(0);
        if left != right {
            return left.cmp(&right);
        }
    }
    b.cmp(a)
}

async fn forge_versions(mc_version: &str) -> Result<Vec<Value>, String> {
    let xml = fetch_text(
        "https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml",
    )
    .await?;
    let mut out: Vec<Value> = Vec::new();
    for full in parse_maven_versions(&xml) {
        let prefix = format!("{mc_version}-");
        if !full.starts_with(&prefix) {
            continue;
        }
        let mut rest = full[prefix.len()..].to_string();
        let suffix = format!("-{mc_version}");
        if rest.ends_with(&suffix) {
            rest.truncate(rest.len() - suffix.len());
        }
        if rest.is_empty()
            || out
                .iter()
                .any(|v| v.get("version").and_then(Value::as_str) == Some(rest.as_str()))
        {
            continue;
        }
        out.push(json!({ "version": rest, "maven": full }));
    }
    out.sort_by(|a, b| {
        compare_versions_desc(
            a.get("version").and_then(Value::as_str).unwrap_or(""),
            b.get("version").and_then(Value::as_str).unwrap_or(""),
        )
    });
    Ok(out)
}

fn mc_prefix(mc_version: &str) -> Vec<String> {
    let mut parts: Vec<String> = mc_version.split('.').map(|p| p.to_string()).collect();
    if parts.first().map(|p| p == "1").unwrap_or(false) {
        parts.remove(0);
    }
    parts
}

async fn neoforge_versions(mc_version: &str) -> Result<Vec<Value>, String> {
    if mc_version == "1.20.1" {
        let xml = fetch_text(
            "https://maven.neoforged.net/releases/net/neoforged/forge/maven-metadata.xml",
        )
        .await?;
        let mut out: Vec<Value> = parse_maven_versions(&xml)
            .into_iter()
            .filter(|v| v.starts_with("1.20.1-"))
            .map(|v| json!({ "version": v, "maven": v }))
            .collect();
        out.sort_by(|a, b| {
            compare_versions_desc(
                a.get("version").and_then(Value::as_str).unwrap_or(""),
                b.get("version").and_then(Value::as_str).unwrap_or(""),
            )
        });
        return Ok(out);
    }
    let xml = fetch_text(
        "https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml",
    )
    .await?;
    let prefix = mc_prefix(mc_version);
    let mut out: Vec<Value> = Vec::new();
    for version in parse_maven_versions(&xml) {
        let parts: Vec<&str> = version.split('.').collect();
        if parts.len() < prefix.len() {
            continue;
        }
        let matches = prefix
            .iter()
            .enumerate()
            .all(|(index, expected)| parts.get(index) == Some(&expected.as_str()));
        if !matches {
            continue;
        }
        if prefix.len() == 1 && parts.get(1) != Some(&"0") {
            continue;
        }
        out.push(json!({ "version": version, "maven": version }));
    }
    out.sort_by(|a, b| {
        compare_versions_desc(
            a.get("version").and_then(Value::as_str).unwrap_or(""),
            b.get("version").and_then(Value::as_str).unwrap_or(""),
        )
    });
    Ok(out)
}

pub async fn fabric_profile(mc_version: &str, loader_version: &str) -> Result<Value, String> {
    fetch_json(&format!(
        "{FABRIC_META}/versions/loader/{mc_version}/{loader_version}/profile/json"
    ))
    .await
}

pub async fn quilt_profile(mc_version: &str, loader_version: &str) -> Result<Value, String> {
    fetch_json(&format!(
        "{QUILT_META}/versions/loader/{mc_version}/{loader_version}/profile/json"
    ))
    .await
}

