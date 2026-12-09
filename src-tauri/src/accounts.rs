use crate::paths::{read_json, write_json, Paths};
use crate::util::now_iso;
use base64::Engine;
use serde_json::{json, Value};

pub fn encode_secret(value: &str) -> Value {
    if value.is_empty() {
        return Value::Null;
    }
    let protected = dpapi(value.as_bytes(), true);
    match protected {
        Some(bytes) => {
            let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
            Value::String(format!("enc:{encoded}"))
        }
        None => {
            let encoded =
                base64::engine::general_purpose::STANDARD.encode(value.as_bytes());
            Value::String(format!("raw:{encoded}"))
        }
    }
}

pub fn decode_secret(value: Option<&Value>) -> Option<String> {
    let text = value?.as_str()?;
    if let Some(rest) = text.strip_prefix("enc:") {
        let bytes = base64::engine::general_purpose::STANDARD.decode(rest).ok()?;
        let plain = dpapi(&bytes, false)?;
        return String::from_utf8(plain).ok();
    }
    if let Some(rest) = text.strip_prefix("raw:") {
        let bytes = base64::engine::general_purpose::STANDARD.decode(rest).ok()?;
        return String::from_utf8(bytes).ok();
    }
    None
}

#[cfg(windows)]
fn dpapi(data: &[u8], protect: bool) -> Option<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN,
    };

    let mut input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        if protect {
            CryptProtectData(
                &mut input,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &mut input,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
    };
    if ok == 0 {
        return None;
    }
    let result = unsafe {
        std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec()
    };
    unsafe {
        LocalFree(output.pbData as *mut _);
    }
    Some(result)
}

#[cfg(not(windows))]
fn dpapi(_data: &[u8], _protect: bool) -> Option<Vec<u8>> {
    None
}

pub fn load() -> Value {
    let mut store = read_json(&Paths::get().accounts);
    if !store.is_object() {
        store = json!({ "accounts": [], "selected": null });
    }
    if !store.get("accounts").map(Value::is_array).unwrap_or(false) {
        store["accounts"] = json!([]);
    }
    if !store.get("selected").is_some() {
        store["selected"] = Value::Null;
    }
    store
}

fn save(store: &Value) -> Result<(), String> {
    write_json(&Paths::get().accounts, store)
}

fn public_account(account: &Value) -> Value {
    json!({
        "id": account.get("id").cloned().unwrap_or(Value::Null),
        "type": account.get("type").cloned().unwrap_or(Value::Null),
        "name": account.get("name").cloned().unwrap_or(Value::Null),
        "uuid": account.get("uuid").cloned().unwrap_or(Value::Null),
        "clientId": account.get("clientId").cloned().unwrap_or(Value::Null),
        "createdAt": account.get("createdAt").cloned().unwrap_or(Value::Null)
    })
}

pub fn list_accounts() -> Vec<Value> {
    load()
        .get("accounts")
        .and_then(Value::as_array)
        .map(|items| items.iter().map(public_account).collect())
        .unwrap_or_default()
}

pub fn selected_id() -> Option<String> {
    load()
        .get("selected")
        .and_then(Value::as_str)
        .map(|value| value.to_string())
}

pub fn select(id: &str) -> Result<Vec<Value>, String> {
    let mut store = load();
    let exists = store
        .get("accounts")
        .and_then(Value::as_array)
        .map(|items| items.iter().any(|a| a.get("id").and_then(Value::as_str) == Some(id)))
        .unwrap_or(false);
    if !exists {
        return Err("Аккаунт не найден".into());
    }
    store["selected"] = Value::String(id.to_string());
    save(&store)?;
    Ok(list_accounts())
}

