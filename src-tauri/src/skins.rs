use crate::accounts;
use crate::msauth;
use crate::paths::Paths;
use crate::util::now_ms;
use base64::Engine;
use serde_json::{json, Value};
use std::path::Path;

const API: &str = "https://api.minecraftservices.com";

async fn access_token(account: &Value) -> Result<String, String> {
    let fresh = msauth::ensure_fresh(account).await?;
    accounts::update_tokens(
        account.get("id").and_then(Value::as_str).unwrap_or(""),
        Some(&fresh.access_token),
        Some(&fresh.refresh_token),
        Some(now_ms() + 12 * 3600 * 1000),
        Some(&fresh.name),
        Some(&fresh.uuid),
    )?;
    Ok(fresh.access_token)
}

async fn profile(token: &str) -> Result<Value, String> {
    let response = crate::util::http()
        .get(format!("{API}/minecraft/profile"))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        if response.status().as_u16() == 401 {
            return Err("Microsoft-сессия истекла. Войдите заново.".into());
        }
        return Err(format!("Minecraft profile: HTTP {}", response.status()));
    }
    response.json::<Value>().await.map_err(|e| e.to_string())
}

fn public_skin(profile: &Value) -> Value {
    let skins: Vec<Value> = profile
        .get("skins")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|skin| {
                    json!({
                        "id": skin.get("id").cloned().unwrap_or(Value::Null),
                        "state": skin.get("state").cloned().unwrap_or(Value::Null),
                        "url": skin.get("url").cloned().unwrap_or(Value::Null),
                        "variant": skin.get("variant").cloned().unwrap_or(Value::Null)
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let capes: Vec<Value> = profile
        .get("capes")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|cape| {
                    json!({
                        "id": cape.get("id").cloned().unwrap_or(Value::Null),
                        "state": cape.get("state").cloned().unwrap_or(Value::Null),
                        "alias": cape.get("alias").cloned().unwrap_or(Value::Null),
                        "url": cape.get("url").cloned().unwrap_or(Value::Null)
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    json!({
        "offline": false,
        "name": profile.get("name").cloned().unwrap_or(Value::Null),
        "id": profile.get("id").cloned().unwrap_or(Value::Null),
        "skins": skins,
        "capes": capes
    })
}

fn local_preview(account: &Value) -> Option<String> {
    let path = account.get("skinPath").and_then(Value::as_str)?;
    if !Path::new(path).exists() {
        return None;
    }
    let image = image::open(path).ok()?;
    let preview = if image.width() > 320 {
        image.resize(320, u32::MAX, image::imageops::FilterType::Lanczos3)
    } else {
        image
    };
    let mut bytes = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    use image::ImageEncoder;
    encoder
        .write_image(
            preview.as_bytes(),
            preview.width(),
            preview.height(),
            preview.color().into(),
        )
        .ok()?;
    Some(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

pub async fn state(account_id: Option<&str>) -> Result<Value, String> {
    let account_id = account_id.ok_or("Аккаунт не найден")?;
    let account = accounts::get_account(account_id).ok_or("Аккаунт не найден")?;
    if account.get("type").and_then(Value::as_str) == Some("offline") {
        return Ok(json!({
            "offline": true,
            "account": {
                "id": account.get("id").cloned().unwrap_or(Value::Null),
                "name": account.get("name").cloned().unwrap_or(Value::Null)
            },
            "preview": local_preview(&account)
        }));
    }
    let token = access_token(&account).await?;
    let profile = profile(&token).await?;
    Ok(public_skin(&profile))
}

fn validate_png(file: &str) -> Result<Vec<u8>, String> {
    let meta = std::fs::metadata(file).map_err(|e| e.to_string())?;
    if meta.len() > 1024 * 1024 {
        return Err("Файл скина больше 1 МБ".into());
    }
    let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
    if bytes.len() < 8 || bytes[0] != 0x89 || bytes[1] != 0x50 {
        return Err("Нужен PNG-файл скина".into());
    }
    Ok(bytes)
}

pub async fn upload(account_id: &str, file: &str, variant: &str) -> Result<Value, String> {
    let account = accounts::get_account(account_id).ok_or("Аккаунт не найден")?;
    if account.get("type").and_then(Value::as_str) != Some("msa") {
        return Err("Загрузка скина доступна только для аккаунта Microsoft".into());
    }
    let bytes = validate_png(file)?;
    let token = access_token(&account).await?;
    let part = reqwest::multipart::Part::bytes(bytes)
        .file_name("skin.png")
        .mime_str("image/png")
        .map_err(|e| e.to_string())?;
    let form = reqwest::multipart::Form::new()
        .text(
            "variant",
            if variant == "slim" { "slim" } else { "classic" },
        )
        .part("file", part);
    let response = crate::util::http()
        .post(format!("{API}/minecraft/profile/skins"))
        .bearer_auth(&token)
        .multipart(form)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        let status = response.status().as_u16();
        let text = response.text().await.unwrap_or_default();
        let short: String = text.chars().take(160).collect();
        return Err(format!(
            "Minecraft отклонил скин (HTTP {status}){}",
            if short.is_empty() {
                String::new()
            } else {
                format!(": {short}")
            }
        ));
    }
    let profile = profile(&token).await?;
    Ok(public_skin(&profile))
}

pub async fn reset(account_id: &str) -> Result<Value, String> {
    let account = accounts::get_account(account_id).ok_or("Аккаунт не найден")?;
    if account.get("type").and_then(Value::as_str) != Some("msa") {
        return Err("Сброс скина доступен только для аккаунта Microsoft".into());
    }
    let token = access_token(&account).await?;
    let response = crate::util::http()
        .delete(format!("{API}/minecraft/profile/skins/active"))
        .bearer_auth(&token)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !response.status().is_success() && response.status().as_u16() != 204 {
        return Err(format!(
            "Не удалось сбросить скин (HTTP {})",
            response.status().as_u16()
        ));
    }
    let profile = profile(&token).await?;
    Ok(public_skin(&profile))
}

pub async fn cape(account_id: &str, cape_id: Option<&str>) -> Result<Value, String> {
    let account = accounts::get_account(account_id).ok_or("Аккаунт не найден")?;
    if account.get("type").and_then(Value::as_str) != Some("msa") {
        return Err("Плащи доступны только для аккаунта Microsoft".into());
    }
    let token = access_token(&account).await?;
    let url = format!("{API}/minecraft/profile/capes/active");
    let response = match cape_id {
        Some(cape_id) => {
            crate::util::http()
                .put(url)
                .bearer_auth(&token)
                .json(&json!({ "capeId": cape_id }))
                .send()
                .await
        }
        None => {
            crate::util::http()
                .delete(url)
                .bearer_auth(&token)
                .send()
                .await
        }
    }
    .map_err(|e| e.to_string())?;
    if !response.status().is_success() && response.status().as_u16() != 204 {
        return Err(format!(
            "Не удалось выбрать плащ (HTTP {})",
            response.status().as_u16()
        ));
    }
    let profile = profile(&token).await?;
    Ok(public_skin(&profile))
}

pub fn set_offline(account_id: &str, file: &str) -> Result<Value, String> {
    let account = accounts::get_account(account_id).ok_or("Аккаунт не найден")?;
    if account.get("type").and_then(Value::as_str) != Some("offline") {
        return Err("Это не офлайн-аккаунт".into());
    }
    let bytes = validate_png(file)?;
    let dest = Paths::get().skins.join(format!("{account_id}.png"));
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&dest, bytes).map_err(|e| e.to_string())?;
    accounts::update_fields(
        account_id,
        &json!({ "skinPath": dest.to_string_lossy() }),
    )?;
    Ok(json!({
        "offline": true,
        "account": {
            "id": account.get("id").cloned().unwrap_or(Value::Null),
            "name": account.get("name").cloned().unwrap_or(Value::Null)
        },
        "preview": local_preview(&accounts::get_account(account_id).unwrap_or(account))
    }))
}

pub fn texture(account_id: Option<&str>) -> Result<Value, String> {
    let account_id = account_id.ok_or("Аккаунт не найден")?;
    let account = accounts::get_account(account_id).ok_or("Аккаунт не найден")?;
    if account.get("type").and_then(Value::as_str) == Some("offline") {
        if let Some(path) = account.get("skinPath").and_then(Value::as_str) {
            if Path::new(path).exists() {
                let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
                return Ok(json!({
                    "url": format!(
                        "data:image/png;base64,{}",
                        base64::engine::general_purpose::STANDARD.encode(bytes)
                    ),
                    "local": true
                }));
            }
        }
    }
    let key = if account.get("type").and_then(Value::as_str) == Some("msa") {
        account
            .get("uuid")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    } else {
        crate::content::urlencoding(
            account.get("name").and_then(Value::as_str).unwrap_or(""),
        )
    };
    Ok(json!({
        "url": format!("https://minotar.net/skin/{key}"),
        "local": false
    }))
}
