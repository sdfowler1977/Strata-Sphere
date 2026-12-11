use super::*;
use std::time::Instant;
fn op(name: &str) -> Json {
    obj(vec![("op", s(name))])
}
fn arg(name: &str, k: &str, v: &str) -> Json {
    obj(vec![("op", s(name)), (k, s(v))])
}
fn nav(name: &str) -> Json {
    arg("nav", "page", name)
}
fn show(x: &Json) -> String {
    match x {
        Num(v) | Str(v) if !v.is_empty() => v.clone(),
        Bool(v) => v.to_string(),
        _ => "—".into(),
    }
}
fn first<'a>(v: &'a Json, keys: &[&str]) -> &'a str {
    keys.iter()
        .map(|k| t(v, k))
        .find(|x| !x.is_empty())
        .unwrap_or("")
}
fn card(title: &str, body: &str, buttons: Vec<(&str, Json)>) -> Json {
    obj(vec![
        ("title", s(title)),
        ("body", s(body)),
        (
            "actions",
            Arr(buttons
                .into_iter()
                .map(|(label, action)| obj(vec![("label", s(label)), ("action", action)]))
                .collect()),
        ),
    ])
}
fn input(label: &str, key: &str) -> Json {
    obj(vec![("input", s(key)), ("label", s(label))])
}
fn heading(title: &str) -> Json {
    obj(vec![("heading", s(title))])
}
fn metric(label: &str, value: &Json) -> Json {
    obj(vec![("metric", s(label)), ("value", s(&show(value)))])
}
fn selected(state: &Json) -> Json {
    list(state, "peers")
        .iter()
        .find(|v| t(v, "uid") == t(state, "selected"))
        .cloned()
        .unwrap_or(Null)
}
const CHAT_CHOICES: &[&str] = &[
    "mode",
    "modelName",
    "nativeModelId",
    "remoteModel",
    "thinking",
    "workspaceId",
    "workspaceName",
    "thinkingBudget",
];
fn restore_chat(peer: &mut Json, id: &str) {
    let stored = list(peer, "chatChoices")
        .iter()
        .find(|v| t(v, "sessionId") == id)
        .cloned();
    if let Some(v) = stored {
        for k in CHAT_CHOICES {
            put(peer, k, g(&v, k).clone())
        }
    } else if t(peer, "sessionId") != id {
        put(peer, "mode", s("manual"));
        put(peer, "workspaceId", Null);
        put(peer, "workspaceName", Null);
    }
    put(peer, "sessionId", s(id));
}
fn save_peer(state: &mut Json, mut peer: Json) {
    let current = t(&peer, "sessionId");
    if !current.is_empty() {
        let mut saved = select(&peer, CHAT_CHOICES);
        put(&mut saved, "sessionId", s(current));
        let mut history = list(&peer, "chatChoices")
            .iter()
            .filter(|v| t(v, "sessionId") != current)
            .take(127)
            .cloned()
            .collect::<Vec<_>>();
        history.insert(0, saved);
        put(&mut peer, "chatChoices", Arr(history));
    }
    let mut peers = list(state, "peers").to_vec();
    if let Some(saved) = peers.iter_mut().find(|v| t(v, "uid") == t(&peer, "uid")) {
        *saved = peer
    } else {
        peers.push(peer)
    }
    put(state, "peers", Arr(peers));
}
fn render(state: &Json, data: &Json, error: &str, notice: &str, elapsed: u128) -> Json {
    let peer = selected(state);
    let page = t(state, "page");
    let mut cards = vec![];
    let mut seconds = 0;
    let mut a = |v| cards.push(v);
    if !error.is_empty() {
        a(card(
            "Connection or request issue",
            error,
            vec![("Refresh", op("refresh")), ("Computers", nav("hosts"))],
        ))
    }
    if !notice.is_empty() {
        a(card("Update", notice, vec![]))
    }
    let title = match page {
        "hosts" => {
            for v in list(state, "peers") {
                let id = t(v, "uid");
                a(card(
                    t(v, "name"),
                    if id == t(state, "selected") {
                        "Selected computer"
                    } else {
                        "Saved connection"
                    },
                    vec![
                        ("Open", arg("choose", "uid", id)),
                        ("Remove", arg("forget", "uid", id)),
                    ],
                ))
            }
            if !t(state, "forget").is_empty() {
                a(card(
                    "Remove saved link?",
                    "This only removes the link on this phone.",
                    vec![
                        ("Remove link", arg("remove", "uid", t(state, "forget"))),
                        ("Keep", nav("hosts")),
                    ],
                ))
            }
            a(heading("Pair a computer"));
            a(card("Connect over Tailscale or LAN","Start the companion on your computer. Copy the private code from its pair command.",vec![]));
            a(input("Computer name", "name"));
            a(input("Private connection code", "code"));
            a(card("", "", vec![("Verify & save", op("pair"))]));
            "Computers"
        }
        "models" => {
            a(card(
                "Model source",
                first(&peer, &["modelName", "name"]),
                vec![
                    ("Host default", op("resetModel")),
                    ("API models", nav("providers")),
                ],
            ));
            if !t(data, "error").is_empty() {
                a(card("Strata", t(data, "error"), vec![]))
            }
            for job in list(data, "jobs").iter().rev().take(3) {
                let running = t(job, "state") == "running";
                if running {
                    seconds = 2
                }
                if running || !t(job, "error").is_empty() {
                    a(card(
                        t(job, "kind"),
                        first(job, &["error", "summary", "message", "state"]),
                        if running {
                            vec![("Cancel job", arg("cancelJob", "id", t(job, "id")))]
                        } else {
                            vec![]
                        },
                    ))
                }
            }
            if !t(&peer, "loading").is_empty() {
                let model = t(&peer, "loading");
                if let Some(v) = list(data, "instances")
                    .iter()
                    .find(|v| t(v, "model") == model)
                {
                    let label = first(v, &["label", "model"]);
                    let mut use_it = arg("pick", "nativeModelId", t(v, "id"));
                    put(&mut use_it, "modelName", s(label));
                    a(card(
                        "Instance found",
                        label,
                        vec![("Use in chat", use_it), ("Dismiss", op("dismiss"))],
                    ))
                } else if !list(data, "jobs")
                    .iter()
                    .any(|j| t(j, "state") == "running")
                    && error.is_empty()
                {
                    a(card(
                        "No matching instance yet",
                        model,
                        vec![("Check again", op("refresh")), ("Dismiss", op("dismiss"))],
                    ))
                }
            }
            a(heading("Running instances"));
            if list(data, "instances").is_empty() {
                a(card(
                    "No active model",
                    "Load an installed quant below or choose a saved API model.",
                    vec![],
                ))
            }
            for v in list(data, "instances") {
                let id = t(v, "id");
                let label = first(v, &["label", "model", "apiModelId", "id"]);
                let mut pick = arg("pick", "nativeModelId", id);
                put(&mut pick, "modelName", s(label));
                let state = format!(
                    "{}{}",
                    first(v, &["status", "state", "family"]),
                    if t(data, "defaultId") == id {
                        "  •  Default"
                    } else {
                        ""
                    }
                );
                a(card(
                    label,
                    &state,
                    vec![
                        ("Use in chat", pick),
                        ("Set default", arg("default", "id", id)),
                        ("Unload", arg("unload", "id", id)),
                    ],
                ))
            }
            a(heading("Installed quants"));
            for v in list(data, "models") {
                let model = t(v, "model");
                let load = arg("load", "model", model);
                let mut add = load.clone();
                put(&mut add, "multiple", Bool(true));
                let info = format!(
                    "{}  {}  {}",
                    model,
                    t(v, "quant"),
                    if yes(v, "ready") {
                        "Ready"
                    } else {
                        "Check files in Strata"
                    }
                );
                a(card(
                    first(v, &["label", "name", "family", "model"]),
                    &info,
                    if yes(v, "ready") {
                        vec![
                            ("Load / switch", load),
                            ("Load alongside", add),
                            ("Settings", arg("expert", "model", model)),
                        ]
                    } else {
                        vec![]
                    },
                ))
            }
            if list(data, "models").is_empty() {
                a(card(
                    "No installed quants reported",
                    "Open Models in Strata to prepare a model.",
                    vec![],
                ))
            }
            "Models"
        }
        "expert" => {
            let model = t(&peer, "editing");
            a(card(
                model,
                "Changes apply the next time this model loads.",
                vec![("Back to models", nav("models"))],
            ));
            let mut section = "";
            for v in data.array().map(Vec::as_slice).unwrap_or(&[]) {
                if t(v, "group") != section {
                    section = t(v, "group");
                    a(heading(section))
                }
                let id = t(v, "id");
                let kind = t(v, "type");
                let mut base = arg("applyField", "field", id);
                put(&mut base, "model", s(model));
                let choose = |value: Json| {
                    let mut cmd = base.clone();
                    put(&mut cmd, "value", value);
                    cmd
                };
                let mut actions = vec![];
                let mut detail = format!(
                    "{}   •   {}",
                    first(v, &["label", "id"]),
                    show(g(v, "current"))
                );
                if kind == "number" {
                    detail.push_str(&format!("  ({}–{})", show(g(v, "min")), show(g(v, "max"))))
                }
                a(card(&detail, t(v, "hint"), vec![]));
                match kind {
                    "boolean" => {
                        actions.push(("On", choose(Bool(true))));
                        actions.push(("Off", choose(Bool(false))))
                    }
                    "enum" => {
                        for c in list(v, "choices") {
                            if let Ok(label) = c.text() {
                                actions.push((label, choose(c.clone())))
                            }
                        }
                    }
                    _ => {
                        a(input("New value", id));
                        let mut set = base.clone();
                        put(&mut set, "type", s(kind));
                        actions.push(("Apply", set))
                    }
                }
                actions.push(("Default", choose(Null)));
                a(card("", "", actions))
            }
            "Model settings"
        }
        "workspaces" => {
            a(card(
                "Project folder",
                "New turns use this workspace unless Strata already assigned the chat a folder.",
                vec![("Host default", op("workspace"))],
            ));
            for w in data.array().map(Vec::as_slice).unwrap_or(&[]) {
                let mut action = arg("workspace", "workspaceId", t(w, "id"));
                put(&mut action, "workspaceName", g(w, "name").clone());
                a(card(t(w, "name"), "", vec![("Select", action)]))
            }
            "Workspaces"
        }
        "providers" => {
            for p in data.array().map(Vec::as_slice).unwrap_or(&[]) {
                a(heading(first(p, &["label", "name", "id"])));
                for v in list(p, "models") {
                    let label = first(v, &["name", "label", "id"]);
                    let remote = obj(vec![
                        ("connectionId", g(p, "id").clone()),
                        ("modelId", g(v, "id").clone()),
                    ]);
                    let mut pick = arg("pick", "modelName", label);
                    put(&mut pick, "remoteModel", remote);
                    a(card(label, t(v, "id"), vec![("Use in chat", pick)]))
                }
            }
            a(card(
                "Saved providers",
                "Manage API credentials in Strata on this computer.",
                vec![("Models", nav("models"))],
            ));
            "API models"
        }
        "chats" => {
            a(card(
                "Start a session",
                t(&peer, "modelName"),
                vec![("New chat", op("new")), ("Tasks", nav("tasks"))],
            ));
            for turn in list(data, "turns") {
                let key = t(turn, "chatId");
                let mut attach = arg("attach", "sessionId", key);
                put(&mut attach, "activeMode", g(turn, "mode").clone());
                put(&mut attach, "requestId", g(turn, "requestId").clone());
                a(card("Live task", key, vec![("Follow", attach)]))
            }
            a(heading("Conversations"));
            for v in list(data, "chats") {
                let key = t(v, "id");
                a(card(
                    first(v, &["title", "id"]),
                    t(v, "updatedAt"),
                    vec![
                        ("Open", arg("open", "sessionId", key)),
                        ("History", arg("history", "sessionId", key)),
                    ],
                ))
            }
            "Chats"
        }
        "tasks" => {
            for v in data.array().map(Vec::as_slice).unwrap_or(&[]) {
                let id = t(v, "id");
                a(card(
                    first(v, &["title", "name", "id"]),
                    first(v, &["state", "nextRunAt"]),
                    if yes(v, "archived") {
                        vec![]
                    } else {
                        vec![
                            ("Run now", arg("runTask", "id", id)),
                            ("Stop", arg("stopTask", "id", id)),
                        ]
                    },
                ))
            }
            a(card(
                "Scheduled tasks",
                "Schedules run on the selected computer.",
                vec![("Chats", nav("chats"))],
            ));
            "Tasks"
        }
        "settings" => {
            a(heading("Reasoning effort"));
            a(card(
                "Thinking",
                t(&peer, "thinking"),
                vec![
                    ("Default", arg("think", "value", "")),
                    ("Off", arg("think", "value", "off")),
                    ("Minimal", arg("think", "value", "minimal")),
                    ("Low", arg("think", "value", "low")),
                    ("Medium", arg("think", "value", "medium")),
                    ("High", arg("think", "value", "high")),
                    ("Max", arg("think", "value", "max")),
                ],
            ));
            a(card(
                "Reasoning token budget",
                &show(g(&peer, "thinkingBudget")),
                vec![("Automatic", op("budget"))],
            ));
            a(input("Token limit", "budget"));
            a(card("", "", vec![("Set budget", op("setBudget"))]));
            a(card(
                "Workspace",
                if t(&peer, "workspaceName").is_empty() {
                    "Host default"
                } else {
                    t(&peer, "workspaceName")
                },
                vec![("Choose workspace", nav("workspaces"))],
            ));
            a(card(
                "Next turn mode",
                t(&peer, "mode"),
                vec![
                    ("Manual", arg("preset", "value", "manual")),
                    ("Plan", arg("preset", "value", "plan")),
                    ("Bypass", arg("preset", "value", "bypass")),
                    ("Chat", arg("preset", "value", "chat")),
                ],
            ));
            a(card(
                "Model",
                t(&peer, "modelName"),
                vec![
                    ("Choose model", nav("models")),
                    ("Back to chat", nav("turn")),
                ],
            ));
            "Chat settings"
        }
        "turn" | "history" => {
            let history = page == "history";
            if !history {
                let display = format!(
                    "{}  •  {}  •  {}",
                    t(&peer, "modelName"),
                    if t(&peer, "thinking").is_empty() {
                        "Auto"
                    } else {
                        t(&peer, "thinking")
                    },
                    t(&peer, "mode")
                );
                a(card(
                    &display,
                    t(data, "status"),
                    vec![("Settings", nav("settings")), ("All chats", nav("chats"))],
                ));
            }
            for entry in list(data, "lines") {
                a(card(
                    match t(entry, "role") {
                        "user" => "You",
                        "assistant" => "Strata",
                        k => k,
                    },
                    t(entry, "text"),
                    vec![],
                ))
            }
            if history {
                a(card(
                    "Saved history",
                    "",
                    vec![("Return to chats", nav("chats"))],
                ));
                "History"
            } else {
                if !t(data, "pendingError").is_empty() {
                    a(card(
                        "Could not check pending decisions",
                        t(data, "pendingError"),
                        vec![("Retry", op("refresh"))],
                    ));
                }
                let running = yes(data, "live");
                if running {
                    seconds = 1;
                    a(card(
                        "Live agent mode",
                        "Change this running task in Strata.",
                        vec![
                            ("Manual", arg("mode", "mode", "manual")),
                            ("Plan", arg("mode", "mode", "plan")),
                            ("Bypass", arg("mode", "mode", "bypass")),
                        ],
                    ))
                }
                if !list(data, "tools").is_empty() {
                    let labels = list(data, "tools")
                        .iter()
                        .rev()
                        .take(4)
                        .map(show)
                        .collect::<Vec<_>>()
                        .join("\n");
                    a(card("Tool activity", &labels, vec![]))
                }
                for v in list(data, "pending") {
                    let mut allow = arg("approval", "toolId", t(v, "callId"));
                    put(&mut allow, "decision", s("approve"));
                    let mut deny = allow.clone();
                    put(&mut deny, "decision", s("deny"));
                    a(card(
                        t(v, "tool"),
                        t(v, "reason"),
                        vec![("Approve once", allow), ("Deny", deny)],
                    ))
                }
                for v in list(data, "questions") {
                    let mut send = arg("answer", "callId", t(v, "callId"));
                    let mut ids = vec![];
                    for q in list(v, "items") {
                        ids.push(g(q, "id").clone());
                        a(card(
                            t(q, "question"),
                            &list(q, "options")
                                .iter()
                                .map(|x| t(x, "label"))
                                .collect::<Vec<_>>()
                                .join("  •  "),
                            vec![],
                        ));
                        a(input(
                            "Your answer",
                            &format!("q:{}:{}", t(v, "callId"), t(q, "id")),
                        ))
                    }
                    put(&mut send, "ids", Arr(ids));
                    let mut skip = send.clone();
                    put(&mut skip, "skip", Bool(true));
                    a(card("", "", vec![("Answer", send), ("Skip", skip)]))
                }
                if data != &Null || t(&peer, "sessionId").is_empty() {
                    a(input(
                        if running {
                            "Add instructions"
                        } else {
                            "Message Strata"
                        },
                        "message",
                    ));
                    a(card(
                        "",
                        "",
                        if running {
                            vec![
                                ("Steer", op("steer")),
                                ("Queue", op("queue")),
                                ("Stop", op("stop")),
                            ]
                        } else {
                            vec![("Send", op("send"))]
                        },
                    ));
                }
                "Conversation"
            }
        }
        "tools" => {
            a(heading("MCP servers"));
            for v in list(data, "custom")
                .iter()
                .filter(|x| t(x, "kind") == "server")
            {
                let on = yes(v, "enabled");
                let mut toggle = arg("toggle", "id", t(v, "id"));
                put(&mut toggle, "enabled", Bool(!on));
                a(card(
                    t(v, "name"),
                    if on { "Enabled" } else { "Disabled" },
                    vec![(if on { "Disable" } else { "Enable" }, toggle)],
                ))
            }
            a(heading("Connect a server"));
            a(input("Server name", "name"));
            a(input("MCP URL accessible from this computer", "address"));
            a(card("", "", vec![("Add MCP server", op("addMcp"))]));
            a(heading("Strata tools"));
            for v in list(data, "groups") {
                let on = yes(v, "enabled");
                let mut cmd = arg("toggleGroup", "id", t(v, "id"));
                put(&mut cmd, "enabled", Bool(!on));
                a(card(
                    t(v, "name"),
                    if on { "Enabled" } else { "Disabled" },
                    vec![(if on { "Disable" } else { "Enable" }, cmd)],
                ))
            }
            "Tools"
        }
        _ => {
            let tech = g(data, "telemetry");
            let hw = g(data, "hardware");
            if error.is_empty() && !matches!(data, Null) {
                seconds = 2;
                a(card(
                    first(data, &["phaseLabel", "phase"]),
                    t(data, "variantId"),
                    vec![],
                ));
                a(heading("Live performance"));
                a(metric("Output · tok/s", g(data, "outputTps")));
                if list(data, "samples").len() > 1 {
                    a(obj(vec![("samples", g(data, "samples").clone())]))
                }
                a(metric("Prompt · tok/s", g(data, "promptTps")));
                a(metric("First token · ms", g(tech, "ttftMs")));
                a(metric("Round trip · ms", &Num(elapsed.to_string())));
                a(metric("GPU load · %", g(hw, "gpuLoad")));
                a(metric("VRAM used · GB", g(hw, "vramUsedGb")));
                a(metric("GPU temperature · °C", g(hw, "gpuTempC")));
                a(metric("System RAM · GB", g(hw, "ramUsedGb")));
                let pair = |key: &str, left: &str, right: &str| {
                    s(&format!(
                        "{} / {}",
                        show(g(g(data, key), left)),
                        show(g(g(data, key), right))
                    ))
                };
                a(metric(
                    "Context · tokens",
                    &pair("context", "usedTokens", "maxTokens"),
                ));
                a(metric(
                    "Running / waiting",
                    &pair("queue", "running", "waiting"),
                ));
                a(metric(
                    "Tokens in / out",
                    &pair("totals", "tokensIn", "tokensOut"),
                ));
                a(card(
                    "Metric source",
                    &format!(
                        "Throughput {}   •   Memory {}",
                        show(g(tech, "throughput")),
                        show(g(tech, "memory"))
                    ),
                    vec![],
                ));
                for v in list(data, "requests").iter().rev().take(6) {
                    a(card(
                        t(v, "model"),
                        &format!("{}   {}", t(v, "client"), t(v, "state")),
                        vec![],
                    ))
                }
            }
            "Live monitor"
        }
    };
    let section = match page {
        "turn" | "history" | "settings" | "tasks" | "workspaces" => "chats",
        "providers" | "expert" => "models",
        x => x,
    };
    obj(vec![
        ("title", s(title)),
        ("host", s(t(&peer, "name"))),
        ("section", s(section)),
        ("page", s(page)),
        ("cards", Arr(cards)),
        ("seconds", Num(seconds.to_string())),
        (
            "draft",
            s(&format!(
                "{}:{page}:{}:{}",
                t(&peer, "uid"),
                t(&peer, "sessionId"),
                if page == "expert" {
                    t(&peer, "editing")
                } else {
                    ""
                }
            )),
        ),
    ])
}

