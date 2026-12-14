mod engine;

use engine::{Board, Engine, Item};
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

struct App {
    engine: Mutex<Option<Engine>>,
    // Second SQLite connection for cache reads. The sync thread holds `engine`
    // during network calls; reads through `reader` don't wait for it (WAL).
    reader: Mutex<Option<Engine>>,
    demo: bool,
}

impl App {
    fn with_engine<T>(
        &self,
        f: impl FnOnce(&mut Engine) -> std::result::Result<T, String>,
    ) -> std::result::Result<T, String> {
        let mut guard = self.engine.lock().unwrap();
        let engine = guard
            .as_mut()
            .ok_or_else(|| "Sync engine unavailable".to_string())?;
        f(engine)
    }

    fn with_reader<T>(
        &self,
        f: impl FnOnce(&Engine) -> std::result::Result<T, String>,
    ) -> std::result::Result<T, String> {
        let guard = self.reader.lock().unwrap();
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
        return Ok(serde_json::to_value(demo_board()).unwrap());
    }
    if fresh {
        sync_and_emit(app.inner())?;
    }
    let board = app.with_reader(|engine| {
        let config = engine::config()?;
        Ok::<Board, String>(engine.cached(&config))
    })?;
    Ok(serde_json::to_value(board).unwrap())
}

#[tauri::command]
async fn details(app: State<'_, App>, instance: String, item: Value) -> Result<Value, String> {
    if app.demo {
        return Ok(demo_details(&item));
    }
    let item: Item = serde_json::from_value(item).map_err(|e| e.to_string())?;
    let config = engine::config()?;
    let target = config
        .instances
        .into_iter()
        .find(|i| i.host() == instance)
        .ok_or("Instance removed from configuration")?;
    tauri::async_runtime::spawn_blocking(move || {
        Engine::open(Engine::default_path()).and_then(|engine| engine.details(&target, &item))
    })
    .await
    .unwrap_or_else(|e| Err(e.to_string()))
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
        // Keep the pending state observable without credentials or network.
        tauri::async_runtime::spawn_blocking(|| std::thread::sleep(Duration::from_secs(2)))
            .await
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    let item: Item = serde_json::from_value(item).map_err(|e| e.to_string())?;
    let config = engine::config()?;
    let target = config
        .instances
        .into_iter()
        .find(|i| i.host() == instance)
        .ok_or("Instance removed from configuration")?;
    tauri::async_runtime::spawn_blocking(move || {
        Engine::open(Engine::default_path()).and_then(|mut engine| {
            engine.action(&target, &item, &action, comment)?;
            // Re-read the board so callers see the mutation's effect.
            let config = engine::config()?;
            let _ = engine.cycle(&config);
            Ok(())
        })
    })
    .await
    .unwrap_or_else(|e| Err(e.to_string()))
}

fn sync_and_emit(app: &App) -> Result<(), String> {
    app.with_engine(|engine| {
        let config = engine::config()?;
        Ok::<Board, String>(engine.cycle(&config))
    })
    .map(|_| ())
}

/// Run one sync cycle and broadcast the resulting board to the webview.
fn refresh_once(handle: &AppHandle) {
    let state = handle.state::<App>();
    if state.demo {
        let _ = handle.emit("board", demo_board());
        return;
    }
    match state.with_engine(|engine| {
        let config = engine::config()?;
        Ok::<Board, String>(engine.cycle(&config))
    }) {
        Ok(board) => {
            let _ = handle.emit("board", board);
        }
        Err(error) => {
            let _ = handle.emit("sync-error", error);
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
    let body = r#"A desktop dashboard for the **second monitor**.

This isolated demo never sends requests to GitHub.

- [x] Offline cache
- [ ] Release build

| Check | Result |
| --- | --- |
| Native window | Ready |

```rust
fn main() {
    println!("hello");
}
```

<details open><summary>Rendering checks</summary>

Inline `code`, ~~deleted text~~, and <kbd>Enter</kbd>.

</details>

<div class="fixed inset-0" style="position:fixed;inset:0">Untrusted layout stays inline.</div>
<script>document.body.textContent = "UNSAFE SCRIPT EXECUTED";</script>
"#;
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
            data: json!({"id":format!("PR_{index}"),"number":100+index,"title":title,"body":body,"url":"https://github.com/AntonNiklasson/github-dashboard","createdAt":"2026-12-01T09:00:00Z","updatedAt":"2026-12-03T10:00:00Z","repository":{"nameWithOwner":"anton/github-dashboard","autoMergeAllowed":true},"author":{"login":"anton"},"headRefName":"feat/native","baseRefName":"main","additions":42,"deletions":7,"isDraft":index==1,"mergeable":if *conflict{"CONFLICTING"}else{"MERGEABLE"},"mergeStateStatus":if *conflict{"DIRTY"}else{"CLEAN"},"mergeQueueEntry":if *queue{json!({"id":"queue"})}else{Value::Null},"autoMergeRequest":Value::Null,"commits":{"totalCount":3,"nodes":[{"commit":{"oid":"abc","statusCheckRollup":{"state":ci}}}]},"reviews":{"nodes":[{"state":"APPROVED","author":{"login":"reviewer"}}]},"reviewThreads":{"nodes":[{"isResolved":index==0,"comments":{"totalCount":index}}]},"labels":{"nodes":[{"name":"dashboard"}]},"comments":{"totalCount":2},"reviewDecision":"APPROVED"}),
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
            if !demo {
                match Engine::open(Engine::default_path()) {
                    Ok(engine) => {
                        let state = app.state::<App>();
                        *state.engine.lock().unwrap() = Some(engine);
                        *state.reader.lock().unwrap() = Engine::open(Engine::default_path()).ok();
                    }
                    Err(error) => {
                        let _ = app.handle().emit("sync-error", error);
                    }
                }
            }
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                loop {
                    refresh_once(&handle);
                    std::thread::sleep(Duration::from_secs(60));
                }
            });
            Ok(())
        })
        .manage(App {
            engine: Mutex::new(None),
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
