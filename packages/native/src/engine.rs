use reqwest::{Method, blocking::Client};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub type Result<T> = std::result::Result<T, String>;
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
#[derive(Deserialize)]
pub struct Config {
    pub instances: Vec<Instance>,
}
#[derive(Clone, Deserialize)]
pub struct Instance {
    pub domain: String,
    pub token: String,
    pub label: Option<String>,
}
impl Instance {
    pub fn host(&self) -> String {
        self.domain
            .trim()
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .split('/')
            .next()
            .unwrap_or("")
            .to_lowercase()
    }
    pub fn label(&self) -> String {
        self.label.clone().unwrap_or_else(|| self.host())
    }
    pub fn api(&self) -> String {
        if self.host() == "github.com" {
            "https://api.github.com".into()
        } else {
            format!("https://{}/api/v3", self.host())
        }
    }
    fn fingerprint(&self) -> String {
        format!(
            "{:x}",
            Sha256::digest(format!("{}\0{}", self.api(), self.token))
        )
    }
}
pub fn config_path() -> Result<PathBuf> {
    let root = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|p| p.join(".config")))
        .ok_or("No home directory")?;
    Ok(root.join("github-dashboard/config.yml"))
}
pub fn config() -> Result<Config> {
    let text = std::fs::read_to_string(config_path()?)
        .map_err(|_| "Cannot read ~/.config/github-dashboard/config.yml")?;
    let config: Config = serde_yaml::from_str(&text)
        .map_err(|_| "Invalid configuration YAML (source hidden to protect credentials)")?;
    let mut hosts = std::collections::HashSet::new();
    for i in &config.instances {
        if i.host().is_empty() || i.token.is_empty() || !hosts.insert(i.host()) {
            return Err("Empty credentials or duplicate instance in configuration".into());
        }
    }
    if config.instances.is_empty() {
        return Err("No GitHub instances configured".into());
    }
    Ok(config)
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Item {
    pub instance: String,
    pub label: String,
    pub kind: usize,
    pub data: Value,
}
impl Item {
    pub fn text(&self, key: &str) -> &str {
        self.data[key].as_str().unwrap_or("")
    }
    pub fn key(&self) -> String {
        format!("{}:{}:{}", self.instance, self.kind, self.data["id"])
    }
    pub fn repo(&self) -> &str {
        if self.kind == 2 {
            self.data["repository"]["full_name"].as_str().unwrap_or("")
        } else {
            self.data["repository"]["nameWithOwner"]
                .as_str()
                .unwrap_or("")
        }
    }
    pub fn title(&self) -> &str {
        if self.kind == 2 {
            self.data["subject"]["title"].as_str().unwrap_or("")
        } else {
            self.text("title")
        }
    }
    pub fn url(&self) -> String {
        if self.kind != 2 {
            return self.text("url").into();
        }
        let subject = &self.data["subject"];
        let api = subject["url"].as_str().unwrap_or("");
        let path = api.split("/repos/").nth(1).map(|p| {
            p.replace("/pulls/", "/pull/")
                .replace("/commits/", "/commit/")
        });
        let base = format!("https://{}", self.instance);
        let mut url = path
            .map(|p| format!("{base}/{p}"))
            .unwrap_or_else(|| format!("{base}/{}", self.repo()));
        if subject["type"] == "Release" {
            url = format!("{base}/{}/releases", self.repo());
        }
        url
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Health {
    pub label: String,
    pub message: String,
    pub updated: u64,
    pub remaining: Option<u64>,
}
#[derive(Clone, Default)]
pub struct Board {
    pub items: Vec<Item>,
    pub health: Vec<Health>,
}
pub struct Engine {
    #[cfg(test)]
    endpoint: Option<String>,
    db: Connection,
    client: Client,
    users: std::collections::HashMap<String, String>,
    budgets: std::collections::HashMap<String, (u64, u64)>,
}
impl Engine {
    pub fn open(path: PathBuf) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let db = Connection::open(path).map_err(|e| e.to_string())?;
        db.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE IF NOT EXISTS snapshots(host TEXT PRIMARY KEY, credential TEXT NOT NULL, payload TEXT NOT NULL, updated INTEGER NOT NULL); CREATE TABLE IF NOT EXISTS dismissed(key TEXT PRIMARY KEY, updated TEXT NOT NULL);").map_err(|e| e.to_string())?;
        let client = Client::builder()
            .user_agent("github-dashboard-rust")
            .timeout(Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            #[cfg(test)]
            endpoint: None,
            db,
            client,
            users: Default::default(),
            budgets: Default::default(),
        })
    }
    pub fn default_path() -> PathBuf {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .or_else(|| dirs::home_dir().map(|p| p.join(".cache")))
            .unwrap_or_else(std::env::temp_dir)
            .join("github-dashboard/native.sqlite")
    }
    pub fn request(
        &self,
        instance: &Instance,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value> {
        let url = if path == "graphql" {
            if instance.host() == "github.com" {
                "https://api.github.com/graphql".into()
            } else {
                format!("https://{}/api/graphql", instance.host())
            }
        } else {
            format!("{}/{}", instance.api(), path)
        };
        #[cfg(test)]
        let url = if let Some(base) = &self.endpoint {
            format!("{base}/{path}")
        } else {
            url
        };
        self.request_url(instance, method, &url, body)
    }
    fn request_url(
        &self,
        instance: &Instance,
        method: Method,
        url: &str,
        body: Option<Value>,
    ) -> Result<Value> {
        let mut request = self
            .client
            .request(method, url)
            .bearer_auth(&instance.token)
            .header("Accept", "application/vnd.github+json");
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request
            .send()
            .map_err(|_| "Network request failed or timed out".to_string())?;
        let status = response.status();
        if !status.is_success() {
            return Err(format!(
                "GitHub HTTP {}{}",
                status.as_u16(),
                if status.as_u16() == 403 || status.as_u16() == 429 {
                    " — rate limited or access denied; retry next cycle"
                } else {
                    ""
                }
            ));
        }
        if status.as_u16() == 204 || status.as_u16() == 205 {
            return Ok(Value::Null);
        }
        let value: Value = response
            .json()
            .map_err(|_| "Invalid GitHub response".to_string())?;
        if value.get("errors").is_some() {
            return Err(
                "GitHub GraphQL request failed (permissions or unsupported server fields)".into(),
            );
        }
        Ok(value)
    }
    fn graphql(&self, i: &Instance, query: &str, variables: Value) -> Result<Value> {
        self.request(
            i,
            Method::POST,
            "graphql",
            Some(json!({"query":query,"variables":variables})),
        )
        .map(|v| v["data"].clone())
    }
    fn pages(&self, i: &Instance, path: &str) -> Result<Vec<Value>> {
        let mut values = vec![];
        for page in 1..=100 {
            let separator = if path.contains('?') { '&' } else { '?' };
            let result = self.request(
                i,
                Method::GET,
                &format!("{path}{separator}per_page=100&page={page}"),
                None,
            )?;
            let rows = result.as_array().ok_or("Expected list response")?;
            values.extend(rows.iter().cloned());
            if rows.len() < 100 {
                return Ok(values);
            }
        }
        Err("Pagination safety limit reached; keeping previous cache".into())
    }
    pub fn cached(&self, config: &Config) -> Board {
        let mut board = Board::default();
        for i in &config.instances {
            let row = self.db.query_row(
                "SELECT payload,updated FROM snapshots WHERE host=?1 AND credential=?2",
                params![i.host(), i.fingerprint()],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, u64>(1)?)),
            );
            if let Ok((payload, updated)) = row
                && let Ok(items) = serde_json::from_str::<Vec<Item>>(&payload)
            {
                board.items.extend(items);
                board.health.push(Health {
                    label: i.label(),
                    message: "Cached · connecting".into(),
                    updated,
                    remaining: None,
                });
            }
        }
        self.hide_dismissed(&mut board);
        board.items.retain(|item| item.kind == 0);
        board
    }
    fn hide_dismissed(&self, board: &mut Board) {
        board.items.retain(|item| {
            self.db
                .query_row(
                    "SELECT updated FROM dismissed WHERE key=?1",
                    [item.key()],
                    |r| r.get::<_, String>(0),
                )
                .ok()
                .as_deref()
                != Some(item.text("updatedAt"))
        });
    }
    pub fn dismiss(&self, item: &Item) -> Result<()> {
        self.db
            .execute(
                "INSERT OR REPLACE INTO dismissed VALUES (?1,?2)",
                params![item.key(), item.text("updatedAt")],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(test)]
    pub fn restore(&self) -> Result<()> {
        self.db
            .execute("DELETE FROM dismissed", [])
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    pub fn cycle(&mut self, config: &Config) -> Board {
        // Reconcile credentials before any network call, including failed authentication.
        let hosts: std::collections::HashSet<_> =
            config.instances.iter().map(Instance::host).collect();
        let cached_hosts: Vec<String> = self
            .db
            .prepare("SELECT host FROM snapshots")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .filter_map(|r| r.ok())
            .collect();
        for host in cached_hosts {
            if !hosts.contains(&host) {
                let _ = self
                    .db
                    .execute("DELETE FROM snapshots WHERE host=?1", [host]);
            }
        }
        let mut board = Board::default();
        for i in &config.instances {
            let _ = self.db.execute(
                "DELETE FROM snapshots WHERE host=?1 AND credential<>?2",
                params![i.host(), i.fingerprint()],
            );
            match self.fetch(i) {
                Ok((items, remaining)) => {
                    let updated = now();
                    let payload = serde_json::to_string(&items).unwrap();
                    let saved = self.db.execute(
                        "INSERT OR REPLACE INTO snapshots VALUES (?1,?2,?3,?4)",
                        params![i.host(), i.fingerprint(), payload, updated],
                    );
                    board.items.extend(items);
                    board.health.push(Health {
                        label: i.label(),
                        message: if saved.is_ok() {
                            "Up to date".into()
                        } else {
                            "Synced · cache write failed".into()
                        },
                        updated,
                        remaining: Some(remaining),
                    });
                }
                Err(error) => {
                    let cached = self.cached(&Config {
                        instances: vec![i.clone()],
                    });
                    let updated = cached.health.first().map_or(0, |h| h.updated);
                    board.items.extend(cached.items);
                    board.health.push(Health {
                        label: i.label(),
                        message: error,
                        updated,
                        remaining: None,
                    });
                }
            }
        }
        self.hide_dismissed(&mut board);
        board.items.retain(|item| item.kind == 0);
        board
    }
    fn fetch(&mut self, i: &Instance) -> Result<(Vec<Item>, u64)> {
        let fingerprint = i.fingerprint();
        if let Some((remaining, reset)) = self.budgets.get(&fingerprint)
            && *remaining < 200
            && now() < *reset
        {
            return Err(format!(
                "Rate limit paused · retry in {} minutes",
                (reset - now()).div_ceil(60)
            ));
        }
        let login = if let Some(user) = self.users.get(&fingerprint) {
            user.clone()
        } else {
            let user = self.request(i, Method::GET, "user", None)?;
            let login = user["login"]
                .as_str()
                .ok_or("Missing authenticated username")?
                .to_owned();
            self.users.insert(fingerprint, login.clone());
            login
        };
        let mut items = vec![];
        let mut remaining = u64::MAX;
        for (kind, qualifier) in ["author"].iter().enumerate() {
            let mut cursor = Value::Null;
            loop {
                let data = self.graphql(
                    i,
                    SEARCH,
                    json!({"q":format!("{qualifier}:{login} type:pr state:open"),"cursor":cursor}),
                )?;
                remaining = data["rateLimit"]["remaining"].as_u64().unwrap_or(0);
                let reset = data["rateLimit"]["resetAt"]
                    .as_str()
                    .and_then(|v| chrono::DateTime::parse_from_rfc3339(v).ok())
                    .map(|v| v.timestamp().max(0) as u64)
                    .unwrap_or(now() + 3600);
                self.budgets.insert(i.fingerprint(), (remaining, reset));
                for node in data["search"]["nodes"]
                    .as_array()
                    .ok_or("Missing PR list")?
                {
                    if node.get("id").is_some() {
                        items.push(Item {
                            instance: i.host(),
                            label: i.label(),
                            kind,
                            data: node.clone(),
                        });
                    }
                }
                if data["search"]["pageInfo"]["hasNextPage"] != true {
                    break;
                }
                if remaining < 200 {
                    return Err("Rate limit reserve reached; keeping cached snapshot".into());
                }
                let next = data["search"]["pageInfo"]["endCursor"].clone();
                if next.is_null() || next == cursor || items.len() >= 10_000 {
                    return Err("Invalid or excessive GitHub pagination; keeping cache".into());
                }
                cursor = next;
            }
            if remaining < 200 {
                return Err("Rate limit reserve reached; keeping cached snapshot".into());
            }
        }
        Ok((items, remaining))
    }
    pub fn details(&self, i: &Instance, item: &Item) -> Result<Value> {
        let base = format!("repos/{}/pulls/{}", item.repo(), item.data["number"]);
        let comments = self.pages(
            i,
            &format!(
                "repos/{}/issues/{}/comments",
                item.repo(),
                item.data["number"]
            ),
        )?;
        let reviews = self.pages(i, &format!("{base}/comments"))?;
        let files = self.pages(i, &format!("{base}/files"))?;
        Ok(json!({"comments":comments,"reviews":reviews,"files":files}))
    }
    pub fn action(
        &self,
        i: &Instance,
        item: &Item,
        action: &str,
        comment: Option<Value>,
    ) -> Result<()> {
        if item.kind == 2 {
            self.request(
                i,
                Method::DELETE,
                &format!("notifications/threads/{}", item.text("id")),
                None,
            )?;
            return Ok(());
        }
        if action == "dismiss" {
            return self.dismiss(item);
        }
        let base = format!("repos/{}/pulls/{}", item.repo(), item.data["number"]);
        if action == "approve" {
            self.request(
                i,
                Method::POST,
                &format!("{base}/reviews"),
                Some(json!({"event":"APPROVE"})),
            )?;
        } else if action == "comment" {
            self.request(i, Method::POST, &format!("{base}/comments"), comment)?;
        } else {
            let current = self.request(i, Method::GET, &base, None)?;
            let mutation = match action {
                "draft" if current["draft"] == true => "markPullRequestReadyForReview",
                "draft" => "convertPullRequestToDraft",
                "auto" if !current["auto_merge"].is_null() => "disablePullRequestAutoMerge",
                "auto" if current["draft"] == true => {
                    return Err("Mark this PR ready before enabling auto-merge".into());
                }
                "auto" => "enablePullRequestAutoMerge",
                _ => return Err("Unknown action".into()),
            };
            let extra = if mutation == "enablePullRequestAutoMerge" {
                ",mergeMethod:SQUASH"
            } else {
                ""
            };
            self.graphql(i, &format!("mutation($id:ID!){{{mutation}(input:{{pullRequestId:$id{extra}}}){{pullRequest{{id}}}}}}"), json!({"id":current["node_id"]}))?;
        }
        Ok(())
    }
}
const SEARCH: &str = r#"query($q:String!,$cursor:String){search(query:$q,type:ISSUE,first:100,after:$cursor){pageInfo{hasNextPage endCursor} nodes{... on PullRequest{id number title body url createdAt updatedAt isDraft mergeable mergeStateStatus reviewDecision additions deletions headRefName baseRefName author{login} repository{nameWithOwner autoMergeAllowed} commits(last:1){nodes{commit{oid statusCheckRollup{state}}}} reviews(last:50){nodes{state author{login}}} reviewThreads(first:100){nodes{isResolved comments{totalCount}}} autoMergeRequest{enabledAt} mergeQueueEntry{id} labels(first:20){nodes{name}} comments{totalCount}}}} rateLimit{remaining resetAt}}"#;

#[cfg(test)]
mod tests {
    use super::*;
    fn instance() -> Instance {
        Instance {
            domain: "https://ghe.example/api/v3".into(),
            token: "secret".into(),
            label: None,
        }
    }
    #[test]
    fn enterprise_urls_and_notification_links() {
        let i = instance();
        assert_eq!(i.api(), "https://ghe.example/api/v3");
        let item = Item {
            instance: i.host(),
            kind: 2,
            data: json!({"subject":{"url":"https://ghe.example/api/v3/repos/a/b/pulls/42"}}),
            ..Default::default()
        };
        assert_eq!(item.url(), "https://ghe.example/a/b/pull/42");
    }
    #[test]
    fn cache_survives_restart_but_never_credential_rotation() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cache.db");
        let i = instance();
        let item = Item {
            instance: i.host(),
            data: json!({"id":"one","updatedAt":"today"}),
            ..Default::default()
        };
        {
            let engine = Engine::open(path.clone()).unwrap();
            engine
                .db
                .execute(
                    "INSERT INTO snapshots VALUES (?1,?2,?3,?4)",
                    params![
                        i.host(),
                        i.fingerprint(),
                        serde_json::to_string(&vec![item.clone()]).unwrap(),
                        123
                    ],
                )
                .unwrap();
        }
        let engine = Engine::open(path).unwrap();
        assert_eq!(
            engine
                .cached(&Config {
                    instances: vec![i.clone()]
                })
                .items
                .len(),
            1
        );
        engine.dismiss(&item).unwrap();
        assert_eq!(
            engine
                .cached(&Config {
                    instances: vec![i.clone()]
                })
                .items
                .len(),
            0
        );
        engine.restore().unwrap();
        let mut rotated = i;
        rotated.token = "replacement".into();
        assert!(
            engine
                .cached(&Config {
                    instances: vec![rotated]
                })
                .items
                .is_empty()
        );
    }
    fn mock(responses: Vec<(u16, Value)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            let mut requests = vec![];
            for (status, body) in responses {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut bytes = vec![];
                loop {
                    let mut buf = [0; 4096];
                    let count = stream.read(&mut buf).unwrap();
                    if count == 0 {
                        break;
                    }
                    bytes.extend_from_slice(&buf[..count]);
                    if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&bytes[..end]).to_lowercase();
                        let length = headers
                            .lines()
                            .find_map(|l| l.strip_prefix("content-length: "))
                            .and_then(|v| v.parse::<usize>().ok())
                            .unwrap_or(0);
                        if bytes.len() >= end + 4 + length {
                            break;
                        }
                    }
                }
                requests.push(String::from_utf8(bytes).unwrap());
                let payload = body.to_string();
                write!(stream,"HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",payload.len()).unwrap();
            }
            requests
        });
        (url, thread)
    }
    #[test]
    fn full_sync_then_offline_preserves_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let mut engine = Engine::open(dir.path().join("db")).unwrap();
        let response = |id: &str| json!({"data":{"search":{"nodes":[{"id":id,"title":"Fixture PR"}],"pageInfo":{"hasNextPage":false}},"rateLimit":{"remaining":4500}}});
        let (url, server) = mock(vec![
            (200, json!({"login":"anton"})),
            (200, response("authored")),
            (503, json!({})),
        ]);
        engine.endpoint = Some(url);
        let config = Config {
            instances: vec![instance()],
        };
        let board = engine.cycle(&config);
        assert_eq!(board.items.len(), 1);
        assert_eq!(board.health[0].message, "Up to date");
        let offline = engine.cycle(&config);
        assert_eq!(offline.items.len(), 1);
        assert!(offline.health[0].message.contains("503"));
        let requests = server.join().unwrap();
        assert!(requests[1].contains("author:anton"));
        assert_eq!(requests.len(), 3);
        assert!(
            requests
                .iter()
                .all(|request| !request.contains("review-requested")
                    && !request.contains("/notifications"))
        );
        assert!(requests[0].contains("Bearer secret"));
    }
    #[test]
    fn draft_toggle_reads_current_upstream_state() {
        let dir = tempfile::tempdir().unwrap();
        let mut engine = Engine::open(dir.path().join("db")).unwrap();
        let (url, server) = mock(vec![
            (200, json!({"draft":true,"node_id":"PR_live"})),
            (200, json!({"data":{"ok":true}})),
        ]);
        engine.endpoint = Some(url);
        let item = Item {
            data: json!({"number":7,"repository":{"nameWithOwner":"a/b"},"isDraft":false}),
            ..Default::default()
        };
        engine.action(&instance(), &item, "draft", None).unwrap();
        let requests = server.join().unwrap();
        assert!(requests[0].starts_with("GET /repos/a/b/pulls/7"));
        assert!(requests[1].contains("markPullRequestReadyForReview"));
        assert!(requests[1].contains("PR_live"));
    }
    #[test]
    fn failed_write_is_reported_without_success() {
        let dir = tempfile::tempdir().unwrap();
        let mut engine = Engine::open(dir.path().join("db")).unwrap();
        let (url, server) = mock(vec![(403, json!({}))]);
        engine.endpoint = Some(url);
        let item = Item {
            data: json!({"number":7,"repository":{"nameWithOwner":"a/b"}}),
            ..Default::default()
        };
        assert!(
            engine
                .action(&instance(), &item, "approve", None)
                .unwrap_err()
                .contains("403")
        );
        assert!(server.join().unwrap()[0].contains("APPROVE"));
    }
    #[test]
    fn auto_merge_and_line_comment_and_notification_done() {
        let dir = tempfile::tempdir().unwrap();
        let mut engine = Engine::open(dir.path().join("db")).unwrap();
        let (url, server) = mock(vec![
            (
                200,
                json!({"draft":false,"node_id":"PR_live","auto_merge":null}),
            ),
            (200, json!({"data":{"ok":true}})),
            (201, json!({"id":9})),
            (204, Value::Null),
        ]);
        engine.endpoint = Some(url);
        let item = Item {
            data: json!({"number":7,"repository":{"nameWithOwner":"a/b"}}),
            ..Default::default()
        };
        engine.action(&instance(), &item, "auto", None).unwrap();
        engine.action(&instance(),&item,"comment",Some(json!({"body":"Please test","path":"src/main.rs","line":7,"side":"RIGHT","commit_id":"abc"}))).unwrap();
        let notification = Item {
            kind: 2,
            data: json!({"id":"123"}),
            ..Default::default()
        };
        engine
            .action(&instance(), &notification, "done", None)
            .unwrap();
        let requests = server.join().unwrap();
        assert!(requests[1].contains("enablePullRequestAutoMerge"));
        assert!(requests[1].contains("SQUASH"));
        assert!(requests[2].contains("commit_id"));
        assert!(requests[2].contains("Please test"));
        assert!(requests[3].starts_with("DELETE /notifications/threads/123"));
    }
    #[test]
    fn low_budget_pauses_future_cycles_without_more_network() {
        let dir = tempfile::tempdir().unwrap();
        let mut engine = Engine::open(dir.path().join("db")).unwrap();
        let i = instance();
        let (url, server) = mock(vec![
            (200, json!({"login":"anton"})),
            (
                200,
                json!({"data":{"search":{"nodes":[],"pageInfo":{"hasNextPage":false}},"rateLimit":{"remaining":199}}}),
            ),
        ]);
        engine.endpoint = Some(url);
        assert!(engine.fetch(&i).unwrap_err().contains("reserve"));
        assert!(engine.fetch(&i).unwrap_err().contains("paused"));
        assert_eq!(server.join().unwrap().len(), 2);
    }
}
