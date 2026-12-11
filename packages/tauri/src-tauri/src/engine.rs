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
fn config_file_path() -> Result<PathBuf> {
    let root = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|p| p.join(".config")))
        .ok_or("No home directory")?;
    Ok(root.join("github-dashboard/config.yml"))
}
pub fn config_path() -> String {
    config_file_path()
        .unwrap_or_else(|_| std::env::temp_dir().join("github-dashboard/config.yml"))
        .to_string_lossy()
        .into_owned()
}
pub fn config() -> Result<Config> {
    let path = config_file_path()?;
    let text = std::fs::read_to_string(&path)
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
    pub data: Value,
}
impl Item {
    pub fn text(&self, key: &str) -> &str {
        self.data[key].as_str().unwrap_or("")
    }
    pub fn key(&self) -> String {
        format!("{}:{}", self.instance, self.data["id"])
    }
    pub fn repo(&self) -> &str {
        self.data["repository"]["nameWithOwner"]
            .as_str()
            .unwrap_or("")
    }
    fn pr_coords(&self) -> Result<(&str, u64)> {
        let repo = self.repo();
        let mut parts = repo.split('/');
        let valid_seg = |s: &str| {
            !s.is_empty()
                && s != "."
                && s != ".."
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        };
        let valid_repo = matches!(
            (parts.next(), parts.next(), parts.next()),
            (Some(owner), Some(name), None) if valid_seg(owner) && valid_seg(name)
        );
        if !valid_repo {
            return Err("Invalid repository name on PR item".into());
        }
        let number = self.data["number"]
            .as_u64()
            .filter(|&n| n > 0)
            .ok_or("Invalid PR number on PR item")?;
        Ok((repo, number))
    }
}

