use crate::paths::{read_json, write_json, Paths};
use crate::util::{now_iso, now_ms};
use chrono::{Duration, Utc};
use serde_json::{json, Value};

pub fn load() -> Value {
    let mut state = read_json(&Paths::get().stats_file);
    if !state.is_object() {
        state = json!({ "instances": {}, "sessions": [] });
    }
    if !state.get("instances").map(Value::is_object).unwrap_or(false) {
        state["instances"] = json!({});
    }
    if !state
        .get("sessions")
        .map(Value::is_array)
        .unwrap_or(false)
    {
        state["sessions"] = json!([]);
    }
    state
}

fn save(state: &Value) -> Result<(), String> {
    write_json(&Paths::get().stats_file, state)
}

fn entry<'a>(state: &'a mut Value, id: &str) -> &'a mut Value {
    if state["instances"].get(id).is_none() {
        state["instances"][id] = json!({
            "totalMs": 0,
            "launches": 0,
            "lastPlayed": Value::Null,
            "daily": {}
        });
    }
    &mut state["instances"][id]
}

pub fn mark_launch(id: &str) -> Result<(), String> {
    let mut state = load();
    let item = entry(&mut state, id);
    let launches = item
        .get("launches")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        + 1;
    item["launches"] = json!(launches);
    item["lastPlayed"] = json!(now_iso());
    save(&state)
}

pub fn add_playtime(id: &str, started_at_ms: i64) -> Result<(), String> {
    let ms = now_ms() - started_at_ms;
    if ms < 1000 {
        return Ok(());
    }
    let now = Utc::now();
    let day = now.format("%Y-%m-%d").to_string();
    let started = chrono::DateTime::<Utc>::from_timestamp_millis(started_at_ms)
        .unwrap_or(now)
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);

    let mut state = load();
    let item = entry(&mut state, id);
    let total = item.get("totalMs").and_then(Value::as_i64).unwrap_or(0) + ms;
    item["totalMs"] = json!(total);
    let daily_value = item
        .get(day.as_str())
        .and_then(Value::as_i64)
        .unwrap_or(0);
    item["daily"][day.as_str()] = json!(daily_value + ms);

    if let Some(sessions) = state.get_mut("sessions").and_then(Value::as_array_mut) {
        sessions.push(json!({
            "instanceId": id,
            "startedAt": started,
            "endedAt": now_iso(),
            "ms": ms
        }));
        if sessions.len() > 200 {
            let drain = sessions.len() - 200;
            sessions.drain(0..drain);
        }
    }
    save(&state)
}

pub fn get(instance_id: Option<&str>) -> Value {
    let state = load();
    match instance_id {
        Some(id) => state
            .get("instances")
            .and_then(|items| items.get(id))
            .cloned()
            .unwrap_or_else(|| {
                json!({ "totalMs": 0, "launches": 0, "lastPlayed": Value::Null, "daily": {} })
            }),
        None => state,
    }
}

pub fn daily(instance_id: Option<&str>, days: i64) -> Value {
    let item = get(instance_id);
    let days = days.clamp(1, 365);
    let now = Utc::now();
    let mut result = Vec::new();
    for offset in (0..days).rev() {
        let date = (now - Duration::days(offset))
            .format("%Y-%m-%d")
            .to_string();
        let ms = item
            .get("daily")
            .and_then(|daily| daily.get(date.as_str()))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        result.push(json!({ "date": date, "ms": ms }));
    }
    Value::Array(result)
}