pub fn remove(id: &str) -> Result<Vec<Value>, String> {
    let mut store = load();
    let accounts = store
        .get_mut("accounts")
        .and_then(Value::as_array_mut)
        .cloned()
        .unwrap_or_default();
    let remaining: Vec<Value> = accounts
        .into_iter()
        .filter(|a| a.get("id").and_then(Value::as_str) != Some(id))
        .collect();
    let new_selected = if selected_id().as_deref() == Some(id) {
        remaining
            .first()
            .and_then(|a| a.get("id").and_then(Value::as_str))
            .map(|value| Value::String(value.to_string()))
            .unwrap_or(Value::Null)
    } else {
        store.get("selected").cloned().unwrap_or(Value::Null)
    };
    store["accounts"] = Value::Array(remaining);
    store["selected"] = new_selected;
    save(&store)?;
    Ok(list_accounts())
}

pub fn add_offline(name: &str) -> Result<Value, String> {
    let username = name.trim();
    let valid = username.len() >= 3
        && username.len() <= 16
        && username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !valid {
        return Err(
            "Ник: 3–16 символов, латинские буквы, цифры и подчёркивание".into(),
        );
    }
    let mut store = load();
    let duplicate = store
        .get("accounts")
        .and_then(Value::as_array)
        .map(|items| {
            items.iter().any(|a| {
                a.get("type").and_then(Value::as_str) == Some("offline")
                    && a.get("name")
                        .and_then(Value::as_str)
                        .map(|value| value.eq_ignore_ascii_case(username))
                        .unwrap_or(false)
            })
        })
        .unwrap_or(false);
    if duplicate {
        return Err("Офлайн-аккаунт с таким ником уже есть".into());
    }
    let account = json!({
        "id": uuid::Uuid::new_v4().to_string(),
        "type": "offline",
        "name": username,
        "uuid": offline_uuid(username),
        "accessToken": encode_secret(&uuid::Uuid::new_v4().to_string()),
        "createdAt": now_iso()
    });
    store["accounts"]
        .as_array_mut()
        .ok_or("Некорректный accounts.json")?
        .push(account.clone());
    store["selected"] = account
        .get("id")
        .cloned()
        .ok_or("Некорректный аккаунт")?;
    save(&store)?;
    Ok(public_account(&account))
}

/// Stable per-launcher clientToken for Ely.by sessions (stored at the root of accounts.json).
pub fn global_client_token() -> String {
    let mut store = load();
    if let Some(value) = store.get("clientToken").and_then(Value::as_str) {
        if !value.is_empty() {
            return value.to_string();
        }
    }
    let token = uuid::Uuid::new_v4().to_string();
    store["clientToken"] = Value::String(token.clone());
    if save(&store).is_err() {
        // The token still works for this session even if the disk write failed.
    }
    token
}

pub fn upsert_ely(
    name: &str,
    uuid_value: &str,
    access_token: &str,
    client_token: &str,
) -> Result<Value, String> {
    let mut store = load();
    let accounts = store
        .get_mut("accounts")
        .and_then(Value::as_array_mut)
        .ok_or("Некорректный accounts.json")?;
    let existing = accounts.iter_mut().find(|a| {
        a.get("type").and_then(Value::as_str) == Some("ely")
            && a.get("uuid").and_then(Value::as_str) == Some(uuid_value)
    });
    let account = match existing {
        Some(account) => {
            account["name"] = Value::String(name.to_string());
            account["accessToken"] = encode_secret(access_token);
            account["clientToken"] = Value::String(client_token.to_string());
            account["updatedAt"] = Value::String(now_iso());
            account.clone()
        }
        None => {
            let account = json!({
                "id": uuid::Uuid::new_v4().to_string(),
                "type": "ely",
                "name": name,
                "uuid": uuid_value,
                "accessToken": encode_secret(access_token),
                "clientToken": client_token,
                "createdAt": now_iso()
            });
            accounts.push(account.clone());
            account
        }
    };
    store["selected"] = account.get("id").cloned().unwrap_or(Value::Null);
    save(&store)?;
    Ok(public_account(&account))
}

