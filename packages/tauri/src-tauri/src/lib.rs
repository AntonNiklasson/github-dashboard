mod engine;

use engine::{Board, Engine, Item};
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::{
    Mutex,
    mpsc::{self, RecvTimeoutError, Sender, SyncSender},
};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

const SYNC_INTERVAL: Duration = Duration::from_secs(60);

enum WorkerCmd {
    SyncNow(SyncSender<Result<Board, String>>),
    Details {
        instance: String,
        item: Item,
        reply: SyncSender<Result<Value, String>>,
    },
    Action {
        instance: String,
        item: Item,
        action: String,
        comment: Option<Value>,
        reply: SyncSender<Result<(), String>>,
    },
}

struct App {
    worker: Mutex<Option<Sender<WorkerCmd>>>,
    // Separate SQLite connection for instant startup cache reads so reading the
    // cached board never waits behind an in-flight network sync (WAL mode).
    reader: Mutex<Option<Engine>>,
    demo: bool,
}

impl App {
    fn send_worker(&self, cmd: WorkerCmd) -> Result<(), String> {
        let guard = self
            .worker
            .lock()
            .map_err(|_| "Sync engine lock poisoned".to_string())?;
        let tx = guard
            .as_ref()
            .ok_or_else(|| "Sync engine unavailable".to_string())?;
        tx.send(cmd)
            .map_err(|_| "Sync engine worker stopped".to_string())
    }

    fn with_reader<T>(
        &self,
        f: impl FnOnce(&Engine) -> std::result::Result<T, String>,
    ) -> std::result::Result<T, String> {
        let guard = self
            .reader
            .lock()
            .map_err(|_| "Cache reader lock poisoned".to_string())?;
        let engine = guard
            .as_ref()
            .ok_or_else(|| "Sync engine unavailable".to_string())?;
        f(engine)
    }
}

#[derive(Serialize)]
pub struct ConfigStatus {
    path: String,
    instances: Vec<InstanceSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Serialize)]
pub struct InstanceSummary {
    host: String,
    label: String,
}

fn config_status() -> ConfigStatus {
    let path = engine::config_path();
    match engine::config() {
        Ok(config) => ConfigStatus {
            path,
            instances: config
                .instances
                .iter()
                .map(|i| InstanceSummary {
                    host: i.host(),
                    label: i.label(),
                })
                .collect(),
            error: None,
        },
        Err(error) => ConfigStatus {
            path,
            instances: vec![],
            error: Some(error),
        },
    }
}

#[tauri::command]
fn config_status_command() -> ConfigStatus {
    config_status()
}

#[tauri::command]
async fn board(app: State<'_, App>, fresh: bool) -> Result<Value, String> {
    if app.demo {
        return serde_json::to_value(demo_board()).map_err(|e| e.to_string());
    }
    if fresh {
        let (reply, rx) = mpsc::sync_channel(1);
        app.send_worker(WorkerCmd::SyncNow(reply))?;
        let board = tauri::async_runtime::spawn_blocking(move || {
            rx.recv()
                .map_err(|_| "Sync worker closed unexpectedly".to_string())?
        })
        .await
        .map_err(|e| e.to_string())??;
        return serde_json::to_value(board).map_err(|e| e.to_string());
    }
    let board = app.with_reader(|engine| {
        let config = engine::config()?;
        Ok::<Board, String>(engine.cached(&config))
    })?;
    serde_json::to_value(board).map_err(|e| e.to_string())
}

