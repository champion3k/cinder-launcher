use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

struct Runtime {
    processes: Mutex<std::collections::HashMap<String, tokio::process::Child>>,
    sessions: Mutex<std::collections::HashMap<String, i64>>,
    killed: Mutex<std::collections::HashSet<String>>,
    app: Mutex<Option<tauri::AppHandle>>,
}

fn runtime() -> &'static Runtime {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| Runtime {
        processes: Mutex::new(std::collections::HashMap::new()),
        sessions: Mutex::new(std::collections::HashMap::new()),
        killed: Mutex::new(std::collections::HashSet::new()),
        app: Mutex::new(None),
    })
}

pub fn init(app: tauri::AppHandle) {
    if let Ok(mut slot) = runtime().app.lock() {
        *slot = Some(app);
    }
}

pub fn register(id: &str, child: tokio::process::Child, _pid: u32) {
    if let Ok(mut processes) = runtime().processes.lock() {
        processes.insert(id.to_string(), child);
    }
    if let Ok(mut sessions) = runtime().sessions.lock() {
        sessions.insert(id.to_string(), chrono::Utc::now().timestamp_millis());
    }
}

pub fn is_running(id: &str) -> bool {
    runtime()
        .processes
        .lock()
        .map(|processes| processes.contains_key(id))
        .unwrap_or(false)
}

pub fn kill(id: &str) -> bool {
    let Ok(mut processes) = runtime().processes.lock() else {
        return false;
    };
    if let Some(child) = processes.get_mut(id) {
        let _ = child.start_kill();
        if let Ok(mut killed) = runtime().killed.lock() {
            killed.insert(id.to_string());
        }
        return true;
    }
    false
}

pub fn kill_all() {
    let Ok(mut processes) = runtime().processes.lock() else {
        return;
    };
    for child in processes.values_mut() {
        let _ = child.start_kill();
    }
    processes.clear();
}

fn crash_analysis_enabled() -> bool {
    crate::settings::load()
        .get("crashAnalysis")
        .and_then(Value::as_bool)
        .unwrap_or(true)
}

fn newest_crash_report(game_dir: &PathBuf) -> Option<PathBuf> {
    let dir = game_dir.join("crash-reports");
    let entries = std::fs::read_dir(&dir).ok()?;
    entries
        .flatten()
        .filter(|entry| {
            entry
                .path()
                .extension()
                .and_then(|extension| extension.to_str())
                .map(|extension| extension.eq_ignore_ascii_case("txt"))
                .unwrap_or(false)
        })
        .max_by_key(|entry| {
            entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH)
        })
        .map(|entry| entry.path())
}

fn emit_to(app: Option<&tauri::AppHandle>, instance_id: &str, payload: Value) {    use tauri::Emitter;
    let Some(app) = app else { return };
    let mut payload = payload;
    if let Some(map) = payload.as_object_mut() {
        map.insert(
            "instanceId".into(),
            Value::String(instance_id.to_string()),
        );
    }
    let _ = app.emit("launcher-event", payload);
}

pub fn monitor(id: String, pid: u32, game_dir: PathBuf) {
    tauri::async_runtime::spawn(async move {
        let app = runtime().app.lock().ok().and_then(|slot| slot.clone());
        let mut system = sysinfo::System::new();
        let mut ticks: u64 = 0;
        loop {
            tokio::time::sleep(Duration::from_millis(300)).await;
            ticks += 1;
            enum Poll {
                Running,
                Finished(Option<i32>),
                Gone,
            }
            let poll = {
                let Ok(mut processes) = runtime().processes.lock() else {
                    break;
                };
                match processes.get_mut(&id) {
                    Some(child) => match child.try_wait() {
                        Ok(Some(status)) => Poll::Finished(status.code()),
                        Ok(None) => Poll::Running,
                        Err(_) => Poll::Finished(None),
                    },
                    None => Poll::Gone,
                }
            };
            if !matches!(poll, Poll::Running) {
                let _ = runtime().processes.lock().map(|mut p| p.remove(&id));
                let started = runtime()
                    .sessions
                    .lock()
                    .ok()
                    .and_then(|mut sessions| sessions.remove(&id));
                if let Some(started) = started {
                    let _ = crate::stats::add_playtime(&id, started);
                }
                let intentionally_killed = runtime()
                    .killed
                    .lock()
                    .map(|mut killed| killed.remove(&id))
                    .unwrap_or(false);
                emit_to(app.as_ref(), &id, json!({ "type": "sys", "cpu": 0, "memory": 0 }));
                crate::discord::clear();
                let (code, error) = match poll {
                    Poll::Finished(code) if !intentionally_killed => (code, Value::Null),
                    _ => (None, Value::Null),
                };
                if let Some(exit_code) = code {
                    if exit_code > 0 && crash_analysis_enabled() {
                        if let Some(report) = newest_crash_report(&game_dir) {
                            emit_to(
                                app.as_ref(),
                                &id,
                                json!({
                                    "type": "log",
                                    "line": format!(
                                        "Отчёт о падении: {}",
                                        report.to_string_lossy()
                                    )
                                }),
                            );
                            emit_to(
                                app.as_ref(),
                                &id,
                                json!({
                                    "type": "log",
                                    "line":
                                        "Откройте папку сборки → crash-reports, чтобы посмотреть отчёт"
                                }),
                            );
                        }
                    }
                }
                emit_to(
                    app.as_ref(),
                    &id,
                    json!({ "type": "status", "status": "idle", "code": code, "error": error }),
                );
                emit_to(
                    app.as_ref(),
                    &id,
                    json!({
                        "type": "log",
                        "line": format!(
                            "Процесс завершён (код {})",
                            code.map(|c| c.to_string()).unwrap_or_else(|| "?".into())
                        )
                    }),
                );
                break;
            }
            if ticks % 8 == 0 {
                let pid_value = sysinfo::Pid::from_u32(pid);
                system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid_value]), true);
                if let Some(process) = system.process(pid_value) {
                    let cpu = process.cpu_usage();
                    let memory = process.memory();
                    emit_to(
                        app.as_ref(),
                        &id,
                        json!({ "type": "sys", "cpu": (cpu * 10.0).round() / 10.0, "memory": memory }),
                    );
                }
            }
        }
    });
}
