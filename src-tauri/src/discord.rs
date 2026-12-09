use serde_json::{json, Value};
use std::sync::{Mutex, OnceLock};
use tokio::sync::mpsc;

pub struct Presence {
    pub details: String,
    pub state: String,
    pub start: i64,
}

enum Command {
    Set(Presence),
    Clear,
}

fn slot() -> &'static Mutex<Option<mpsc::UnboundedSender<Command>>> {
    static SLOT: OnceLock<Mutex<Option<mpsc::UnboundedSender<Command>>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn valid_id(value: &str) -> bool {
    value.len() >= 17 && value.len() <= 20 && value.chars().all(|c| c.is_ascii_digit())
}

fn client_id() -> String {
    crate::settings::load()
        .get("discordClientId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string()
}

fn sender() -> Option<mpsc::UnboundedSender<Command>> {
    if let Ok(lock) = slot().lock() {
        if let Some(tx) = lock.as_ref() {
            return Some(tx.clone());
        }
    }
    let (tx, rx) = mpsc::unbounded_channel();
    if tx.send(Command::Clear).is_err() {
        return None;
    }
    if let Ok(mut lock) = slot().lock() {
        *lock = Some(tx.clone());
    }
    tauri::async_runtime::spawn(worker(rx));
    Some(tx)
}

pub fn set_presence(details: &str, state: &str) {
    if !valid_id(&client_id()) {
        return;
    }
    if let Some(tx) = sender() {
        let _ = tx.send(Command::Set(Presence {
            details: details.chars().take(128).collect(),
            state: state.chars().take(128).collect(),
            start: chrono::Utc::now().timestamp_millis(),
        }));
    }
}

pub fn clear() {
    if let Ok(lock) = slot().lock() {
        if let Some(tx) = lock.as_ref() {
            let _ = tx.send(Command::Clear);
        }
    }
}

#[cfg(windows)]
async fn worker(mut rx: mpsc::UnboundedReceiver<Command>) {
    use tokio::io::AsyncWriteExt;
    use tokio::net::windows::named_pipe::ClientOptions;

    type Pipe = tokio::net::windows::named_pipe::NamedPipeClient;

    async fn connect() -> Option<Pipe> {
        for index in 0..10 {
            let path = format!(r"\\.\pipe\discord-ipc-{index}");
            if let Ok(pipe) = ClientOptions::new().open(&path) {
                return Some(pipe);
            }
        }
        None
    }

    async fn send_frame(pipe: &mut Pipe, op: u32, payload: &Value) -> std::io::Result<()> {
        let data = serde_json::to_vec(payload)
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::Other, error))?;
        pipe.write_all(&op.to_le_bytes()).await?;
        pipe.write_all(&(data.len() as u32).to_le_bytes()).await?;
        pipe.write_all(&data).await?;
        pipe.flush().await
    }

    let mut pipe: Option<Pipe> = None;
    let mut connected_id = String::new();

    loop {
        let command = rx.recv().await;
        let Some(command) = command else { break };
        match command {
            Command::Set(presence) => {
                let id = client_id();
                if !valid_id(&id) {
                    if let Some(mut current) = pipe.take() {
                        let _ = send_frame(
                            &mut current,
                            1,
                            &json!({
                                "cmd": "SET_ACTIVITY",
                                "args": { "pid": std::process::id(), "activity": null },
                                "nonce": uuid::Uuid::new_v4().to_string()
                            }),
                        )
                        .await;
                    }
                    connected_id.clear();
                    continue;
                }
                if pipe.is_none() || connected_id != id {
                    pipe = None;
                    connected_id = id.clone();
                    if let Some(mut fresh) = connect().await {
                        if send_frame(
                            &mut fresh,
                            0,
                            &json!({ "v": 1, "client_id": id }),
                        )
                        .await
                        .is_ok()
                        {
                            pipe = Some(fresh);
                        }
                    }
                }
                if let Some(current) = pipe.as_mut() {
                    let activity = json!({
                        "cmd": "SET_ACTIVITY",
                        "args": {
                            "pid": std::process::id(),
                            "activity": {
                                "details": presence.details,
                                "state": presence.state,
                                "timestamps": { "start": presence.start },
                                "instance": false
                            }
                        },
                        "nonce": uuid::Uuid::new_v4().to_string()
                    });
                    if send_frame(current, 1, &activity).await.is_err() {
                        pipe = None;
                        connected_id.clear();
                    }
                }
            }
            Command::Clear => {
                if let Some(current) = pipe.as_mut() {
                    let clear = json!({
                        "cmd": "SET_ACTIVITY",
                        "args": { "pid": std::process::id(), "activity": null },
                        "nonce": uuid::Uuid::new_v4().to_string()
                    });
                    let _ = send_frame(current, 1, &clear).await;
                }
                pipe = None;
                connected_id.clear();
            }
        }
    }
}

#[cfg(not(windows))]
async fn worker(mut rx: mpsc::UnboundedReceiver<Command>) {
    while let Some(_command) = rx.recv().await {}
}