#[tauri::command]
async fn details(app: State<'_, App>, instance: String, item: Value) -> Result<Value, String> {
    if app.demo {
        return Ok(demo_details(&item));
    }
    let item: Item = serde_json::from_value(item).map_err(|e| e.to_string())?;
    let (reply, rx) = mpsc::sync_channel(1);
    app.send_worker(WorkerCmd::Details {
        instance,
        item,
        reply,
    })?;
    tauri::async_runtime::spawn_blocking(move || {
        rx.recv()
            .map_err(|_| "Sync worker closed unexpectedly".to_string())?
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn action(
    app: State<'_, App>,
    instance: String,
    item: Value,
    action: String,
    comment: Option<Value>,
) -> Result<(), String> {
    if app.demo {
        return Ok(());
    }
    let item: Item = serde_json::from_value(item).map_err(|e| e.to_string())?;
    let (reply, rx) = mpsc::sync_channel(1);
    app.send_worker(WorkerCmd::Action {
        instance,
        item,
        action,
        comment,
        reply,
    })?;
    tauri::async_runtime::spawn_blocking(move || {
        rx.recv()
            .map_err(|_| "Sync worker closed unexpectedly".to_string())?
    })
    .await
    .map_err(|e| e.to_string())?
}

fn find_instance(host: &str) -> Result<engine::Instance, String> {
    let config = engine::config()?;
    config
        .instances
        .into_iter()
        .find(|i| i.host() == host)
        .ok_or_else(|| "Instance removed from configuration".to_string())
}

fn sync_and_broadcast(engine: &mut Engine, handle: &AppHandle) -> Result<Board, String> {
    let config = engine::config()?;
    let board = engine.cycle(&config);
    let _ = handle.emit("board", &board);
    Ok(board)
}

fn run_worker(mut engine: Engine, rx: mpsc::Receiver<WorkerCmd>, handle: AppHandle) {
    let mut last_board: Option<Board> = None;

    match sync_and_broadcast(&mut engine, &handle) {
        Ok(board) => last_board = Some(board),
        Err(error) => {
            let _ = handle.emit("sync-error", error);
        }
    }

    loop {
        match rx.recv_timeout(SYNC_INTERVAL) {
            Ok(WorkerCmd::SyncNow(reply)) => {
                let result = sync_and_broadcast(&mut engine, &handle);
                if let Ok(ref board) = result {
                    last_board = Some(board.clone());
                }
                let _ = reply.send(result);
            }
            Ok(WorkerCmd::Details {
                instance,
                item,
                reply,
            }) => {
                let result = find_instance(&instance).and_then(|t| engine.details(&t, &item));
                let _ = reply.send(result);
            }
            Ok(WorkerCmd::Action {
                instance,
                item,
                action,
                comment,
                reply,
            }) => {
                let result = find_instance(&instance).and_then(|target| {
                    engine.action(&target, &item, &action, comment)?;
                    if action == "dismiss" {
                        // Avoid a full network sync for a local-only dismiss;
                        // filter the last live board to keep health/rate limits intact.
                        if let Some(ref mut board) = last_board {
                            let key = item.key();
                            board.items.retain(|i| i.key() != key);
                            let _ = handle.emit("board", &*board);
                        } else if let Ok(config) = engine::config() {
                            let _ = handle.emit("board", engine.cached(&config));
                        }
                    } else if let Ok(board) = sync_and_broadcast(&mut engine, &handle) {
                        last_board = Some(board);
                    }
                    Ok(())
                });
                let _ = reply.send(result);
            }
            Err(RecvTimeoutError::Timeout) => match sync_and_broadcast(&mut engine, &handle) {
                Ok(board) => last_board = Some(board),
                Err(error) => {
                    let _ = handle.emit("sync-error", error);
                }
            },
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

fn demo_details(item: &Value) -> Value {
    json!({
        "headSha": "abc1234",
        "comments": [
            {"id":1,"user":{"login":"reviewer"},"body":"Ship it — the offline cache covers restarts.","created_at":"2026-12-02T09:00:00Z"},
            {"id":2,"user":{"login":"ci-bot"},"body":"All checks passed.","created_at":"2026-12-02T10:30:00Z"}
        ],
        "reviews": [
            {"id":3,"user":{"login":"reviewer"},"body":"Nit: extract the retry loop.","created_at":"2026-12-02T09:10:00Z","path":"src/engine.rs","line":12,"in_reply_to_id":null}
        ],
        "files": [
            {"filename":"src/main.rs","status":"modified","patch":"@@ -1,3 +1,4 @@\n fn main() {\n-    println!(\"hi\");\n+    println!(\"hello\");\n+    demo();\n }"},
            {"filename":"src/engine.rs","status":"modified","patch":"@@ -10,3 +10,3 @@\n-    let a = 1;\n+    let a = 2;\n     Ok(a)"}
        ],
        "_item": item,
    })
}

fn demo_board() -> Board {
    let mut board = Board::default();
    for (index, (title, ci, queue, conflict)) in [
        (
            "Native Rust dashboard with offline cache",
            "SUCCESS",
            false,
            false,
        ),
        ("Keep pending CI calm and readable", "PENDING", true, false),
        (
            "Resolve conflicting dependency update",
            "FAILURE",
            false,
            true,
        ),
    ]
    .iter()
    .enumerate()
    {
        board.items.push(Item {
            instance: "github.com".into(),
            label: "GitHub".into(),
            data: json!({"id":format!("PR_{index}"),"number":100+index,"title":title,"body":"A desktop dashboard for the second monitor.\n\nThis isolated demo never sends requests to GitHub.","url":"https://github.com/AntonNiklasson/github-dashboard","createdAt":"2026-12-01T09:00:00Z","updatedAt":"2026-12-03T10:00:00Z","repository":{"nameWithOwner":"anton/github-dashboard","autoMergeAllowed":true},"author":{"login":"anton"},"headRefName":"feat/native","baseRefName":"main","additions":42,"deletions":7,"isDraft":index==1,"mergeable":if *conflict{"CONFLICTING"}else{"MERGEABLE"},"mergeStateStatus":if *conflict{"DIRTY"}else{"CLEAN"},"mergeQueueEntry":if *queue{json!({"id":"queue"})}else{Value::Null},"autoMergeRequest":Value::Null,"commits":{"totalCount":3,"nodes":[{"commit":{"oid":"abc","statusCheckRollup":{"state":ci}}}]},"reviews":{"nodes":[{"state":"APPROVED","author":{"login":"reviewer"}}]},"reviewThreads":{"nodes":[{"isResolved":index==0,"comments":{"totalCount":index}}]},"labels":{"nodes":[{"name":"dashboard"}]},"comments":{"totalCount":2},"reviewDecision":"APPROVED"}),
        });
    }
    board.health.push(engine::Health {
        label: "Demo".into(),
        message: "Isolated fixtures · no network or credentials".into(),
        updated: engine::now(),
        remaining: Some(4980),
        limit: Some(5000),
        reset: None,
    });
    board
}

fn run_check() -> i32 {
    let result = engine::config().and_then(|config| {
        let mut engine = Engine::open(Engine::default_path())?;
        let board = engine.cycle(&config);
        for health in &board.health {
            println!("{}: {}", health.label, health.message);
        }
        println!("PRs: {} items", board.items.len());
        if board.health.iter().any(|h| h.message != "Up to date") {
            Err("One or more instances failed to sync".into())
        } else {
            Ok(())
        }
    });
    if let Err(error) = result {
        eprintln!("{error}");
        1
    } else {
        0
    }
}

pub fn run() {
    if std::env::args().any(|a| a == "--check") {
        std::process::exit(run_check());
    }
    let demo = std::env::args().any(|a| a == "--demo");
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        // Saves size, position and monitor on exit; restores them on start.
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .setup(move |app| {
            let handle = app.handle().clone();
            if demo {
                std::thread::spawn(move || {
                    loop {
                        let _ = handle.emit("board", demo_board());
                        std::thread::sleep(SYNC_INTERVAL);
                    }
                });
                return Ok(());
            }
            match Engine::open(Engine::default_path()) {
                Ok(engine) => {
                    let (tx, rx) = mpsc::channel();
                    let state = app.state::<App>();
                    if let Ok(mut guard) = state.worker.lock() {
                        *guard = Some(tx);
                    }
                    if let Ok(mut guard) = state.reader.lock() {
                        *guard = Engine::open(Engine::default_path()).ok();
                    }
                    std::thread::spawn(move || run_worker(engine, rx, handle));
                }
                Err(error) => {
                    let _ = handle.emit("sync-error", error);
                }
            }
            Ok(())
        })
        .manage(App {
            worker: Mutex::new(None),
            reader: Mutex::new(None),
            demo,
        })
        .invoke_handler(tauri::generate_handler![
            config_status_command,
            board,
            details,
            action
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
