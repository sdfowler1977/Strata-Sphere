use super::*;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::thread;
#[path = "history.rs"]
mod history;
#[path = "transcript.rs"]
mod transcript;
#[path = "tune.rs"]
mod tune;
type Sessions = Arc<Mutex<VecDeque<(String, Turn)>>>;
#[derive(Clone)]
pub struct Host {
    pub port: u16,
    sessions: Sessions,
    sync: Arc<Mutex<()>>,
    history: Option<Arc<history::Store>>,
}
#[derive(Default)]
struct Turn {
    live: bool,
    interrupted: bool,
    save_error: bool,
    dirty: bool,
    workspace: String,
    sync_error: String,
    replay: bool,
    title: String,
    lines: VecDeque<Json>,
    tools: BTreeMap<String, String>,
    questions: BTreeMap<String, Json>,
    status: String,
    request: String,
}
fn id(q: &Json, k: &str) -> Result<String> {
    let v = field(q, k)?;
    if v.len() > 128
        || !v.starts_with(|c: char| c.is_ascii_alphanumeric())
        || !v
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err(format!("Invalid {k}"));
    }
    Ok(v.into())
}
fn rows(v: &Json, k: &str, fields: &[&str], count: usize) -> Json {
    Arr(list(v, k)
        .iter()
        .take(count)
        .map(|x| select(x, fields))
        .collect())
}
impl Turn {
    fn line(&mut self, role: &str, text: &str) {
        self.lines
            .push_back(obj(vec![("role", s(role)), ("text", s(text))]));
    }
    fn frame(&mut self, f: &Json) -> bool {
        let ty = t(f, "type");
        if !t(f, "requestId").is_empty() {
            self.request = t(f, "requestId").into()
        }
        match ty {
            "start" | "queued" => {
                self.status = if ty == "queued" { "Queued" } else { "Starting" }.into()
            }
            "reasoning" => self.status = "Thinking".into(),
            "delta" => {
                if self.replay {
                    if self
                        .lines
                        .back()
                        .is_some_and(|v| t(v, "role") == "assistant")
                    {
                        self.lines.pop_back();
                    }
                    self.replay = false;
                }
                self.status = "Responding".into();
                if !self
                    .lines
                    .back()
                    .is_some_and(|v| t(v, "role") == "assistant")
                {
                    self.line("assistant", "")
                }
                if let Some(Obj(o)) = self.lines.back_mut() {
                    if let Some(Str(body)) = o.get_mut("text") {
                        body.push_str(t(f, "text"));
                    }
                }
            }
            "agent-question" => {
                if self.questions.len() < 16 {
                    self.questions
                        .insert(t(f, "callId").into(), g(f, "questions").clone());
                }
            }
            "agent-question-end" => {
                self.questions.remove(t(f, "callId"));
            }
            "agent-tool" => {
                let tool = g(f, "tool");
                if self.tools.len() < 64 || self.tools.contains_key(t(tool, "id")) {
                    self.tools.insert(
                        t(tool, "id").into(),
                        short(&format!("{} · {}", t(tool, "name"), t(tool, "state")), 140),
                    );
                }
            }
            "queued-message" if t(f, "state") == "delivered" => {
                self.line("user", t(g(f, "message"), "text"))
            }
            "notice" => self.line("notice", t(f, "message")),
            "error" => {
                self.status = format!(
                    "Failed · {}",
                    short(&[t(f, "message"), t(f, "error")].concat(), 350)
                );
                return true;
            }
            "done" => {
                self.status = if yes(f, "cancelled") {
                    "Stopped"
                } else {
                    "Complete"
                }
                .into();
                return true;
            }
            _ => {}
        }
        false
    }
    fn view(&self) -> Json {
        obj(vec![
            ("live", Bool(self.live)),
            ("status", s(&self.status)),
            ("saveError", Bool(self.save_error)),
            ("requestId", s(&self.request)),
            ("lines", Arr(vec![])),
            ("tools", Arr(self.tools.values().map(|x| s(x)).collect())),
            (
                "questions",
                Arr(self
                    .questions
                    .iter()
                    .map(|(id, q)| obj(vec![("callId", s(id)), ("items", q.clone())]))
                    .collect()),
            ),
        ])
    }
}
impl Host {
    pub fn new(port: u16) -> Self {
        Self {
            port,
            sessions: Default::default(),
            sync: Default::default(),
            history: None,
        }
    }
    fn get(&self, path: &str) -> Result<Json> {
        http::call(self.port, "GET", path, &Null)
    }
    fn post(&self, path: &str, payload: Json) -> Result<Json> {
        http::call(self.port, "POST", path, &payload)
    }
    fn access<T>(&self, key: &str, f: impl FnOnce(&mut Turn) -> T) -> Result<T> {
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "Session store unavailable")?;
        let item = sessions
            .iter_mut()
            .find(|(k, _)| k == key)
            .ok_or("No local view")?;
        Ok(f(&mut item.1))
    }
    fn consume(&self, key: &str, attach: bool, request: Json) -> Result<()> {
        let path = if attach {
            "/api/chat/attach"
        } else {
            "/api/chat/stream"
        };
        let mut body = http::open(self.port, "POST", path, &request, true)?;
        let mut pending = Vec::new();
        let mut last = std::time::Instant::now();
        loop {
            let chunk = body.next()?;
            let end = chunk.is_none();
            if let Some(block) = chunk {
                pending.extend(block)
            } else {
                pending.push(b'\n')
            }
            let mut used = 0;
            for (i, b) in pending.iter().enumerate() {
                if *b != b'\n' {
                    continue;
                }
                let line = std::str::from_utf8(&pending[used..i])
                    .map_err(|_| "Invalid stream encoding")?
                    .trim();
                used = i + 1;
                if !line.is_empty()
                    && self.access(key, |turn| parse(line).map(|f| turn.frame(&f)))??
                {
                    return Ok(());
                }
            }
            pending.drain(..used);
            if last.elapsed() >= Duration::from_secs(8) {
                self.checkpoint(key);
                last = std::time::Instant::now();
            }
            if pending.len() > 1024 * 1024 {
                return Err("Oversized chat event".into());
            }
            if end {
                return Err("Stream ended. Check active chats to reattach.".into());
            }
        }
    }
    fn begin(&self, q: &Json, attach: bool) -> Result<Json> {
        let key = if t(q, "sessionId").is_empty() && !attach {
            format!("sphere-{}", nonce()?)
        } else {
            id(q, "sessionId")?
        };
        if !attach {
            self.recover(&key)?;
            if yes(q, "sync") && !t(q, "sessionId").is_empty() {
                self.refresh_chat(&key)?;
            }
        }
        let sync = yes(q, "sync") && !attach;
        let mut body = if attach {
            select(q, &["requestId"])
        } else {
            select(
                q,
                &[
                    "message",
                    "nativeModelId",
                    "thinking",
                    "mode",
                    "workspaceId",
                    "remoteModel",
                    "thinkingBudget",
                ],
            )
        };
        put(&mut body, "sessionId", s(&key));
        if !attach {
            if t(&body, "message").trim().is_empty() {
                return Err("Enter a message".into());
            }
            put(&mut body, "agent", Bool(true));
        }
        {
            let mut sessions = self
                .sessions
                .lock()
                .map_err(|_| "Session store unavailable")?;
            let mut turn = if let Some(i) = sessions.iter().position(|(k, _)| k == &key) {
                if sessions[i].1.live && attach {
                    return Ok(obj(vec![("sessionId", s(&key))]));
                }
                if sessions[i].1.live {
                    return Err(
                        "This session is already streaming. Use Steer to add instructions.".into(),
                    );
                }
                sessions.remove(i).unwrap().1
            } else {
                Turn::default()
            };
            if sessions.len() >= 32 {
                let i = sessions
                    .iter()
                    .position(|(_, x)| !x.live && !x.dirty)
                    .ok_or("All live session slots in use")?;
                sessions.remove(i);
            }
            if !attach {
                if sync {
                    turn.dirty = true;
                    if !t(q, "workspaceId").is_empty() {
                        turn.workspace = t(q, "workspaceId").into()
                    }
                }
                let history = turn
                    .lines
                    .iter()
                    .filter(|v| matches!(t(v, "role"), "user" | "assistant"))
                    .map(|v| {
                        obj(vec![
                            ("role", g(v, "role").clone()),
                            ("content", g(v, "text").clone()),
                        ])
                    })
                    .collect();
                put(&mut body, "history", Arr(history));
                if turn.title.is_empty() {
                    turn.title = short(t(q, "message"), 64)
                }
                turn.line("user", t(q, "message"));
            }
            turn.replay = attach
                && turn
                    .lines
                    .back()
                    .is_some_and(|m| t(m, "role") == "assistant");
            turn.interrupted = false;
            turn.questions.clear();
            turn.tools.clear();
            turn.request = t(q, "requestId").into();
            turn.live = true;
            turn.status = "Connecting".into();
            sessions.push_back((key.clone(), turn));
        }
        self.checkpoint(&key);
        let host = self.clone();
        let chat = key.clone();
        let worker = thread::Builder::new().spawn(move || {
            let result = host.consume(&chat, attach, body);
            let _ = host.access(&chat, |turn| {
                turn.live = false;
                if let Err(e) = result {
                    turn.interrupted = !turn.request.is_empty();
                    turn.status = e
                }
            });
            host.checkpoint(&chat);
            if sync || attach && host.access(&chat, |v| v.dirty).unwrap_or(false) {
                if let Err(e) = host.refresh_chat(&chat) {
                    let _ = host.access(&chat, |v| v.sync_error = e);
                }
            }
        });
        if let Err(e) = worker {
            self.access(&key, |v| v.live = false)?;
            return Err(io(e));
        }
        Ok(obj(vec![("sessionId", s(&key))]))
    }
    fn engine(&self) -> Json {
        let Ok(v) = self.get("/api/health") else {
            return Null;
        };
        let b = g(&v, "backend");
        if !yes(b, "loaded") || t(b, "modelId").is_empty() {
            return Null;
        }
        let mut data = select(b, &["modelId", "loaded", "context", "kind", "name"]);
        if let Ok(providers) = self.get("/api/model-providers") {
            if let Some(p) = list(&providers, "connections").iter().find(|c| {
                !t(b, "baseUrl").is_empty()
                    && t(c, "baseUrl").trim_end_matches('/')
                        == t(b, "baseUrl").trim_end_matches('/')
                    && list(c, "models")
                        .iter()
                        .any(|m| t(m, "id") == t(b, "modelId"))
            }) {
                put(&mut data, "connectionId", g(p, "id").clone());
            }
        }
        data
    }
    pub fn handle(&self, q: &Json) -> Result<Json> {
        let op = field(q, "op")?;
        match op {
            "ping" => Ok(obj(vec![("protocol", s("sphere1")), ("version", s("7"))])),
            "status" => {
                let api = self.get("/api/agent/status")?;
                let native = self.get("/api/native")?;
                let mut status = select(&native, &["defaultId", "checking", "available"]);
                put(
                    &mut status,
                    "instances",
                    rows(
                        &native,
                        "instances",
                        &["id", "label", "model", "state", "apiModelId"],
                        64,
                    ),
                );
                put(
                    &mut status,
                    "harness",
                    select(g(&api, "harness"), &["version"]),
                );
                put(
                    &mut status,
                    "agent",
                    select(&api, &["state", "activeTurns", "pendingApprovals"]),
                );
                if list(&status, "instances").is_empty() {
                    put(&mut status, "backend", self.engine());
                }
                Ok(status)
            }
            "catalog" => {
                let v = self.get("/api/native")?;
                let catalog = g(&v, "catalog");
                let mut families = Vec::new();
                for f in list(catalog, "families") {
                    let mut row = select(f, &["family", "title", "about"]);
                    put(
                        &mut row,
                        "sizes",
                        rows(
                            f,
                            "sizes",
                            &[
                                "id",
                                "model",
                                "about",
                                "download_gb",
                                "ram_needed_gb",
                                "on_this_pc",
                                "installed",
                                "images",
                                "needsNewerEngine",
                            ],
                            180,
                        ),
                    );
                    families.push(row);
                }
                Ok(obj(vec![
                    ("families", Arr(families)),
                    ("downloadFreeBytes", g(&v, "downloadFreeBytes").clone()),
                ]))
            }
            "planInstall" | "install" => {
                let family = id(q, "family")?;
                let model = field(q, "model")?;
                let v = self.get("/api/native")?;
                let size = list(g(&v, "catalog"), "families")
                    .iter()
                    .find(|f| t(f, "family") == family)
                    .and_then(|f| list(f, "sizes").iter().find(|x| t(x, "model") == model))
                    .ok_or("That quant is no longer in the host catalog. Refresh the list.")?;
                let mut args = obj(vec![
                    ("family", s(&family)),
                    ("model", s(model)),
                    (
                        "vision",
                        s(if yes(q, "vision") && yes(size, "images") {
                            "yes"
                        } else {
                            "no"
                        }),
                    ),
                    ("loadAfter", Bool(yes(q, "loadAfter"))),
                ]);
                if let Num(_) = g(q, "context") {
                    put(&mut args, "context", g(q, "context").clone())
                }
                if op == "planInstall" {
                    let plan = self.post("/api/native/plan", args)?;
                    let mut data = select(
                        size,
                        &[
                            "id",
                            "model",
                            "about",
                            "download_gb",
                            "ram_needed_gb",
                            "on_this_pc",
                            "images",
                        ],
                    );
                    put(
                        &mut data,
                        "plan",
                        select(
                            g(&plan, "plan"),
                            &[
                                "disk_short",
                                "download_gb",
                                "disk_gb",
                                "memory_gb",
                                "context",
                                "summary",
                            ],
                        ),
                    );
                    Ok(data)
                } else {
                    let job = self.post(
                        "/api/native/operations",
                        obj(vec![("kind", s("install")), ("args", args)]),
                    )?;
                    Ok(select(&job, &["id", "kind", "state", "summary"]))
                }
            }
            "discoverProvider" | "saveProvider" => {
                let mut draft = select(
                    q,
                    &[
                        "id",
                        "name",
                        "protocol",
                        "apiKey",
                        "baseUrl",
                        "models",
                        "reasoningFormat",
                    ],
                );
                put(&mut draft, "kind", s("custom"));
                if op == "discoverProvider" {
                    let data = self.post("/api/model-providers/discover", draft)?;
                    Ok(rows(
                        &data,
                        "models",
                        &[
                            "id",
                            "name",
                            "contextMax",
                            "maxOutput",
                            "vision",
                            "reasoning",
                        ],
                        200,
                    ))
                } else {
                    self.post("/api/model-providers", draft)?;
                    Ok(Null)
                }
            }
            "network" => {
                let v = self.get("/api/serving")?;
                let mut state = select(&v, &["running", "pauseServing"]);
                put(
                    &mut state,
                    "sharing",
                    select(g(&v, "sharing"), &["active", "url", "warning"]),
                );
                put(
                    &mut state,
                    "keySet",
                    Bool(yes(g(&v, "access"), "apiKeySet")),
                );
                put(
                    &mut state,
                    "stats",
                    select(
                        g(&v, "stats"),
                        &["running", "waiting", "completed", "failed", "tokensOut"],
                    ),
                );
                Ok(state)
            }
            "share" | "pauseServing" => {
                let Bool(enabled) = g(q, "enabled") else {
                    return Err("Choose on or off.".into());
                };
                if op == "share" {
                    self.post("/api/serving/share", obj(vec![("enabled", Bool(*enabled))]))?;
                } else {
                    http::call(
                        self.port,
                        "PATCH",
                        "/api/serving",
                        &obj(vec![("pauseServing", Bool(*enabled))]),
                    )?;
                }
                Ok(Null)
            }
            "servingKey" => {
                let key = field(q, "apiKey")?.trim();
                if key.is_empty() {
                    return Err("Enter the new API key.".into());
                }
                http::call(
                    self.port,
                    "PATCH",
                    "/api/serving",
                    &obj(vec![("apiKey", s(key))]),
                )?;
                Ok(Null)
            }
            "hardware" | "tuning" => {
                let v = self.get("/api/native")?;
                let mut info = hardware(&v);
                put(&mut info, "models", model_rows(&v));
                if op == "tuning" {
                    let model = id(q, "model")?;
                    let settings = self.get(&format!("/api/native/models/{model}/settings"))?;
                    put(
                        &mut info,
                        "values",
                        select(
                            g(&settings, "values"),
                            &[
                                "gpu_order",
                                "layer_split",
                                "parallel",
                                "vram_elastic",
                                "vram_reserve_mib",
                                "split_skip_if_fits",
                            ],
                        ),
                    );
                }
                Ok(info)
            }
            "hostSettings" => {
                let mut v = obj(vec![]);
                for k in [
                    "auto-load",
                    "prompt-cache-spread",
                    "ram-reserve",
                    "model-port",
                    "download-source",
                ] {
                    let value = match self.get(&format!("/api/native/{k}")) {
                        Ok(data) => data,
                        Err(e) if e.starts_with("Strata 404 ") => continue,
                        Err(e) => return Err(e),
                    };
                    put(
                        &mut v,
                        k,
                        select(
                            &value,
                            &["enabled", "gib", "port", "defaultPort", "source", "choices"],
                        ),
                    );
                }
                Ok(v)
            }
            "setHost" => {
                let path = field(q, "name")?;
                let k = match path {
                    "auto-load" | "prompt-cache-spread" => "enabled",
                    "model-port" => "port",
                    "download-source" => "source",
                    "ram-reserve" => "gib",
                    _ => return Err("Unknown host setting".into()),
                };
                self.post(
                    &format!("/api/native/{path}"),
                    obj(vec![(k, g(q, "value").clone())]),
                )?;
                Ok(Null)
            }
            "models" => {
                let v = self.get("/api/native")?;
                let mut r = select(
                    &v,
                    &["available", "defaultId", "error", "checking", "summary"],
                );
                put(&mut r, "models", model_rows(&v));
                put(&mut r, "hardware", hardware(&v));
                put(&mut r, "backend", self.engine());
                put(
                    &mut r,
                    "instances",
                    rows(
                        &v,
                        "instances",
                        &[
                            "id",
                            "label",
                            "model",
                            "family",
                            "state",
                            "status",
                            "context",
                            "ready",
                            "apiModelId",
                        ],
                        64,
                    ),
                );
                put(
                    &mut r,
                    "jobs",
                    rows(
                        &v,
                        "jobs",
                        &[
                            "id", "kind", "state", "model", "progress", "summary", "message",
                            "error",
                        ],
                        12,
                    ),
                );
                Ok(r)
            }
            "load" => {
                let mut args = select(q, &["gpuRoles", "layerSplit", "resourceProfile", "vision"]);
                put(&mut args, "model", s(&id(q, "model")?));
                put(&mut args, "multiple", Bool(yes(q, "multiple")));
                self.post(
                    "/api/native/operations",
                    obj(vec![("kind", s("load")), ("args", args)]),
                )
            }
            "unload" | "default" => {
                self.post(
                    &format!("/api/native/instances/{}/{op}", id(q, "id")?),
                    obj(vec![]),
                )?;
                Ok(Null)
            }
            "cancelJob" => {
                self.post(
                    &format!("/api/native/operations/{}/cancel", id(q, "id")?),
                    obj(vec![]),
                )?;
                Ok(Null)
            }
            "monitor" => {
                let v = self.get("/api/monitor")?;
                let mut r = select(
                    &v,
                    &[
                        "phase",
                        "phaseLabel",
                        "outputTps",
                        "promptTps",
                        "telemetry",
                        "totals",
                        "queue",
                        "context",
                        "variantId",
                    ],
                );
                put(
                    &mut r,
                    "hardware",
                    select(
                        g(&v, "hardware"),
                        &[
                            "gpuLoad",
                            "vramUsedGb",
                            "vramTotalGb",
                            "ramUsedGb",
                            "ramTotalGb",
                            "gpuTempC",
                        ],
                    ),
                );
                put(
                    &mut r,
                    "samples",
                    Arr(list(&v, "history")
                        .iter()
                        .rev()
                        .take(90)
                        .rev()
                        .map(|x| {
                            select(
                                x,
                                &[
                                    "outputTps",
                                    "promptTps",
                                    "gpuLoad",
                                    "gpuTempC",
                                    "vramUsedGb",
                                    "ramUsedGb",
                                    "t",
                                ],
                            )
                        })
                        .collect()),
                );
                put(
                    &mut r,
                    "requests",
                    rows(
                        &v,
                        "requests",
                        &[
                            "id",
                            "state",
                            "model",
                            "durationMs",
                            "tokensOut",
                            "tokensIn",
                            "client",
                            "tps",
                            "usageSource",
                            "at",
                        ],
                        32,
                    ),
                );
                Ok(r)
            }
            "chats" => {
                let saved = self.get("/api/chats")?;
                let active = self.get("/api/chat/active")?;
                let mut chats = list(&saved, "chats")
                    .iter()
                    .map(|v| select(v, &["id", "title", "updatedAt"]))
                    .collect::<Vec<_>>();
                if let Some(store) = &self.history {
                    for key in store.recent()? {
                        if !chats.iter().any(|v| t(v, "id") == key) {
                            if let Ok(Some(turn)) = store.read(&key) {
                                chats.push(obj(vec![("id", s(&key)), ("title", s(&turn.title))]))
                            }
                        }
                    }
                }
                let sessions = self
                    .sessions
                    .lock()
                    .map_err(|_| "Session store unavailable")?;
                for (key, turn) in sessions.iter() {
                    if !chats.iter().any(|v| t(v, "id") == key) {
                        chats.insert(0, obj(vec![("id", s(key)), ("title", s(&turn.title))]));
                    }
                }
                Ok(obj(vec![
                    ("chats", Arr(chats)),
                    (
                        "turns",
                        rows(&active, "turns", &["chatId", "requestId", "mode"], 64),
                    ),
                ]))
            }
            "history" => {
                let key = id(q, "sessionId")?;
                if !yes(q, "sync") {
                    self.recover(&key)?;
                    if let Ok(v) = self.access(&key, |turn| turn.page(q)) {
                        return Ok(v);
                    }
                }
                self.synced(&key, q)
            }
            "turn" => {
                let key = id(q, "sessionId")?;
                self.recover(&key)?;
                let mut v = if yes(q, "sync") {
                    self.synced(&key, q)?
                } else {
                    match self.access(&key, |turn| turn.page(q)) {
                        Ok(v) => v,
                        Err(_) => {
                            self.handle(&obj(vec![("op", s("history")), ("sessionId", s(&key))]))?
                        }
                    }
                };
                let pending = match self.get(&format!("/api/agent/pending?chatId={key}")) {
                    Ok(pending) => pending,
                    Err(error) => {
                        put(&mut v, "pendingError", s(&error));
                        return Ok(v);
                    }
                };
                put(
                    &mut v,
                    "pending",
                    rows(&pending, "pending", &["callId", "reason", "tool"], 32),
                );
                Ok(v)
            }
            "send" | "attach" => self.begin(q, op == "attach"),
            "steer" | "queue" | "answer" | "stop" | "approval" | "mode" => {
                let key = id(q, "sessionId")?;
                let payload = select(
                    q,
                    &[
                        "sessionId",
                        "message",
                        "callId",
                        "toolId",
                        "decision",
                        "answers",
                        "skip",
                        "mode",
                    ],
                );
                let r = self.post(&format!("/api/chat/{op}"), payload)?;
                if op == "steer" {
                    let _ = self.access(&key, |turn| turn.line("user", t(q, "message")));
                    self.checkpoint(&key);
                }
                Ok(r)
            }
            "tools" => {
                let v = self.get("/api/agent/tools")?;
                Ok(obj(vec![
                    (
                        "custom",
                        rows(
                            &v,
                            "custom",
                            &["name", "id", "kind", "enabled", "about"],
                            256,
                        ),
                    ),
                    (
                        "groups",
                        rows(&v, "groups", &["id", "name", "enabled"], 256),
                    ),
                ]))
            }
            "toggle" | "toggleGroup" => {
                let key = id(q, "id")?;
                let map = obj(vec![(&key, Bool(yes(q, "enabled")))]);
                http::call(
                    self.port,
                    "PUT",
                    "/api/agent/tools",
                    &obj(vec![(
                        if op == "toggle" { "custom" } else { "groups" },
                        map,
                    )]),
                )?;
                Ok(Null)
            }
            "addMcp" => {
                let address = field(q, "address")?.trim();
                if !address.starts_with("http://") && !address.starts_with("https://") {
                    return Err("Enter the HTTP or HTTPS URL of the MCP server.".into());
                }
                self.post(
                    "/api/agent/tools/custom",
                    obj(vec![
                        ("kind", s("server")),
                        ("name", s(field(q, "name")?)),
                        ("address", s(address)),
                        ("about", s("Network MCP server")),
                    ]),
                )?;
                Ok(Null)
            }
            "providers" => {
                let v = self.get("/api/model-providers")?;
                let mut out = Vec::new();
                for provider in list(&v, "connections") {
                    let mut p = select(provider, &["id", "name", "label"]);
                    put(
                        &mut p,
                        "models",
                        rows(provider, "models", &["id", "name", "label", "efforts"], 128),
                    );
                    out.push(p)
                }
                Ok(Arr(out))
            }
            "autoTune" | "startTune" | "presetAction" => self.tune(q),
            "pickFolder" => {
                let endpoint = if t(q, "purpose") == "models" {
                    "/api/native/models-folder/plan"
                } else {
                    "/api/workspaces/pick"
                };
                let result = self.post(endpoint, select(q, &["path"]))?;
                if yes(&result, "cancelled") {
                    return Ok(result);
                }
                if let Ok(plan) = result.get("plan") {
                    return Ok(select(
                        plan,
                        &["folder", "current", "running", "busy", "choices", "issue"],
                    ));
                }
                let path = field(&result, "path")?;
                let spaces = self.get("/api/workspaces")?;
                if let Some(ws) = list(&spaces, "workspaces")
                    .iter()
                    .find(|w| t(w, "path") == path)
                {
                    return Ok(select(ws, &["id", "name", "path"]));
                }
                self.post("/api/workspaces", obj(vec![("path", s(path))]))
            }
            "useModelsFolder" => {
                if !matches!(t(q, "choice"), "move" | "keep" | "empty") {
                    return Err("Choose how to use the model folder".into());
                }
                self.post(
                    "/api/native/models-folder/start",
                    select(q, &["choice", "path", "stopRunning"]),
                )?;
                Ok(Null)
            }
            "workspaces" => {
                let v = self.get("/api/workspaces")?;
                Ok(rows(&v, "workspaces", &["name", "id", "path"], 256))
            }
            "runTask" | "stopTask" => {
                let action = if op == "runTask" { "run" } else { "stop" };
                self.post(
                    &format!("/api/tasks/{}/{action}", id(q, "id")?),
                    obj(vec![]),
                )
            }
            "expert" => {
                let key = id(q, "model")?;
                let info = self.get("/api/native")?;
                let settings = self.get(&format!("/api/native/models/{key}/settings"))?;
                let mut fields = vec![];
                for field in list(&info, "fields") {
                    if g(field, "supported") == &Bool(false)
                        || !matches!(
                            t(field, "type"),
                            "number" | "enum" | "string" | "boolean" | "array"
                        )
                    {
                        continue;
                    }
                    let mut row = select(
                        field,
                        &[
                            "id", "label", "type", "choices", "min", "max", "hint", "group",
                        ],
                    );
                    put(
                        &mut row,
                        "current",
                        g(g(&settings, "values"), t(field, "id")).clone(),
                    );
                    fields.push(row)
                }
                for name in SAMPLING {
                    let kind = if *name == "experimental_speed_projection" {
                        "boolean"
                    } else {
                        "decimal"
                    };
                    fields.push(obj(vec![
                        ("id", s(name)),
                        ("label", s(&name.replace('_', " "))),
                        ("group", s("Sampling")),
                        ("type", s(kind)),
                        (
                            "current",
                            g(g(g(&settings, "values"), "sampling"), name).clone(),
                        ),
                    ]));
                }
                Ok(Arr(fields))
            }
            "applyField" => {
                let model = id(q, "model")?;
                let key = id(q, "field")?;
                let val = q.get("value")?.clone();
                let patch = if SAMPLING.contains(&key.as_str()) {
                    let path = format!("/api/native/models/{model}/settings");
                    let current = self.get(&path)?;
                    let mut sampling = g(g(&current, "values"), "sampling").clone();
                    if !matches!(sampling, Obj(_)) {
                        sampling = obj(vec![])
                    }
                    if val == Null {
                        if let Obj(o) = &sampling {
                            sampling = obj(o
                                .iter()
                                .filter(|(k, _)| *k != &key)
                                .map(|(k, v)| (k.as_str(), v.clone()))
                                .collect());
                        }
                    } else {
                        put(&mut sampling, &key, val)
                    }
                    obj(vec![("values", obj(vec![("sampling", sampling)]))])
                } else {
                    if matches!(val, Obj(_)) || (matches!(val, Arr(_)) && key != "aliases") {
                        return Err("Expected one setting.".into());
                    }
                    obj(vec![("values", obj(vec![(&key, val)]))])
                };
                http::call(
                    self.port,
                    "PATCH",
                    &format!("/api/native/models/{model}/settings"),
                    &patch,
                )?;
                Ok(Null)
            }
            "tasks" => {
                let v = self.get("/api/tasks")?;
                Ok(rows(
                    &v,
                    "tasks",
                    &[
                        "name",
                        "id",
                        "title",
                        "enabled",
                        "archived",
                        "running",
                        "state",
                        "nextRunAt",
                    ],
                    128,
                ))
            }
            _ => Err("This companion does not recognize that action.".into()),
        }
    }
}

