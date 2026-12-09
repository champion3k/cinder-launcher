use crate::accounts;
use crate::settings;
use crate::util::http;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const AUTHORITY: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
const SCOPES: &str = "XboxLive.signin offline_access";

struct Flow {
    client_id: String,
    device_code: String,
    expires_at: i64,
}

fn flows() -> &'static Mutex<HashMap<String, Flow>> {
    static FLOWS: OnceLock<Mutex<HashMap<String, Flow>>> = OnceLock::new();
    FLOWS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn require_client_id() -> Result<String, String> {
    let client_id = settings::load()
        .get("clientId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if client_id.is_empty() {
        return Err(
            "Нет Azure Client ID. Получите его в регистрации приложения Microsoft и вставьте ID в поле настроек."
                .into(),
        );
    }
    Ok(client_id)
}

async fn request_form(url: &str, body: Vec<(&str, String)>) -> Result<(u16, Value), String> {
    let response = http()
        .post(url)
        .form(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = response.status().as_u16();
    let data = response.json::<Value>().await.unwrap_or(json!({}));
    Ok((status, data))
}

async fn post_json(url: &str, body: Value) -> Result<Value, String> {
    let response = http()
        .post(url)
        .header("Accept", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = response.status();
    let data = response.json::<Value>().await.unwrap_or(json!({}));
    if !status.is_success() {
        let message = data
            .get("Message")
            .or_else(|| data.get("message"))
            .or_else(|| data.get("error"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        return Err(format!("HTTP {} {message}", status.as_u16()));
    }
    Ok(data)
}

pub async fn start_device_login() -> Result<Value, String> {
    let client_id = require_client_id()?;
    let (status, data) = request_form(
        &format!("{AUTHORITY}/devicecode"),
        vec![("client_id", client_id.clone()), ("scope", SCOPES.into())],
    )
    .await?;
    if !(200..300).contains(&status) {
        return Err(microsoft_error(&data, "Не удалось начать вход Microsoft"));
    }
    let flow_id = uuid::Uuid::new_v4().to_string();
    let device_code = data
        .get("device_code")
        .and_then(Value::as_str)
        .ok_or("Microsoft не вернул device_code")?
        .to_string();
    let expires_in = data
        .get("expires_in")
        .and_then(Value::as_i64)
        .unwrap_or(900);
    if let Ok(mut flows) = flows().lock() {
        flows.insert(
            flow_id.clone(),
            Flow {
                client_id,
                device_code,
                expires_at: chrono::Utc::now().timestamp_millis() + expires_in * 1000,
            },
        );
    }
    Ok(json!({
        "flowId": flow_id,
        "userCode": data.get("user_code").cloned().unwrap_or(Value::Null),
        "verificationUri": data.get("verification_uri").cloned().unwrap_or(Value::Null),
        "expiresIn": expires_in,
        "interval": data.get("interval").and_then(Value::as_i64).unwrap_or(5)
    }))
}

pub async fn poll_device_login(flow_id: &str) -> Value {
    let flow = {
        let Ok(mut flows) = flows().lock() else {
            return json!({ "status": "error", "message": "Внутренняя ошибка" });
        };
        flows.remove(flow_id)
    };
    let Some(flow) = flow else {
        return json!({ "status": "error", "message": "Сессия входа не найдена. Начните заново." });
    };
    if chrono::Utc::now().timestamp_millis() > flow.expires_at {
        return json!({ "status": "error", "message": "Код устарел. Начните вход заново." });
    }
    let result = request_form(
        &format!("{AUTHORITY}/token"),
        vec![
            (
                "grant_type",
                "urn:ietf:params:oauth:grant-type:device_code".into(),
            ),
            ("client_id", flow.client_id.clone()),
            ("device_code", flow.device_code.clone()),
        ],
    )
    .await;
    let (_, data) = match result {
        Ok(value) => value,
        Err(error) => return json!({ "status": "error", "message": error }),
    };
    match data.get("error").and_then(Value::as_str) {
        Some("authorization_pending") => {
            if let Ok(mut flows) = flows().lock() {
                flows.insert(flow_id.to_string(), Flow { expires_at: flow.expires_at, ..flow });
            }
            return json!({ "status": "pending", "interval": 5 });
        }
        Some("slow_down") => {
            if let Ok(mut flows) = flows().lock() {
                flows.insert(flow_id.to_string(), Flow { expires_at: flow.expires_at, ..flow });
            }
            return json!({
                "status": "pending",
                "interval": data.get("interval").and_then(Value::as_i64).unwrap_or(10)
            });
        }
        Some(_) => {
            return json!({
                "status": "error",
                "message": microsoft_error(&data, "Вход Microsoft не удался")
            })
        }
        None => {}
    }
    let access_token = match data.get("access_token").and_then(Value::as_str) {
        Some(token) => token.to_string(),
        None => {
            return json!({ "status": "error", "message": "Microsoft не вернул токен" });
        }
    };
    let refresh_token = data
        .get("refresh_token")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    match minecraft_from_microsoft(&access_token).await {
        Ok(profile) => {
            let account = accounts::upsert_msa(
                &profile.name,
                &profile.uuid,
                &profile.access_token,
                Some(&refresh_token),
                &flow.client_id,
            );
            match account {
                Ok(account) => json!({ "status": "done", "account": account }),
                Err(error) => json!({ "status": "error", "message": error }),
            }
        }
        Err(error) => json!({ "status": "error", "message": error }),
    }
}

pub struct FreshToken {
    pub access_token: String,
    pub refresh_token: String,
    pub name: String,
    pub uuid: String,
}

struct ProfileToken {
    access_token: String,
    name: String,
    uuid: String,
}

pub async fn ensure_fresh(account: &Value) -> Result<FreshToken, String> {
    let account_type = account.get("type").and_then(Value::as_str).unwrap_or("");
    if account_type != "msa" {
        return Err("Аккаунт Microsoft не найден".into());
    }
    let (_, refresh) = accounts::secrets(account);
    let client_id = account
        .get("clientId")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_string())
        .map(Ok)
        .unwrap_or_else(require_client_id)?;
    let refresh = refresh.ok_or("Нет refresh-токена. Войдите в аккаунт заново.")?;
    let (status, data) = request_form(
        &format!("{AUTHORITY}/token"),
        vec![
            ("grant_type", "refresh_token".into()),
            ("client_id", client_id),
            ("refresh_token", refresh.clone()),
            ("scope", SCOPES.into()),
        ],
    )
    .await?;
    if !(200..300).contains(&status) || data.get("access_token").is_none() {
        return Err(microsoft_error(
            &data,
            "Не удалось обновить вход Microsoft. Войдите в аккаунт заново.",
        ));
    }
    let access = data
        .get("access_token")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let new_refresh = data
        .get("refresh_token")
        .and_then(Value::as_str)
        .unwrap_or(&refresh)
        .to_string();
    let profile = minecraft_from_microsoft(&access).await?;
    Ok(FreshToken {
        access_token: profile.access_token,
        refresh_token: new_refresh,
        name: profile.name,
        uuid: profile.uuid,
    })
}

async fn minecraft_from_microsoft(ms_token: &str) -> Result<ProfileToken, String> {
    let xbl = post_json(
        "https://user.auth.xboxlive.com/user/authenticate",
        json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={ms_token}")
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT"
        }),
    )
    .await
    .map_err(|e| xbox_error(&e, "Xbox Live отклонил вход"))?;
    let xbl_token = xbl
        .get("Token")
        .and_then(Value::as_str)
        .ok_or("Xbox Live не вернул токен")?
        .to_string();
    let xsts = post_json(
        "https://xsts.auth.xboxlive.com/xsts/authorize",
        json!({
            "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbl_token] },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT"
        }),
    )
    .await
    .map_err(|e| xbox_error(&e, "Xbox Live не выдал доступ к Minecraft"))?;
    let uhs = xsts
        .get("DisplayClaims")
        .and_then(|d| d.get("xui"))
        .and_then(|x| x.get(0))
        .and_then(|x| x.get("uhs"))
        .and_then(Value::as_str)
        .ok_or("Xbox Live не сообщил идентификатор пользователя")?
        .to_string();
    let xsts_token = xsts
        .get("Token")
        .and_then(Value::as_str)
        .ok_or("Xbox Live не вернул токен")?;
    let mc = post_json(
        "https://api.minecraftservices.com/authentication/login_with_xbox",
        json!({ "identityToken": format!("XBL3.0 x={uhs};{xsts_token}") }),
    )
    .await
    .map_err(|e| xbox_error(&e, "Minecraft отклонил вход"))?;
    let mc_token = mc
        .get("access_token")
        .and_then(Value::as_str)
        .ok_or("Minecraft не вернул токен")?
        .to_string();
    let response = http()
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(&mc_token)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        if response.status().as_u16() == 404 {
            return Err("У этой учётной записи Microsoft нет Minecraft: Java Edition".into());
        }
        return Err(format!(
            "Не удалось получить профиль Minecraft (HTTP {})",
            response.status().as_u16()
        ));
    }
    let profile = response
        .json::<Value>()
        .await
        .map_err(|e| e.to_string())?;
    let name = profile
        .get("name")
        .and_then(Value::as_str)
        .ok_or("Minecraft не сообщил ник")?
        .to_string();
    let uuid_value = profile
        .get("id")
        .and_then(Value::as_str)
        .ok_or("Minecraft не сообщил UUID")?
        .to_string();
    Ok(ProfileToken {
        access_token: mc_token,
        name,
        uuid: uuid_value,
    })
}