fn send_request(
    client: &Client,
    endpoint: Option<&str>,
    instance: &Instance,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> Result<Value> {
    let url = if let Some(base) = endpoint {
        format!("{base}/{path}")
    } else if path == "graphql" {
        if instance.host() == "github.com" {
            "https://api.github.com/graphql".into()
        } else {
            format!("https://{}/api/graphql", instance.host())
        }
    } else {
        format!("{}/{}", instance.api(), path)
    };
    let mut request = client
        .request(method, &url)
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
    if let Some(errors) = value.get("errors") {
        let detail = errors
            .as_array()
            .and_then(|arr| arr.first())
            .and_then(|e| e.get("message"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|m| !m.is_empty());
        return Err(match detail {
            Some(msg) => {
                let truncated: String = msg.chars().take(200).collect();
                format!("GitHub GraphQL error: {truncated}")
            }
            None => {
                "GitHub GraphQL request failed (permissions or unsupported server fields)".into()
            }
        });
    }
    Ok(value)
}

fn preferred_merge_method(pr: &Value) -> &'static str {
    let repo = &pr["base"]["repo"];
    if repo["allow_squash_merge"].as_bool() != Some(false) {
        "SQUASH"
    } else if repo["allow_merge_commit"].as_bool() == Some(true) {
        "MERGE"
    } else if repo["allow_rebase_merge"].as_bool() == Some(true) {
        "REBASE"
    } else {
        "SQUASH"
    }
}

struct FetchOutcome {
    result: Result<(Vec<Item>, u64)>,
    user: Option<String>,
    budget: Option<(u64, u64)>,
    limit: Option<u64>,
}

fn fetch_instance(
    client: &Client,
    endpoint: Option<&str>,
    i: &Instance,
    cached_user: Option<&str>,
    cached_budget: Option<(u64, u64)>,
) -> FetchOutcome {
    let mut outcome = FetchOutcome {
        result: Ok((vec![], u64::MAX)),
        user: None,
        budget: None,
        limit: None,
    };
    if let Some((remaining, reset)) = cached_budget
        && remaining < 200
        && now() < reset
    {
        outcome.result = Err(format!(
            "Rate limit paused · retry in {} minutes",
            (reset - now()).div_ceil(60)
        ));
        return outcome;
    }
    let login = if let Some(user) = cached_user {
        user.to_owned()
    } else {
        match send_request(client, endpoint, i, Method::GET, "user", None).and_then(|u| {
            u["login"]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| "Missing authenticated username".to_string())
        }) {
            Ok(login) => {
                outcome.user = Some(login.clone());
                login
            }
            Err(e) => {
                outcome.result = Err(e);
                return outcome;
            }
        }
    };
    let mut items = vec![];
    let mut remaining = u64::MAX;
    for qualifier in ["author"] {
        let mut cursor = Value::Null;
        loop {
            let data = match send_request(
                client,
                endpoint,
                i,
                Method::POST,
                "graphql",
                Some(json!({
                    "query": SEARCH,
                    "variables": {"q": format!("{qualifier}:{login} type:pr state:open"), "cursor": cursor}
                })),
            ) {
                Ok(v) => v["data"].clone(),
                Err(e) => {
                    outcome.result = Err(e);
                    return outcome;
                }
            };
            remaining = data["rateLimit"]["remaining"].as_u64().unwrap_or(0);
            let reset = data["rateLimit"]["resetAt"]
                .as_str()
                .and_then(|v| chrono::DateTime::parse_from_rfc3339(v).ok())
                .map(|v| v.timestamp().max(0) as u64)
                .unwrap_or(now() + 3600);
            outcome.budget = Some((remaining, reset));
            if let Some(limit) = data["rateLimit"]["limit"].as_u64() {
                outcome.limit = Some(limit);
            }
            let Some(nodes) = data["search"]["nodes"].as_array() else {
                outcome.result = Err("Missing PR list".into());
                return outcome;
            };
            for node in nodes {
                if node.get("id").is_some() {
                    items.push(Item {
                        instance: i.host(),
                        label: i.label(),
                        data: node.clone(),
                    });
                }
            }
            if data["search"]["pageInfo"]["hasNextPage"] != true {
                break;
            }
            if remaining < 200 {
                outcome.result = Err("Rate limit reserve reached; keeping cached snapshot".into());
                return outcome;
            }
            let next = data["search"]["pageInfo"]["endCursor"].clone();
            if next.is_null() || next == cursor || items.len() >= 10_000 {
                outcome.result =
                    Err("Invalid or excessive GitHub pagination; keeping cache".into());
                return outcome;
            }
            cursor = next;
        }
        if remaining < 200 {
            outcome.result = Err("Rate limit reserve reached; keeping cached snapshot".into());
            return outcome;
        }
    }
    outcome.result = Ok((items, remaining));
    outcome
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Health {
    pub label: String,
    pub message: String,
    pub updated: u64,
    pub remaining: Option<u64>,
    /// GraphQL points per hour for this token, when known.
    pub limit: Option<u64>,
    /// Unix seconds when the rate-limit window resets, when known.
    pub reset: Option<u64>,
}
#[derive(Clone, Default, Serialize)]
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
    limits: std::collections::HashMap<String, u64>,
}
impl Engine {
    pub fn open(path: PathBuf) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let db = Connection::open(path).map_err(|e| e.to_string())?;
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA busy_timeout=5000; CREATE TABLE IF NOT EXISTS snapshots(host TEXT PRIMARY KEY, credential TEXT NOT NULL, payload TEXT NOT NULL, updated INTEGER NOT NULL); CREATE TABLE IF NOT EXISTS dismissed(key TEXT PRIMARY KEY, updated TEXT NOT NULL);").map_err(|e| e.to_string())?;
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
            limits: Default::default(),
        })
    }
    pub fn default_path() -> PathBuf {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .or_else(|| dirs::home_dir().map(|p| p.join(".cache")))
            .unwrap_or_else(std::env::temp_dir)
            .join("github-dashboard/tauri.sqlite")
    }
    fn test_endpoint(&self) -> Option<&str> {
        #[cfg(test)]
        {
            self.endpoint.as_deref()
        }
        #[cfg(not(test))]
        {
            None
        }
    }
    pub fn request(
        &self,
        instance: &Instance,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value> {
        send_request(
            &self.client,
            self.test_endpoint(),
            instance,
            method,
            path,
            body,
        )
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
                    limit: None,
                    reset: None,
                });
            }
        }
        self.hide_dismissed(&mut board);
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
            .and_then(|mut stmt| {
                stmt.query_map([], |r| r.get(0))
                    .map(|rows| rows.filter_map(|r| r.ok()).collect())
            })
            .unwrap_or_default();
        for host in cached_hosts {
            if !hosts.contains(&host) {
                let _ = self
                    .db
                    .execute("DELETE FROM snapshots WHERE host=?1", [host]);
            }
        }
        for i in &config.instances {
            let _ = self.db.execute(
                "DELETE FROM snapshots WHERE host=?1 AND credential<>?2",
                params![i.host(), i.fingerprint()],
            );
        }
        let endpoint = self.test_endpoint();
        let outcomes: Vec<FetchOutcome> = if config.instances.len() <= 1 {
            config
                .instances
                .iter()
                .map(|i| {
                    let fp = i.fingerprint();
                    fetch_instance(
                        &self.client,
                        endpoint,
                        i,
                        self.users.get(&fp).map(String::as_str),
                        self.budgets.get(&fp).copied(),
                    )
                })
                .collect()
        } else {
            std::thread::scope(|s| {
                let handles: Vec<_> = config
                    .instances
                    .iter()
                    .map(|i| {
                        let client = &self.client;
                        let fp = i.fingerprint();
                        let cached_user = self.users.get(&fp).map(String::as_str);
                        let cached_budget = self.budgets.get(&fp).copied();
                        s.spawn(move || {
                            fetch_instance(client, endpoint, i, cached_user, cached_budget)
                        })
                    })
                    .collect();
                handles
                    .into_iter()
                    .map(|h| {
                        h.join().unwrap_or_else(|_| FetchOutcome {
                            result: Err("Instance sync thread panicked".into()),
                            user: None,
                            budget: None,
                            limit: None,
                        })
                    })
                    .collect()
            })
        };
        let mut board = Board::default();
        for (i, outcome) in config.instances.iter().zip(outcomes) {
            let fp = i.fingerprint();
            if let Some(user) = outcome.user {
                self.users.insert(fp.clone(), user);
            }
            if let Some(budget) = outcome.budget {
                self.budgets.insert(fp.clone(), budget);
            }
            if let Some(limit) = outcome.limit {
                self.limits.insert(fp.clone(), limit);
            }
            match outcome.result {
                Ok((items, remaining)) => {
                    let updated = now();
                    let saved = serde_json::to_string(&items)
                        .map_err(|e| e.to_string())
                        .and_then(|payload| {
                            self.db
                                .execute(
                                    "INSERT OR REPLACE INTO snapshots VALUES (?1,?2,?3,?4)",
                                    params![i.host(), fp, payload, updated],
                                )
                                .map_err(|e| e.to_string())
                        });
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
                        limit: self.limits.get(&fp).copied(),
                        reset: self.budgets.get(&fp).map(|b| b.1),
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
                        limit: None,
                        reset: None,
                    });
                }
            }
        }
        self.hide_dismissed(&mut board);
        board
    }
    #[cfg(test)]
    fn fetch(&mut self, i: &Instance) -> Result<(Vec<Item>, u64)> {
        let fp = i.fingerprint();
        let outcome = fetch_instance(
            &self.client,
            self.test_endpoint(),
            i,
            self.users.get(&fp).map(String::as_str),
            self.budgets.get(&fp).copied(),
        );
        if let Some(user) = outcome.user {
            self.users.insert(fp.clone(), user);
        }
        if let Some(budget) = outcome.budget {
            self.budgets.insert(fp.clone(), budget);
        }
        if let Some(limit) = outcome.limit {
            self.limits.insert(fp, limit);
        }
        outcome.result
    }
    pub fn details(&self, i: &Instance, item: &Item) -> Result<Value> {
        let (repo, number) = item.pr_coords()?;
        let base = format!("repos/{repo}/pulls/{number}");
        let pr = self.request(i, Method::GET, &base, None)?;
        let comments = self.pages(i, &format!("repos/{repo}/issues/{number}/comments"))?;
        let reviews = self.pages(i, &format!("{base}/comments"))?;
        let files = self.pages(i, &format!("{base}/files"))?;
        Ok(json!({
            "headSha": pr["head"]["sha"],
            "comments": comments,
            "reviews": reviews,
            "files": files
        }))
    }
    pub fn action(
        &self,
        i: &Instance,
        item: &Item,
        action: &str,
        comment: Option<Value>,
    ) -> Result<()> {
        if action == "dismiss" {
            return self.dismiss(item);
        }
        let (repo, number) = item.pr_coords()?;
        let base = format!("repos/{repo}/pulls/{number}");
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
                format!(",mergeMethod:{}", preferred_merge_method(&current))
            } else {
                String::new()
            };
            self.graphql(i, &format!("mutation($id:ID!){{{mutation}(input:{{pullRequestId:$id{extra}}}){{pullRequest{{id}}}}}}"), json!({"id":current["node_id"]}))?;
        }
        Ok(())
    }
}
const SEARCH: &str = r#"query($q:String!,$cursor:String){search(query:$q,type:ISSUE,first:100,after:$cursor){pageInfo{hasNextPage endCursor} nodes{... on PullRequest{id number title body url createdAt updatedAt isDraft mergeable mergeStateStatus reviewDecision additions deletions changedFiles headRefName baseRefName author{login} repository{nameWithOwner autoMergeAllowed} commits(last:1){totalCount nodes{commit{oid statusCheckRollup{state}}}} reviews(last:50){nodes{state author{login}}} reviewThreads(first:100){nodes{isResolved comments{totalCount}}} autoMergeRequest{enabledAt} mergeQueueEntry{id} labels(first:20){nodes{name}} comments{totalCount}}}} rateLimit{limit remaining resetAt}}"#;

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
    fn enterprise_urls() {
        let i = instance();
        assert_eq!(i.api(), "https://ghe.example/api/v3");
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
    fn auto_merge_and_line_comment() {
        let dir = tempfile::tempdir().unwrap();
        let mut engine = Engine::open(dir.path().join("db")).unwrap();
        let (url, server) = mock(vec![
            (
                200,
                json!({"draft":false,"node_id":"PR_live","auto_merge":null}),
            ),
            (200, json!({"data":{"ok":true}})),
            (201, json!({"id":9})),
        ]);
        engine.endpoint = Some(url);
        let item = Item {
            data: json!({"number":7,"repository":{"nameWithOwner":"a/b"}}),
            ..Default::default()
        };
        engine.action(&instance(), &item, "auto", None).unwrap();
        engine.action(&instance(),&item,"comment",Some(json!({"body":"Please test","path":"src/main.rs","line":7,"side":"RIGHT","commit_id":"abc"}))).unwrap();
        let requests = server.join().unwrap();
        assert!(requests[1].contains("enablePullRequestAutoMerge"));
        assert!(requests[1].contains("SQUASH"));
        assert!(requests[2].contains("commit_id"));
        assert!(requests[2].contains("Please test"));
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
    #[test]
    fn invalid_pr_coords_rejected_before_network() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Engine::open(dir.path().join("db")).unwrap();
        let bad_repo = Item {
            data: json!({"number":7,"repository":{"nameWithOwner":"../etc/passwd"}}),
            ..Default::default()
        };
        assert!(
            engine
                .details(&instance(), &bad_repo)
                .unwrap_err()
                .contains("Invalid repository")
        );
        let bad_num = Item {
            data: json!({"number":0,"repository":{"nameWithOwner":"a/b"}}),
            ..Default::default()
        };
        assert!(
            engine
                .action(&instance(), &bad_num, "approve", None)
                .unwrap_err()
                .contains("Invalid PR number")
        );
    }
    #[test]
    fn graphql_error_message_is_surfaced() {
        let dir = tempfile::tempdir().unwrap();
        let mut engine = Engine::open(dir.path().join("db")).unwrap();
        let (url, server) = mock(vec![(
            200,
            json!({"errors":[{"message":"Auto merge is not allowed for this repository"}]}),
        )]);
        engine.endpoint = Some(url);
        let err = engine
            .graphql(&instance(), "query{}", json!({}))
            .unwrap_err();
        assert!(err.contains("Auto merge is not allowed"));
        server.join().unwrap();
    }
    #[test]
    fn auto_merge_respects_repository_allowed_merge_methods() {
        let dir = tempfile::tempdir().unwrap();
        let mut engine = Engine::open(dir.path().join("db")).unwrap();
        let (url, server) = mock(vec![
            (
                200,
                json!({
                    "draft": false,
                    "node_id": "PR_rebase",
                    "auto_merge": null,
                    "base": {"repo": {
                        "allow_squash_merge": false,
                        "allow_merge_commit": false,
                        "allow_rebase_merge": true
                    }}
                }),
            ),
            (200, json!({"data":{"ok":true}})),
        ]);
        engine.endpoint = Some(url);
        let item = Item {
            data: json!({"number":7,"repository":{"nameWithOwner":"a/b"}}),
            ..Default::default()
        };
        engine.action(&instance(), &item, "auto", None).unwrap();
        let requests = server.join().unwrap();
        assert!(requests[1].contains("mergeMethod:REBASE"));
    }
}