const SAMPLING: &[&str] = &[
    "temperature",
    "top_p",
    "top_k",
    "min_p",
    "repetition_penalty",
    "presence_penalty",
    "frequency_penalty",
    "penalty_last_n",
    "seed",
    "experimental_speed_projection",
];
fn hardware(v: &Json) -> Json {
    let hw = g(v, "hardware");
    let mut r = select(hw, &["ram_gb", "engine_vendor", "disk_free_gb", "os"]);
    put(
        &mut r,
        "cpu",
        select(g(hw, "cpu"), &["name", "cores", "threads"]),
    );
    put(
        &mut r,
        "gpus",
        rows(
            hw,
            "gpus",
            &[
                "index",
                "name",
                "vendor",
                "vram_gb",
                "free_gb",
                "usable",
                "problem",
                "drives_display",
            ],
            128,
        ),
    );
    put(
        &mut r,
        "fields",
        rows(
            v,
            "fields",
            &[
                "id",
                "type",
                "label",
                "choices",
                "min",
                "max",
                "group",
                "hint",
                "supported",
            ],
            512,
        ),
    );
    r
}
fn model_rows(v: &Json) -> Json {
    rows(
        g(v, "installed"),
        "models",
        &[
            "model",
            "name",
            "label",
            "family",
            "quant",
            "ready",
            "disk_gb",
            "context",
            "kv",
            "gpuRoles",
            "visionDevice",
            "visionPrepared",
            "visionEnabled",
            "resourceProfile",
            "lowRamMode",
            "draftLayer",
        ],
        512,
    )
}