fn microsoft_error(data: &Value, fallback: &str) -> String {
    let code = data.get("error").and_then(Value::as_str).unwrap_or("");
    match code {
        "invalid_client" => "Неверный Azure Client ID. Проверьте настройки.".into(),
        "unauthorized_client" => {
            "Azure не разрешает вход с этого приложения. Включите «Allow public client flows»."
                .into()
        }
        "expired_token" => "Код устарел. Начните вход заново.".into(),
        "access_denied" => "Вход отменён.".into(),
        _ => data
            .get("error_description")
            .and_then(Value::as_str)
            .map(|text| text.split("\r\n").next().unwrap_or(text).to_string())
            .unwrap_or_else(|| fallback.to_string()),
    }
}

fn xbox_error(error: &str, fallback: &str) -> String {
    if error.contains("2148916233") {
        return "У учётной записи нет профиля Xbox. Создайте его на xbox.com и повторите.".into();
    }
    if error.contains("2148916235") {
        return "Xbox Live недоступен в регионе этой учётной записи.".into();
    }
    if error.contains("2148916238") {
        return "Детская учётная запись: добавьте её в семейную группу Microsoft.".into();
    }
    if error.contains("401") {
        return "Microsoft не разрешил вход в Minecraft. Проверьте аккаунт.".into();
    }
    format!("{fallback}: {error}")
}
