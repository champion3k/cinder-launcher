use crate::paths::{read_json, write_json, Paths};
use crate::util::now_iso;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub fn load() -> Value {
    let mut state = read_json(&Paths::get().servers_file);
    if !state.is_object() {
        state = json!({ "servers": [] });
    }
    if !state.get("servers").map(Value::is_array).unwrap_or(false) {
        state["servers"] = json!([]);
    }
    state
}

fn save(state: &Value) -> Result<(), String> {
    write_json(&Paths::get().servers_file, state)
}

pub fn list() -> Vec<Value> {
    load()
        .get("servers")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

pub fn add(input: &Value) -> Result<Value, String> {
    let host = input
        .get("host")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let port = input
        .get("port")
        .and_then(Value::as_i64)
        .unwrap_or(25565);
    let name = input
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let name = if name.is_empty() {
        host.clone()
    } else {
        name
    };
    let host_valid = !host.is_empty()
        && host.len() <= 253
        && host.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '-')
        });
    if !host_valid {
        return Err("Некорректный адрес сервера".into());
    }
    if !(1..=65535).contains(&port) {
        return Err("Некорректный порт".into());
    }
    let mut state = load();
    let servers = state
        .get("servers")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if servers.iter().any(|s| {
        s.get("host").and_then(Value::as_str) == Some(host.as_str())
            && s.get("port").and_then(Value::as_i64) == Some(port)
    }) {
        return Err("Сервер уже есть в списке".into());
    }
    let server = json!({
        "id": uuid::Uuid::new_v4().to_string(),
        "name": name.chars().take(60).collect::<String>(),
        "host": host,
        "port": port,
        "createdAt": now_iso()
    });
    state["servers"]
        .as_array_mut()
        .ok_or("Некорректный servers.json")?
        .push(server.clone());
    save(&state)?;
    Ok(server)
}

pub fn remove(id: &str) -> Result<Vec<Value>, String> {
    let mut state = load();
    if let Some(items) = state.get_mut("servers").and_then(Value::as_array_mut) {
        items.retain(|s| s.get("id").and_then(Value::as_str) != Some(id));
    }
    save(&state)?;
    Ok(list())
}

fn varint(mut value: u32) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let mut byte = (value & 0x7f) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if value == 0 {
            return out;
        }
    }
}

fn read_varint(buffer: &[u8], offset: usize) -> Option<(i32, usize)> {
    let mut value: i32 = 0;
    let mut shift = 0;
    let mut pos = offset;
    while pos < buffer.len() {
        let byte = buffer[pos];
        pos += 1;
        value |= ((byte & 0x7f) as i32) << shift;
        if byte & 0x80 == 0 {
            return Some((value, pos));
        }
        shift += 7;
        if shift > 35 {
            return None;
        }
    }
    None
}

fn string_field(text: &str) -> Vec<u8> {
    let data = text.as_bytes();
    let mut out = varint(data.len() as u32);
    out.extend_from_slice(data);
    out
}

fn packet(id: u32, payload: &[u8]) -> Vec<u8> {
    let mut body = varint(id);
    body.extend_from_slice(payload);
    let mut out = varint(body.len() as u32);
    out.extend_from_slice(&body);
    out
}

fn plain_motd(description: &Value) -> String {
    fn walk(node: &Value, parts: &mut Vec<String>) {
        match node {
            Value::String(text) => parts.push(text.clone()),
            Value::Array(items) => {
                for item in items {
                    walk(item, parts);
                }
            }
            Value::Object(map) => {
                if let Some(text) = map.get("text").and_then(Value::as_str) {
                    parts.push(text.to_string());
                }
                if let Some(extra) = map.get("extra") {
                    walk(extra, parts);
                }
            }
            _ => {}
        }
    }
    let mut parts = Vec::new();
    walk(description, &mut parts);
    strip_colors(&parts.concat()).trim().to_string()
}

fn strip_colors(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
            continue;
        }
        out.push(c);
    }
    out
}

pub async fn ping(host: String, port: i64) -> Value {
    let port = if (1..=65535).contains(&port) {
        port as u16
    } else {
        25565
    };
    let started = Instant::now();
    let result = tokio::time::timeout(
        Duration::from_secs(6),
        tokio::net::TcpStream::connect((host.as_str(), port)),
    )
    .await;

    let mut stream = match result {
        Ok(Ok(stream)) => stream,
        Ok(Err(error)) => {
            return json!({
                "host": host, "port": port, "latency": started.elapsed().as_millis() as u64,
                "online": false, "error": error.to_string()
            })
        }
        Err(_) => {
            return json!({
                "host": host, "port": port, "latency": started.elapsed().as_millis() as u64,
                "online": false, "error": "Таймаут"
            })
        }
    };

    let mut handshake = varint(0);
    handshake.extend(varint(765));
    handshake.extend(string_field(&host));
    handshake.extend_from_slice(&port.to_be_bytes());
    handshake.extend(varint(1));
    let mut frame = varint(handshake.len() as u32);
    frame.extend_from_slice(&handshake);
    frame.extend(packet(0, &[]));

    if stream.write_all(&frame).await.is_err() {
        return json!({
            "host": host, "port": port, "latency": started.elapsed().as_millis() as u64,
            "online": false, "error": "Ошибка отправки"
        });
    }

    let mut buffer = Vec::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(6);
    loop {
        if tokio::time::timeout_at(deadline, stream.read_buf(&mut buffer))
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or(0)
            == 0
        {
            return json!({
                "host": host, "port": port, "latency": started.elapsed().as_millis() as u64,
                "online": false, "error": "Сервер закрыл соединение"
            });
        }
        let length = match read_varint(&buffer, 0) {
            Some((value, size)) if value > 0 => (value as usize, size),
            _ => continue,
        };
        if buffer.len() < length.1 + length.0 {
            continue;
        }
        let frame_body = &buffer[length.1..length.1 + length.0];
        let Some((packet_id, pos)) = read_varint(frame_body, 0) else {
            continue;
        };
        if packet_id != 0 {
            continue;
        }
        let Some((str_len, str_pos)) = read_varint(frame_body, pos) else {
            continue;
        };
        if frame_body.len() < str_pos + str_len as usize {
            continue;
        }
        let json_text =
            String::from_utf8_lossy(&frame_body[str_pos..str_pos + str_len as usize]).to_string();
        return match serde_json::from_str::<Value>(&json_text) {
            Ok(data) => {
                let version = data
                    .get("version")
                    .and_then(|v| v.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let protocol = data
                    .get("version")
                    .and_then(|v| v.get("protocol"))
                    .cloned()
                    .unwrap_or(Value::Null);
                let online_players = data
                    .get("players")
                    .and_then(|p| p.get("online"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                let max_players = data
                    .get("players")
                    .and_then(|p| p.get("max"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                let motd = data
                    .get("description")
                    .map(plain_motd)
                    .unwrap_or_default();
                let icon = data
                    .get("favicon")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                json!({
                    "host": host, "port": port, "latency": started.elapsed().as_millis() as u64,
                    "online": true, "version": version, "protocol": protocol,
                    "players": { "online": online_players, "max": max_players },
                    "motd": motd, "icon": icon
                })
            }
            Err(_) => json!({
                "host": host, "port": port, "latency": started.elapsed().as_millis() as u64,
                "online": false, "error": "Неверный ответ"
            }),
        };
    }
}