pub fn upsert_msa(
    name: &str,
    uuid_value: &str,
    access_token: &str,
    refresh_token: Option<&str>,
    client_id: &str,
) -> Result<Value, String> {
    let mut store = load();
    let accounts = store
        .get_mut("accounts")
        .and_then(Value::as_array_mut)
        .ok_or("Некорректный accounts.json")?;
    let existing = accounts.iter_mut().find(|a| {
        a.get("type").and_then(Value::as_str) == Some("msa")
            && a.get("uuid").and_then(Value::as_str) == Some(uuid_value)
    });
    let account = match existing {
        Some(account) => {
            account["name"] = Value::String(name.to_string());
            account["accessToken"] = encode_secret(access_token);
            if let Some(refresh) = refresh_token {
                account["refreshToken"] = encode_secret(refresh);
            }
            account["clientId"] = Value::String(client_id.to_string());
            account["updatedAt"] = Value::String(now_iso());
            account.clone()
        }
        None => {
            let account = json!({
                "id": uuid::Uuid::new_v4().to_string(),
                "type": "msa",
                "name": name,
                "uuid": uuid_value,
                "accessToken": encode_secret(access_token),
                "refreshToken": refresh_token.map(|value| encode_secret(value)).unwrap_or(Value::Null),
                "clientId": client_id,
                "createdAt": now_iso()
            });
            accounts.push(account.clone());
            account
        }
    };
    let id = account.get("id").cloned().unwrap_or(Value::Null);
    store["selected"] = id;
    save(&store)?;
    Ok(public_account(&account))
}

pub fn get_account(id: &str) -> Option<Value> {
    load()
        .get("accounts")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|a| a.get("id").and_then(Value::as_str) == Some(id))
                .cloned()
        })
}

pub fn selected_account() -> Option<Value> {
    let selected = selected_id()?;
    get_account(&selected)
}

pub fn update_tokens(
    id: &str,
    access_token: Option<&str>,
    refresh_token: Option<&str>,
    expires_at: Option<i64>,
    name: Option<&str>,
    uuid_value: Option<&str>,
) -> Result<(), String> {
    let mut store = load();
    let accounts = store
        .get_mut("accounts")
        .and_then(Value::as_array_mut)
        .ok_or("Некорректный accounts.json")?;
    let account = accounts
        .iter_mut()
        .find(|a| a.get("id").and_then(Value::as_str) == Some(id))
        .ok_or("Аккаунт не найден")?;
    if let Some(token) = access_token {
        account["accessToken"] = encode_secret(token);
    }
    if let Some(token) = refresh_token {
        account["refreshToken"] = encode_secret(token);
    }
    if let Some(value) = expires_at {
        account["expiresAt"] = json!(value);
    }
    if let Some(value) = name {
        account["name"] = Value::String(value.to_string());
    }
    if let Some(value) = uuid_value {
        account["uuid"] = Value::String(value.to_string());
    }
    save(&store)
}

#[allow(dead_code)]
pub fn update_fields(id: &str, patch: &Value) -> Result<Value, String> {
    let mut store = load();
    let accounts = store
        .get_mut("accounts")
        .and_then(Value::as_array_mut)
        .ok_or("Некорректный accounts.json")?;
    let account = accounts
        .iter_mut()
        .find(|a| a.get("id").and_then(Value::as_str) == Some(id))
        .ok_or("Аккаунт не найден")?;
    for key in ["name", "skinPath", "capePath"] {
        if let Some(value) = patch.get(key) {
            account[key] = value.clone();
        }
    }
    let public = public_account(account);
    save(&store)?;
    Ok(public)
}

pub fn secrets(account: &Value) -> (Option<String>, Option<String>) {
    (
        decode_secret(account.get("accessToken")),
        decode_secret(account.get("refreshToken")),
    )
}

pub fn offline_uuid(username: &str) -> String {
    use md5::{Digest, Md5};
    let mut hasher = Md5::new();
    hasher.update(format!("OfflinePlayer:{username}").as_bytes());
    let mut bytes = hasher.finalize();
    bytes[6] = (bytes[6] & 0x0f) | 0x30;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = bytes
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect::<String>();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}
