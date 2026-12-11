use super::*;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::thread;
type Sessions = Arc<Mutex<VecDeque<(String, Turn)>>>;
#[derive(Clone)]
pub struct Host {
    pub port: u16,
    sessions: Sessions,
}
#[derive(Default)]
struct Turn {
    live: bool,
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
        if self.lines.len() >= 48 {
            self.lines.pop_front();
        }
        self.lines.push_back(obj(vec![
            ("role", s(role)),
            ("text", s(&short(text, 8000))),
        ]));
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
                        if body.len() > 48000 {
                            let n = body.ceil_char_boundary(body.len() - 40000);
                            body.replace_range(..n, "…");
                        }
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
            ("requestId", s(&self.request)),
            (
                "lines",
                Arr(self.lines.iter().rev().take(24).rev().cloned().collect()),
            ),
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
                    .position(|(_, x)| !x.live)
                    .ok_or("All live session slots in use")?;
                sessions.remove(i);
            }
            if !attach {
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
            } else if turn
                .lines
                .back()
                .is_some_and(|m| t(m, "role") == "assistant")
            {
                turn.lines.pop_back();
            }
            turn.questions.clear();
            turn.tools.clear();
            turn.request.clear();
            turn.live = true;
            turn.status = "Connecting".into();
            sessions.push_back((key.clone(), turn));
        }
        let host = self.clone();
        let chat = key.clone();
        let worker = thread::Builder::new().spawn(move || {
            let result = host.consume(&chat, attach, body);
            let _ = host.access(&chat, |turn| {
                turn.live = false;
                if let Err(e) = result {
                    turn.status = e
                }
            });
        });
        if let Err(e) = worker {
            self.access(&key, |v| v.live = false)?;
            return Err(io(e));
        }
        Ok(obj(vec![("sessionId", s(&key))]))
    }
    pub fn handle(&self, q: &Json) -> Result<Json> {
        let op = field(q, "op")?;
        match op {
            "ping" => Ok(obj(vec![
                ("protocol", s("sphere1")),
                ("version", s("0.1.0")),
            ])),
            "models" => {
                let v = self.get("/api/native")?;
                let mut r = select(
                    &v,
                    &["available", "defaultId", "error", "checking", "summary"],
                );
                put(
                    &mut r,
                    "models",
                    rows(
                        g(&v, "installed"),
                        "models",
                        &[
                            "model", "name", "label", "family", "quant", "ready", "disk_gb",
                            "context",
                        ],
                        512,
                    ),
                );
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
            "load" => self.post(
                "/api/native/operations",
                obj(vec![
                    ("kind", s("load")),
                    (
                        "args",
                        obj(vec![
                            ("model", s(&id(q, "model")?)),
                            ("multiple", Bool(yes(q, "multiple"))),
                        ]),
                    ),
                ]),
            ),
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
                        .map(|x| g(x, "outputTps").clone())
                        .collect()),
                );
                put(
                    &mut r,
                    "requests",
                    rows(
                        &v,
                        "requests",
                        &["id", "state", "model", "durationMs", "tokensOut", "client"],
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
                    .take(300)
                    .map(|v| select(v, &["id", "title", "updatedAt"]))
                    .collect::<Vec<_>>();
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
                if let Ok(v) = self.access(&key, |turn| turn.view()) {
                    return Ok(v);
                }
                let data = self.get(&format!("/api/chats/{key}"))?;
                let session = g(&data, "session");
                let mut lines: Vec<_> = list(session, "messages")
                    .iter()
                    .rev()
                    .take(48)
                    .map(|m| {
                        let text = if t(m, "text").is_empty() {
                            t(m, "content")
                        } else {
                            t(m, "text")
                        };
                        obj(vec![
                            ("role", s(t(m, "role"))),
                            ("text", s(&short(text, 2800))),
                        ])
                    })
                    .collect();
                lines.reverse();
                let mut sessions = self
                    .sessions
                    .lock()
                    .map_err(|_| "Session store unavailable")?;
                if !sessions.iter().any(|(k, _)| k == &key) {
                    if sessions.len() >= 32 {
                        if let Some(i) = sessions.iter().position(|(_, x)| !x.live) {
                            sessions.remove(i);
                        }
                    }
                    if sessions.len() < 32 {
                        sessions.push_back((
                            key,
                            Turn {
                                title: t(session, "title").into(),
                                lines: lines.clone().into(),
                                status: "Saved conversation".into(),
                                ..Default::default()
                            },
                        ));
                    }
                }
                Ok(obj(vec![("lines", Arr(lines))]))
            }
            "turn" => {
                let key = id(q, "sessionId")?;
                let mut v = match self.access(&key, |turn| turn.view()) {
                    Ok(v) => v,
                    Err(_) => {
                        self.handle(&obj(vec![("op", s("history")), ("sessionId", s(&key))]))?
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
            "workspaces" => {
                let v = self.get("/api/workspaces")?;
                Ok(rows(&v, "workspaces", &["name", "id"], 256))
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
                        || !matches!(t(field, "type"), "number" | "enum" | "string" | "boolean")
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
                Ok(Arr(fields))
            }
            "applyField" => {
                let model = id(q, "model")?;
                let key = id(q, "field")?;
                let val = q.get("value")?.clone();
                if matches!(val, Obj(_) | Arr(_)) {
                    return Err("Expected one setting.".into());
                }
                let patch = obj(vec![("values", obj(vec![(&key, val)]))]);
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