fn form<'a>(input: &'a Json, k: &str) -> Result<&'a str> {
    let x = t(input, k).trim();
    if x.is_empty() {
        Err("Fill in the required fields.".into())
    } else {
        Ok(x)
    }
}
fn step(
    st: &mut Json,
    event: &Json,
    inputs: &Json,
    call: &mut impl FnMut(&str, &Json) -> Result<Json>,
) -> Result<String> {
    let mut peer = selected(st);
    let mut msg = String::new();
    let kind = t(event, "op");
    put(st, "forget", Null);
    match kind {
        "init" => {
            put(
                st,
                "page",
                s(if peer == Null { "hosts" } else { "monitor" }),
            );
            return Ok(msg);
        }
        "nav" => {
            put(st, "page", s(field(event, "page")?));
            return Ok(msg);
        }
        "refresh" => return Ok(msg),
        "forget" => {
            put(st, "forget", g(event, "uid").clone());
            return Ok(msg);
        }
        "remove" => {
            let uid = field(event, "uid")?;
            put(
                st,
                "peers",
                Arr(list(st, "peers")
                    .iter()
                    .filter(|x| t(x, "uid") != uid)
                    .cloned()
                    .collect()),
            );
            if uid == t(st, "selected") {
                put(st, "selected", Null)
            }
            return Ok(msg);
        }
        "choose" => {
            put(st, "selected", g(event, "uid").clone());
            put(st, "page", s("monitor"));
            return Ok(msg);
        }
        "pair" => {
            let name = form(inputs, "name")?;
            let code = form(inputs, "code")?;
            let (address, key) = link::decode(code)?;
            if t(&call(code, &op("ping"))?, "protocol") != "sphere1" {
                return Err("Unsupported companion".into());
            }
            let known = list(st, "peers")
                .iter()
                .find(|v| link::decode(t(v, "code")).is_ok_and(|(a, k)| a == address && k == key));
            peer = if let Some(old) = known {
                old.clone()
            } else {
                obj(vec![
                    ("uid", s(&nonce()?)),
                    ("mode", s("manual")),
                    ("modelName", s("Host default")),
                ])
            };
            put(&mut peer, "name", s(&short(name, 60)));
            put(&mut peer, "code", s(code));
            put(st, "selected", g(&peer, "uid").clone());
            put(st, "page", s("monitor"));
            msg = "Computer verified and saved.".into()
        }
        _ if peer == Null => return Err("Connect a computer first.".into()),
        "new" => {
            put(&mut peer, "sessionId", Null);
            put(st, "page", s("turn"))
        }
        "open" | "history" => {
            restore_chat(&mut peer, field(event, "sessionId")?);
            put(
                st,
                "page",
                s(if kind == "history" { "history" } else { "turn" }),
            )
        }
        "dismiss" => put(&mut peer, "loading", Null),
        "pick" | "resetModel" => {
            put(&mut peer, "loading", Null);
            for key in ["nativeModelId", "remoteModel", "modelName"] {
                put(&mut peer, key, g(event, key).clone())
            }
            if kind == "resetModel" {
                put(&mut peer, "modelName", s("Host default"))
            }
            put(&mut peer, "thinking", Null);
            put(st, "page", s("turn"));
        }
        "expert" => {
            put(&mut peer, "editing", g(event, "model").clone());
            put(st, "page", s("expert"))
        }
        "workspace" => {
            for k in ["workspaceId", "workspaceName"] {
                put(&mut peer, k, g(event, k).clone())
            }
            put(st, "page", s("settings"))
        }
        "budget" => put(&mut peer, "thinkingBudget", Null),
        "setBudget" => {
            let n = form(inputs, "budget")?
                .parse::<u32>()
                .map_err(|_| "Enter a whole number of tokens.")?;
            put(&mut peer, "thinkingBudget", Num(n.to_string()));
        }
        "think" | "preset" => put(
            &mut peer,
            if kind == "think" { "thinking" } else { "mode" },
            g(event, "value").clone(),
        ),
        _ => {
            let mut q = event.clone();
            if kind == "attach" {
                q = select(event, &["op", "sessionId", "requestId"])
            }
            if kind != "attach" && !t(&peer, "sessionId").is_empty() {
                put(&mut q, "sessionId", g(&peer, "sessionId").clone())
            }
            if matches!(kind, "send" | "steer" | "queue") {
                put(&mut q, "message", s(form(inputs, "message")?))
            }
            if kind == "send" {
                for k in [
                    "mode",
                    "nativeModelId",
                    "thinking",
                    "remoteModel",
                    "workspaceId",
                    "thinkingBudget",
                ] {
                    if g(&peer, k) != &Null && g(&peer, k) != &s("") {
                        put(&mut q, k, g(&peer, k).clone())
                    }
                }
            }
            if kind == "applyField" && event.get("value").is_err() {
                let raw = form(inputs, field(event, "field")?)?;
                let value = if t(event, "type") == "number" {
                    Num(raw
                        .parse::<i64>()
                        .map_err(|_| "Enter a whole number.")?
                        .to_string())
                } else {
                    s(raw)
                };
                put(&mut q, "value", value);
            }
            if kind == "answer" && !yes(event, "skip") {
                let mut answers = vec![];
                for id in list(event, "ids") {
                    let answer = form(inputs, &format!("q:{}:{}", t(event, "callId"), id.text()?))?;
                    answers.push(obj(vec![
                        ("id", id.clone()),
                        ("custom", s(answer)),
                        ("selected", Arr(vec![])),
                    ]))
                }
                put(&mut q, "answers", Arr(answers))
            }
            if kind == "addMcp" {
                for k in ["name", "address"] {
                    put(&mut q, k, s(form(inputs, k)?))
                }
            }
            let reply = call(t(&peer, "code"), &q)?;
            if matches!(kind, "send" | "attach") {
                if kind == "attach" {
                    restore_chat(&mut peer, field(&reply, "sessionId")?);
                    if !t(event, "activeMode").is_empty() {
                        put(&mut peer, "mode", g(event, "activeMode").clone())
                    }
                } else {
                    put(&mut peer, "sessionId", g(&reply, "sessionId").clone())
                }
                put(st, "page", s("turn"));
            } else {
                msg = match kind {
                    "load" => "Load requested. Check the running instance before starting a chat.",
                    "queue" => "Message queued.",
                    "steer" => "Instructions sent.",
                    "stop" => "Stop requested.",
                    _ => "Request accepted by Strata.",
                }
                .into()
            }
            if kind == "mode" {
                put(&mut peer, "mode", g(event, "mode").clone())
            }
            if kind == "load" {
                put(&mut peer, "loading", g(event, "model").clone());
                if !yes(event, "multiple") {
                    put(&mut peer, "modelName", s("Host default"));
                    put(&mut peer, "nativeModelId", Null);
                    put(&mut peer, "remoteModel", Null);
                    put(&mut peer, "thinking", Null);
                }
            }
            if kind == "unload" && t(&peer, "loading") != "" {
                put(&mut peer, "loading", Null)
            }
            if kind == "unload" && t(&peer, "nativeModelId") == t(event, "id") {
                put(&mut peer, "nativeModelId", Null);
                put(&mut peer, "modelName", s("Host default"));
            }
        }
    }
    save_peer(st, peer);
    Ok(msg)
}
pub fn drive(v: &Json, mut call: impl FnMut(&str, &Json) -> Result<Json>) -> Json {
    let mut st = select(g(v, "state"), &["peers", "page", "selected", "forget"]);
    let action = g(v, "action");
    let result = step(&mut st, action, g(v, "inputs"), &mut call);
    let clear = result.is_ok()
        && matches!(
            t(action, "op"),
            "pair" | "send" | "steer" | "queue" | "answer" | "addMcp"
        );
    let (mut error, msg) = match result {
        Ok(x) => (String::new(), x),
        Err(e) => (e, String::new()),
    };
    let peer = selected(&st);
    if peer == Null {
        put(&mut st, "page", s("hosts"))
    }
    let page = t(&st, "page");
    let mut data = Null;
    let start = Instant::now();
    if !matches!(page, "hosts" | "settings")
        && !(page == "turn" && t(&peer, "sessionId").is_empty())
    {
        let mut q = op(page);
        if page == "expert" {
            put(&mut q, "model", g(&peer, "editing").clone())
        }
        if page == "turn" || page == "history" {
            put(&mut q, "sessionId", g(&peer, "sessionId").clone())
        }
        match call(t(&peer, "code"), &q) {
            Ok(value) => data = value,
            Err(e) if error.is_empty() => error = e,
            _ => {}
        }
    }
    let mut screen = render(&st, &data, &error, &msg, start.elapsed().as_millis());
    put(&mut screen, "clear", Bool(clear));
    obj(vec![("state", st), ("view", screen)])
}
