use crate::accounts;
use crate::paths::Paths;
use crate::util::{download_file, http};
use serde_json::{json, Value};
use std::path::PathBuf;

pub const AUTH_URL: &str = "https://authserver.ely.by/auth";
pub const AGENT_API: &str = "https://authserver.ely.by/api/authlib-injector";

async fn post_json(url: &str, body: Value) -> Result<(u16, Value), String> {
    let response = http()
        .post(url)
        .header("Accept", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Ely.by: {e}"))?;
    let status = response.status().as_u16();
    let data = response.json::<Value>().await.unwrap_or(json!({}));
    Ok((status, data))
}

fn dashed(id: &str) -> String {
    let clean: String = id.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if clean.len() != 32 {
        return id.to_string();
    }
    format!(
        "{}-{}-{}-{}-{}",
        &clean[0..8],
        &clean[8..12],
        &clean[12..16],
        &clean[16..20],
        &clean[20..32]
    )
}

fn ely_error(data: &Value, fallback: &str) -> String {
    let code = data.get("error").and_then(Value::as_str).unwrap_or("");
    match code {
        "ForbiddenOperationException" => {
            let message = data
                .get("errorMessage")
                .and_then(Value::as_str)
                .unwrap_or("");
            if message.to_lowercase().contains("invalidtoken") {
                "Сессия Ely.by истекла — войдите заново".into()
            } else {
                "Неверный логин или пароль Ely.by".into()
            }
        }
        "IllegalArgumentException" => "Проверьте логин и пароль Ely.by".into(),
        _ => data
            .get("errorMessage")
            .and_then(Value::as_str)
            .map(|text| format!("Ely.by: {text}"))
            .unwrap_or_else(|| fallback.to_string()),
    }
}

pub struct ElySession {
    pub name: String,
    pub uuid: String,
    pub access_token: String,
    pub client_token: String,
}

pub async fn authenticate(username: &str, password: &str) -> Result<ElySession, String> {
    let username = username.trim();
    let password = password.trim();
    if username.is_empty() || password.is_empty() {
        return Err("Введите логин и пароль Ely.by".into());
    }
    let client_token = accounts::global_client_token();
    let (status, data) = post_json(
        &format!("{AUTH_URL}/authenticate"),
        json!({
            "agent": { "name": "Minecraft", "version": 1 },
            "username": username,
            "password": password,
            "clientToken": client_token,
            "requestUser": true
        }),
    )
    .await?;
    if !(200..300).contains(&status) {
        return Err(ely_error(&data, "Не удалось войти в Ely.by"));
    }
    let access_token = data
        .get("accessToken")
        .and_then(Value::as_str)
        .ok_or("Ely.by не вернул accessToken")?
        .to_string();
    let profile = data
        .get("selectedProfile")
        .cloned()
        .or_else(|| {
            data.get("availableProfiles")
                .and_then(Value::as_array)
                .and_then(|items| items.first().cloned())
        })
        .ok_or("У аккаунта Ely.by нет игрового профиля")?;
    let name = profile
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or(username)
        .to_string();
    let uuid_value = profile
        .get("id")
        .and_then(Value::as_str)
        .map(dashed)
        .ok_or("Ely.by не вернул идентификатор профиля")?;
    let client_token = data
        .get("clientToken")
        .and_then(Value::as_str)
        .unwrap_or(&client_token)
        .to_string();
    Ok(ElySession {
        name,
        uuid: uuid_value,
        access_token,
        client_token,
    })
}

pub async fn validate(access_token: &str, client_token: &str) -> bool {
    let response = http()
        .post(format!("{AUTH_URL}/validate"))
        .header("Accept", "application/json")
        .json(&json!({ "accessToken": access_token, "clientToken": client_token }))
        .send()
        .await;
    match response {
        Ok(response) => response.status().as_u16() == 204 || response.status().is_success(),
        Err(_) => false,
    }
}

pub async fn refresh(access_token: &str, client_token: &str) -> Result<ElySession, String> {
    let (status, data) = post_json(
        &format!("{AUTH_URL}/refresh"),
        json!({
            "accessToken": access_token,
            "clientToken": client_token,
            "requestUser": true
        }),
    )
    .await?;
    if !(200..300).contains(&status) {
        return Err(ely_error(
            &data,
            "Сессия Ely.by истекла — войдите в аккаунт заново",
        ));
    }
    let access_token = data
        .get("accessToken")
        .and_then(Value::as_str)
        .ok_or("Ely.by не вернул accessToken")?
        .to_string();
    let profile = data
        .get("selectedProfile")
        .cloned()
        .or_else(|| {
            data.get("availableProfiles")
                .and_then(Value::as_array)
                .and_then(|items| items.first().cloned())
        });
    let (name, uuid_value) = match profile {
        Some(profile) => (
            profile
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            profile.get("id").and_then(Value::as_str).map(dashed),
        ),
        None => (String::new(), None),
    };
    Ok(ElySession {
        name,
        uuid: uuid_value.unwrap_or_default(),
        access_token,
        client_token: client_token.to_string(),
    })
}

/// Validate the stored session, refresh when needed and persist the new token.
pub async fn ensure_valid(account: &Value) -> Result<ElySession, String> {
    let (access_token, _) = accounts::secrets(account);
    let access_token = access_token.ok_or("Нет токена Ely.by — войдите заново")?;
    let client_token = account
        .get("clientToken")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if !client_token.is_empty() && validate(&access_token, &client_token).await {
        return Ok(ElySession {
            name: account
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            uuid: account
                .get("uuid")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            access_token,
            client_token,
        });
    }
    if client_token.is_empty() {
        return Err("Сессия Ely.by истекла — войдите заново".into());
    }
    let session = refresh(&access_token, &client_token).await?;
    accounts::update_tokens(
        account.get("id").and_then(Value::as_str).unwrap_or(""),
        Some(&session.access_token),
        None,
        None,
        if session.name.is_empty() {
            None
        } else {
            Some(&session.name)
        },
        if session.uuid.is_empty() {
            None
        } else {
            Some(&session.uuid)
        },
    )?;
    Ok(ElySession {
        name: if session.name.is_empty() {
            account
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        } else {
            session.name.clone()
        },
        uuid: if session.uuid.is_empty() {
            account
                .get("uuid")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        } else {
            session.uuid.clone()
        },
        ..session
    })
}

/// Download authlib-injector (used to point Minecraft at the Ely.by session server).
pub async fn ensure_agent() -> Result<PathBuf, String> {
    let tools = Paths::get().root.join("tools");
    let marker = tools.join("authlib-injector.version");
    let jar = tools.join("authlib-injector.jar");
    if jar.exists() {
        return Ok(jar);
    }
    let release = crate::util::fetch_json(
        "https://api.github.com/repos/yushijinhun/authlib-injector/releases/latest",
    )
    .await?;
    let tag = release
        .get("tag_name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let asset = release
        .get("assets")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|asset| {
                    asset
                        .get("name")
                        .and_then(Value::as_str)
                        .map(|name| name.starts_with("authlib-injector-") && name.ends_with(".jar"))
                        .unwrap_or(false)
                })
                .cloned()
        })
        .ok_or("Не удалось найти релиз authlib-injector")?;
    let url = asset
        .get("browser_download_url")
        .and_then(Value::as_str)
        .ok_or("Релиз authlib-injector без ссылки")?
        .to_string();
    let digest = asset
        .get("digest")
        .and_then(Value::as_str)
        .and_then(|value| value.strip_prefix("sha256:"))
        .map(|value| value.to_string());
    let size = asset.get("size").and_then(Value::as_u64);
    std::fs::create_dir_all(&tools).map_err(|e| e.to_string())?;
    download_file(
        &url,
        &jar,
        digest.as_deref(),
        size,
        "Загрузка authlib-injector",
        |_, _, _| {},
    )
    .await?;
    let _ = std::fs::write(&marker, format!("{tag}\n{url}"));
    Ok(jar)
}
