use super::*;
#[path = "tune_screen.rs"]
mod tune_screen;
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
        Arr(items) => items.iter().map(show).collect::<Vec<_>>().join(", "),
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
fn render(state: &Json, data: &Json, error: &str, notice: &str, _elapsed: u128) -> Json {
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
            if t(state, "forget").is_empty() {
                seconds = 4;
            }
            for v in list(state, "peers") {
                let id = t(v, "uid");
                let mut routes = list(data, "nearby")
                    .iter()
                    .filter(|d| discovery::matches(t(v, "code"), d))
                    .map(|d| t(d, "route"))
                    .collect::<Vec<_>>();
                routes.sort();
                routes.dedup();
                let mut info = if id == t(state, "selected") {
                    t(data, "serverStatus")
                } else {
                    "Saved connection"
                }
                .to_owned();
                if !routes.is_empty() {
                    info.push_str(&format!("\nDetected on {}", routes.join(" + ")))
                }
                a(card(
                    t(v, "name"),
                    &info,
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
            for device in &discovery::routes(list(state, "peers"), list(data, "nearby")) {
                a(card(
                    t(device, "name"),
                    &format!("{} · Strata-Sphere detected", t(device, "route")),
                    vec![("Pair", arg("suggest", "name", t(device, "name")))],
                ));
            }
            a(card(
                "Strata model sharing",
                "Use a shared /v1 address for chat without a companion.",
                vec![("Connect directly", op("sharedProfile"))],
            ));
            a(heading("Pair a computer"));
            a(card("Connect over Tailscale or LAN","Start the companion on your computer. Copy the private code from its pair command.",vec![]));
            a(input(
                if t(state, "suggested").is_empty() {
                    "Computer name (optional)"
                } else {
                    t(state, "suggested")
                },
                "name",
            ));
            a(input("Private connection code", "code"));
            a(card("", "", vec![("Verify & save", op("pair"))]));
            "Computers"
        }
        "models" => {
            seconds = 5;
            a(card(
                "Model library",
                "Manage quantizations on this computer.",
                vec![
                    ("Download models", nav("catalog")),
                    ("GPUs & loading", nav("hardware")),
                    ("Configuration", nav("hostSettings")),
                    ("Models folder", nav("modelFolder")),
                ],
            ));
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
            let engine = g(data, "backend");
            if yes(engine, "loaded") {
                let mut pick = arg("pick", "modelName", t(engine, "modelId"));
                put(
                    &mut pick,
                    "remoteModel",
                    select(engine, &["connectionId", "modelId"]),
                );
                a(card(
                    "Running engine",
                    &format!(
                        "{}\n{} tokens · Managed by its own service",
                        t(engine, "modelId"),
                        show(g(engine, "context"))
                    ),
                    if !t(engine, "connectionId").is_empty() {
                        vec![("Use in chat", pick)]
                    } else {
                        vec![("API models", nav("providers"))]
                    },
                ));
            }
            if !list(data, "instances").is_empty() || !yes(engine, "loaded") {
                a(heading("Desktop instances"));
            }
            if list(data, "instances").is_empty() && !yes(engine, "loaded") {
                a(card(
                    "No active model",
                    "Use a saved API model or load a quant on this computer.",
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
                        ("Tune model", arg("autoTune", "model", t(v, "model"))),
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
                            ("Tune model", arg("autoTune", "model", model)),
                            ("GPUs & loading", arg("tuning", "model", model)),
                            ("Load / switch", load),
                            ("Load alongside", add),
                            ("Expert settings", arg("expert", "model", model)),
                        ]
                    } else {
                        vec![]
                    },
                ))
            }
            if list(data, "models").is_empty() {
                a(card(
                    "No installed quants reported",
                    "Choose Download models above to review the available quants.",
                    vec![],
                ))
            }
            "Models"
        }
        "app" => {
            a(card(
                "Strata",
                "Configure the selected computer.",
                vec![
                    ("GPUs & loading", nav("hardware")),
                    ("Server settings", nav("hostSettings")),
                    ("Model sharing", nav("network")),
                    ("API providers", nav("providers")),
                ],
            ));
            a(card(
                "Connections",
                "Use a different computer or review live activity.",
                vec![("Remote", nav("hosts")), ("Analytics", nav("monitor"))],
            ));
            a(card(
                "Phone & API chat",
                "Manage website verification for searches on this phone. Remote tasks use the computer's browser settings.",
                vec![("Web & browser", op("webSettings")),("Updates",op("updates"))],
            ));
            "App settings"
        }
        "agent" => {
            for (label, dest) in [
                ("Chat settings", "settings"),
                ("Mode", "modes"),
                ("Models", "models"),
                ("API providers", "providers"),
                ("Tools & MCP", "tools"),
                ("Scheduled tasks", "tasks"),
            ] {
                a(card("", "", vec![(label, nav(dest))]))
            }
            "Agent settings"
        }
        "modes" => {
            for (label, value, description) in [
                (
                    "Manual",
                    "manual",
                    "Review changes when Strata requests approval.",
                ),
                ("Plan", "plan", "Plan without making changes."),
                (
                    "Bypass",
                    "bypass",
                    "Run tools with the full access Strata grants.",
                ),
                ("Chat", "chat", "Talk directly to the model."),
            ] {
                a(card(
                    label,
                    description,
                    vec![("Select", arg("chooseMode", "value", value))],
                ))
            }
            "Mode"
        }
        "network" => {
            if data != &Null {
                let sharing = g(data, "sharing");
                let active = yes(sharing, "active");
                let paused = yes(data, "pauseServing");
                let locked = yes(data, "keySet");
                let mut share = op("share");
                put(&mut share, "enabled", Bool(!active));
                let mut pause = op("pauseServing");
                put(&mut pause, "enabled", Bool(!paused));
                let access = if locked {
                    "Strata requires an API key."
                } else {
                    "No API key. When sharing is on, any device that can reach this port can use your model."
                };
                a(card(if active{"Network sharing is on"}else{"Network sharing is off"},&format!("{access}\nStrata shares its model API over HTTP. This does not affect paired remote control."),vec![(if active{"Stop sharing"}else{"Start sharing"},share)]));
                if active && !t(sharing, "url").is_empty() {
                    let url = t(sharing, "url");
                    a(card(
                        "Shared API",
                        url,
                        vec![("Add to this phone", arg("sharedProfile", "url", url))],
                    ));
                    if let Some(port) = url
                        .strip_prefix("http://")
                        .and_then(|a| a.strip_suffix("/v1"))
                        .and_then(|a| a.rsplit_once(':'))
                        .and_then(|(_, p)| p.parse::<u16>().ok())
                    {
                        if let Ok((addr, _)) = link::decode(t(&peer, "code")) {
                            let alt = format!("http://{}:{port}/v1", addr.ip());
                            if alt != url {
                                a(card(
                                    "Via paired address",
                                    &alt,
                                    vec![("Add to this phone", arg("sharedProfile", "url", &alt))],
                                ))
                            }
                        }
                    }
                }
                let stats = g(data, "stats");
                a(card(
                    if paused { "API paused" } else { "Model API" },
                    &format!(
                        "{} running · {} waiting · {} completed · {} failed",
                        show(g(stats, "running")),
                        show(g(stats, "waiting")),
                        show(g(stats, "completed")),
                        show(g(stats, "failed"))
                    ),
                    vec![(if paused { "Resume API" } else { "Pause API" }, pause)],
                ));
                a(heading("Strata API key"));
                a(input("New key for API clients", "apiKey"));
                a(card(
                    "",
                    if locked {
                        "Replacing this key disconnects clients using the current key."
                    } else {
                        "Use the same key on connecting devices."
                    },
                    vec![(
                        if locked { "Replace key" } else { "Set key" },
                        op("servingKey"),
                    )],
                ));
            }
            a(card(
                "Use another Strata server",
                "Connect to a shared /v1 address from this computer or directly from the phone.",
                vec![
                    ("On computer", nav("provider")),
                    ("On phone", op("sharedProfile")),
                ],
            ));
            "Model sharing"
        }
        "hardware" | "tuning" => {
            for c in tuning(&peer, data, page == "tuning") {
                a(c);
            }
            "GPUs & loading"
        }
        "hostSettings" => {
            let sources = g(data, "download-source");
            let mut choices = vec![];
            for source in list(sources, "choices") {
                if let Ok(label) = source.text() {
                    let mut cmd = arg("setHost", "name", "download-source");
                    put(&mut cmd, "value", source.clone());
                    choices.push((label, cmd));
                }
            }
            if !choices.is_empty() {
                a(card("Download source", t(sources, "source"), choices));
            }
            a(card(
                "Network",
                "Configure Strata’s model API.",
                vec![("Model sharing", nav("network"))],
            ));
            for (label, k) in [
                ("Reload last model on startup", "auto-load"),
                ("Spread prompt cache", "prompt-cache-spread"),
            ] {
                if !matches!(g(g(data, k), "enabled"), Bool(_)) {
                    continue;
                }
                let enabled = yes(g(data, k), "enabled");
                let mut toggle = arg("setHost", "name", k);
                put(&mut toggle, "value", Bool(!enabled));
                a(card(
                    label,
                    if enabled { "On" } else { "Off" },
                    vec![(if enabled { "Turn off" } else { "Turn on" }, toggle)],
                ));
            }
            for (label, k, field) in [
                ("RAM reserve · GiB", "ram-reserve", "gib"),
                ("Inference port", "model-port", "port"),
            ] {
                if g(data, k) == &Null {
                    continue;
                }
                let mut reset = arg("setHost", "name", k);
                put(&mut reset, "value", Null);
                let stored = g(g(data, k), field);
                let value = if stored == &Null {
                    if g(g(data, k), "defaultPort") != &Null {
                        format!("Automatic · {}", show(g(g(data, k), "defaultPort")))
                    } else {
                        "Automatic".into()
                    }
                } else {
                    show(stored)
                };
                a(card(label, &value, vec![]));
                a(input("New value", k));
                a(card(
                    "",
                    "",
                    vec![("Apply", arg("setHost", "name", k)), ("Automatic", reset)],
                ));
            }
            "Server settings"
        }
        "provider" => {
            let current = t(&peer, "protocol");
            a(card(
                "API protocol",
                if current.is_empty() {
                    "openai-chat"
                } else {
                    current
                },
                vec![
                    ("OpenAI Chat", arg("protocol", "protocol", "openai-chat")),
                    ("Responses", arg("protocol", "protocol", "openai-responses")),
                    ("Anthropic", arg("protocol", "protocol", "anthropic")),
                ],
            ));
            for (label, key) in [
                ("Display name", "name"),
                ("Base URL including version", "baseUrl"),
                ("API key if required", "apiKey"),
                ("Model IDs separated by commas", "modelIds"),
            ] {
                a(input(label, key))
            }
            a(card(
                "",
                "",
                vec![
                    ("Find models", op("discoverProvider")),
                    ("Save API", op("saveProvider")),
                ],
            ));
            for v in list(&peer, "foundModels") {
                a(card(
                    first(v, &["name", "id"]),
                    t(v, "id"),
                    vec![(
                        "Save with this model",
                        arg("saveProvider", "idSelected", t(v, "id")),
                    )],
                ))
            }
            "Add API"
        }
        "catalog" => {
            let free = show(g(data, "downloadFreeBytes"))
                .parse::<f64>()
                .map(|n| format!("{:.1} GB free on host", n / 1e9))
                .unwrap_or_default();
            a(card(
                "Download models",
                &free,
                vec![("Installed", nav("models"))],
            ));
            for family in list(data, "families") {
                a(heading(first(family, &["title", "family"])));
                for size in list(family, "sizes") {
                    let mut plan = arg("planInstall", "model", t(size, "model"));
                    put(&mut plan, "family", g(family, "family").clone());
                    let summary = format!(
                        "{} GB download · {} GB RAM\n{}\n{}",
                        show(g(size, "download_gb")),
                        show(g(size, "ram_needed_gb")),
                        t(size, "about"),
                        t(size, "on_this_pc")
                    );
                    a(card(
                        t(size, "model"),
                        &summary,
                        if yes(size, "installed") {
                            vec![("Installed", nav("models"))]
                        } else {
                            vec![("Review download", plan)]
                        },
                    ));
                }
            }
            "Model catalog"
        }
        "planInstall" => {
            let plan = g(&peer, "plan");
            let mut submit = select(plan, &["model", "family", "context", "vision"]);
            a(card(
                "Install options",
                &format!("Context · {} tokens", show(g(plan, "context"))),
                vec![
                    ("Host default", arg("context", "tokens", "default")),
                    ("Set context", op("context")),
                ],
            ));
            a(input("Context in tokens", "installContext"));
            if yes(data, "images") {
                let mut toggle = plan.clone();
                put(&mut toggle, "vision", Bool(!yes(plan, "vision")));
                a(card(
                    "Vision",
                    if yes(plan, "vision") { "On" } else { "Off" },
                    vec![("Change", toggle)],
                ))
            }
            put(&mut submit, "op", s("install"));
            let mut load = submit.clone();
            put(&mut load, "loadAfter", Bool(true));
            let summary=format!("{} GB download · {} GB RAM\n{}\n{}\nStrata may unload running models when download begins.",show(g(data,"download_gb")),show(g(data,"ram_needed_gb")),t(data,"about"),if yes(g(data,"plan"),"disk_short"){"Insufficient disk space on this host."}else{t(data,"on_this_pc")});
            a(card(
                t(plan, "model"),
                &summary,
                if data == &Null {
                    vec![]
                } else {
                    vec![("Download", submit), ("Download & load", load)]
                },
            ));
            a(card("", "", vec![("Back to catalog", nav("catalog"))]));
            "Download plan"
        }
        "autoTune" => {
            for c in tune_screen::render(&peer, data, &mut seconds) {
                a(c)
            }
            "Tune model"
        }
        "modelFolder" => {
            a(card("Models folder","Open the folder picker on the selected computer or type a path below. You can review the plan before changing storage.",vec![("Choose on computer",arg("pickFolder","purpose","models"))]));
            a(input("Absolute path on computer", "folderPath"));
            a(card(
                "",
                "",
                vec![("Review path", arg("pickFolder", "purpose", "modelsPath"))],
            ));
            let plan = g(&peer, "folderPlan");
            if plan != &Null {
                a(card(
                    t(plan, "folder"),
                    &format!(
                        "Current folder · {}\n{}",
                        t(plan, "current"),
                        t(g(plan, "issue"), "message")
                    ),
                    vec![],
                ));
                for (key, label, detail) in [
                    (
                        "move",
                        "Move models",
                        "Copy models into the selected folder.",
                    ),
                    (
                        "keep",
                        "Use existing",
                        "Keep models in the selected folder.",
                    ),
                    (
                        "empty",
                        "Start empty",
                        "Set aside old configurations. Model files stay in place.",
                    ),
                ] {
                    let opt = g(g(plan, "choices"), key);
                    if yes(opt, "possible") {
                        let stop = show(g(plan, "running")).parse::<u64>().unwrap_or(0) > 0;
                        a(card(
                            label,
                            detail,
                            vec![(
                                if stop {
                                    "Stop models and apply"
                                } else {
                                    "Apply"
                                },
                                obj(vec![
                                    ("op", s("useModelsFolder")),
                                    ("path", g(plan, "folder").clone()),
                                    ("choice", s(key)),
                                    ("stopRunning", Bool(stop)),
                                ]),
                            )],
                        ));
                    } else if opt != &Null {
                        a(card(label, t(opt, "reason"), vec![]))
                    }
                }
            }
            "Models folder"
        }
        "expert" => {
            let model = t(&peer, "editing");
            a(card(
                model,
                "Changes apply the next time this model loads.",
                vec![
                    ("GPUs & loading", arg("tuning", "model", model)),
                    ("Back to models", nav("models")),
                ],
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
                vec![
                    ("Host default", op("workspace")),
                    (
                        "Choose on computer",
                        arg("pickFolder", "purpose", "workspace"),
                    ),
                ],
            ));
            a(input("Absolute folder path on computer", "folderPath"));
            a(card(
                "Add a workspace",
                "Use the desktop dialog above or enter a path on the selected computer.",
                vec![("Use path", arg("pickFolder", "purpose", "workspacePath"))],
            ));
            for w in data.array().map(Vec::as_slice).unwrap_or(&[]) {
                let mut action = arg("workspace", "workspaceId", t(w, "id"));
                put(&mut action, "workspaceName", g(w, "name").clone());
                a(card(t(w, "name"), t(w, "path"), vec![("Select", action)]))
            }
            "Workspaces"
        }
        "providers" => {
            a(card(
                "Connect an API",
                "The provider and key are saved by Strata on the selected computer.",
                vec![("Add API", nav("provider"))],
            ));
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
                "Credentials stay on the selected Strata host.",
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
                if yes(data, "saveError") {
                    a(card(
                        "Recent messages are not saved",
                        "Check available space on the Strata computer.",
                        vec![],
                    ))
                }
            }
            if !t(data, "syncError").is_empty() {
                a(card(
                    "Transcript sync",
                    t(data, "syncError"),
                    vec![("Retry", op("refresh"))],
                ))
            }
            let page = t(data, "pageIndex").parse::<usize>().unwrap_or(0);
            let last = t(data, "lastPage").parse::<usize>().unwrap_or(0);
            if page > 0 {
                a(card(
                    &format!("Page {} of {}", page + 1, last + 1),
                    "",
                    vec![
                        (
                            "Older messages",
                            arg("chatPage", "cursor", &(page - 1).to_string()),
                        ),
                        ("First", arg("chatPage", "cursor", "0")),
                    ],
                ))
            }
            for entry in list(data, "lines") {
                let mut m = card(
                    match t(entry, "role") {
                        "user" => "You",
                        "assistant" => "Strata",
                        k => k,
                    },
                    t(entry, "text"),
                    vec![],
                );
                put(&mut m, "messageRole", s(t(entry, "role")));
                a(m)
            }
            if page < last {
                a(card(
                    "",
                    "",
                    vec![
                        (
                            "Newer messages",
                            arg("chatPage", "cursor", &(page + 1).to_string()),
                        ),
                        ("Latest", op("chatPage")),
                    ],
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
            if error.is_empty() {
                seconds = 2;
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
                if matches!(page, "expert" | "tuning" | "autoTune") {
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
    if kind == "chatPage" {
        put(st, "cursor", g(event, "cursor").clone());
        return Ok(msg);
    }
    if !matches!(kind, "refresh" | "window") {
        put(st, "cursor", Null);
    }
    match kind {
        "init" => {
            put(st, "page", s("turn"));
            return Ok(msg);
        }
        "nav" => {
            put(st, "page", s(field(event, "page")?));
            return Ok(msg);
        }
        "refresh" => return Ok(msg),
        "window" => {
            put(st, "window", g(event, "window").clone());
            return Ok(msg);
        }
        "context" => {
            let mut options = g(&peer, "plan").clone();
            if t(event, "tokens") == "default" {
                put(&mut options, "context", Null)
            } else {
                let value = form(inputs, "installContext")?
                    .parse::<u32>()
                    .map_err(|_| "Enter a context in tokens.")?;
                if value == 0 {
                    return Err("Context must be positive.".into());
                }
                put(&mut options, "context", Num(value.to_string()))
            }
            put(&mut peer, "plan", options)
        }
        "planInstall" => {
            put(&mut peer, "plan", event.clone());
            put(st, "page", s("planInstall"))
        }
        "protocol" => put(&mut peer, "protocol", g(event, "protocol").clone()),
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
            put(st, "page", s("turn"));
            return Ok(msg);
        }
        "suggest" => {
            put(st, "suggested", g(event, "name").clone());
            return Ok("Paste the private code shown by this companion.".into());
        }
        "pair" => {
            let name = if t(inputs, "name").trim().is_empty() {
                if t(st, "suggested").is_empty() {
                    "Strata host".to_owned()
                } else {
                    t(st, "suggested").to_owned()
                }
            } else {
                t(inputs, "name").trim().to_owned()
            };
            let code = form(inputs, "code")?;
            let (_, key) = link::decode(code)?;
            if t(&call(code, &op("ping"))?, "protocol") != "sphere1" {
                return Err("Unsupported companion".into());
            }
            let known = list(st, "peers")
                .iter()
                .find(|v| link::decode(t(v, "code")).is_ok_and(|(_, k)| k == key));
            peer = if let Some(old) = known {
                old.clone()
            } else {
                obj(vec![
                    ("uid", s(&nonce()?)),
                    ("mode", s("manual")),
                    ("modelName", s("Host default")),
                ])
            };
            put(&mut peer, "name", s(&short(&name, 60)));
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
        "autoTune" => {
            let same = t(g(&peer, "tunePlan"), "model") == t(event, "model");
            let mut options =
                if t(&peer, "editing") == t(event, "model") && t(st, "page") == "tuning" {
                    select(g(&peer, "loadPlan"), &["resourceProfile", "vision"])
                } else if same {
                    g(&peer, "tunePlan").clone()
                } else {
                    obj(vec![])
                };
            put(&mut options, "model", g(event, "model").clone());
            put(
                &mut peer,
                "tunePlan",
                if options == Null {
                    obj(vec![])
                } else {
                    options
                },
            );
            put(&mut peer, "editing", s(field(event, "model")?));
            put(st, "page", s("autoTune"))
        }
        "tuneChoice" => {
            let mut plan = tune_screen::choices(&peer);
            for key in [
                "use",
                "mode",
                "resourceProfile",
                "vision",
                "allowSmallDifferences",
            ] {
                if let Ok(v) = event.get(key) {
                    put(&mut plan, key, v.clone())
                }
            }
            put(&mut peer, "tunePlan", plan)
        }
        "tuning" => {
            put(&mut peer, "editing", g(event, "model").clone());
            put(&mut peer, "loadPlan", obj(vec![]));
            put(st, "page", s("tuning"))
        }
        "editLoad" => {
            put(&mut peer, "loadPlan", g(event, "options").clone());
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
        "chooseMode" => {
            put(&mut peer, "mode", g(event, "value").clone());
            put(st, "page", s("turn"))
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
            if matches!(kind, "startTune" | "presetAction") {
                let plan = tune_screen::choices(&peer);
                for key in [
                    "model",
                    "mode",
                    "use",
                    "resourceProfile",
                    "vision",
                    "allowSmallDifferences",
                    "visionUnavailable",
                ] {
                    if let Ok(v) = plan.get(key) {
                        put(&mut q, key, v.clone())
                    }
                }
                if t(event, "action") == "rename" {
                    put(
                        &mut q,
                        "name",
                        s(form(inputs, &format!("preset_{}", t(event, "presetId")))?),
                    )
                }
            }
            if kind == "pickFolder" && t(event, "purpose").ends_with("Path") {
                put(&mut q, "path", s(form(inputs, "folderPath")?));
                put(
                    &mut q,
                    "purpose",
                    s(t(event, "purpose").trim_end_matches("Path")),
                )
            }
            if kind == "send" {
                put(&mut q, "sync", Bool(true))
            }
            if kind == "attach" {
                q = select(event, &["op", "sessionId", "requestId"])
            }
            if kind != "attach" && !t(&peer, "sessionId").is_empty() {
                put(&mut q, "sessionId", g(&peer, "sessionId").clone())
            }
            if matches!(kind, "send" | "steer" | "queue") {
                put(&mut q, "message", s(form(inputs, "message")?))
            }
            if kind == "send"
                && t(&peer, "modelName") == "Host default"
                && t(&peer, "nativeModelId").is_empty()
                && g(&peer, "remoteModel") == &Null
            {
                if let Ok(status) = call(t(&peer, "code"), &op("status")) {
                    let b = g(&status, "backend");
                    if list(&status, "instances").is_empty()
                        && yes(b, "loaded")
                        && !t(b, "connectionId").is_empty()
                    {
                        put(
                            &mut q,
                            "remoteModel",
                            select(b, &["connectionId", "modelId"]),
                        );
                    }
                }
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
            if kind == "load" && t(st, "page") == "tuning" {
                let split = t(inputs, "layerSplit").trim();
                if !split.is_empty() {
                    put(&mut q, "layerSplit", s(split))
                }
            }
            if kind == "applyField" && event.get("value").is_err() {
                let raw = form(inputs, field(event, "field")?)?;
                let value = if t(event, "type") == "array" {
                    Arr(raw
                        .split(',')
                        .map(str::trim)
                        .filter(|v| !v.is_empty())
                        .map(s)
                        .collect())
                } else if t(event, "type") == "decimal" {
                    let n = raw.parse::<f64>().map_err(|_| "Enter a number.")?;
                    if !n.is_finite() {
                        return Err("Enter a finite value.".into());
                    }
                    Num(n.to_string())
                } else if t(event, "type") == "number" {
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
            if matches!(kind, "discoverProvider" | "saveProvider") {
                put(
                    &mut q,
                    "protocol",
                    s(if t(&peer, "protocol").is_empty() {
                        "openai-chat"
                    } else {
                        t(&peer, "protocol")
                    }),
                );
                for k in ["name", "baseUrl"] {
                    put(&mut q, k, s(form(inputs, k)?))
                }
                put(&mut q, "apiKey", s(t(inputs, "apiKey").trim()));
                if kind == "saveProvider" {
                    let ids = if !t(event, "idSelected").is_empty() {
                        t(event, "idSelected")
                    } else {
                        form(inputs, "modelIds")?
                    };
                    let models = ids
                        .split([',', '\n'])
                        .map(str::trim)
                        .filter(|x| !x.is_empty())
                        .map(|id| obj(vec![("id", s(id)), ("name", s(id))]))
                        .collect();
                    put(&mut q, "models", Arr(models))
                }
            }
            if kind == "servingKey" {
                put(&mut q, "apiKey", s(form(inputs, "apiKey")?));
            }
            if kind == "setHost" && event.get("value").is_err() {
                let n = form(inputs, t(event, "name"))?
                    .parse::<u32>()
                    .map_err(|_| "Enter a whole number.")?;
                put(&mut q, "value", Num(n.to_string()));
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
            if kind == "startTune" {
                put(&mut peer, "tuneJob", g(&reply, "id").clone());
                msg = "Tuning requested on the selected computer.".into()
            }
            if kind == "pickFolder" {
                if yes(&reply, "cancelled") {
                    msg = "Folder selection cancelled.".into()
                } else if t(&q, "purpose") == "models" {
                    put(&mut peer, "folderPlan", reply.clone());
                    msg.clear()
                } else {
                    put(&mut peer, "workspaceId", s(field(&reply, "id")?));
                    put(&mut peer, "workspaceName", s(t(&reply, "name")));
                    put(st, "page", s("settings"));
                    msg = "Workspace selected.".into()
                }
            }
            if kind == "useModelsFolder" {
                put(&mut peer, "folderPlan", Null);
                put(st, "page", s("models"))
            }
            if kind == "saveProvider" {
                put(&mut peer, "foundModels", Null);
                put(st, "page", s("providers"));
            }
            if kind == "discoverProvider" {
                put(&mut peer, "foundModels", reply.clone());
            }
            if kind == "install" {
                put(&mut peer, "plan", Null);
                put(st, "page", s("models"));
                msg = "Download requested on the selected Strata host.".into();
            }
            if kind == "mode" {
                put(&mut peer, "mode", g(event, "mode").clone())
            }
            if kind == "load" {
                put(st, "page", s("models"));
                put(&mut peer, "loadPlan", Null);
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
fn server_summary(v: &Json) -> String {
    let instances = list(v, "instances");
    let active = instances
        .iter()
        .map(|m| first(m, &["label", "model", "apiModelId", "id"]))
        .collect::<Vec<_>>()
        .join(", ");
    if active.is_empty() && yes(g(v, "backend"), "loaded") {
        format!("Online · {}", t(g(v, "backend"), "modelId"))
    } else if active.is_empty() {
        "Online · No local model loaded".into()
    } else {
        format!("Online · {active}")
    }
}
pub fn drive(v: &Json, mut call: impl FnMut(&str, &Json) -> Result<Json>) -> Json {
    let mut st = select(
        g(v, "state"),
        &[
            "peers",
            "page",
            "selected",
            "forget",
            "window",
            "suggested",
            "cursor",
        ],
    );
    let action = g(v, "action");
    let result = step(&mut st, action, g(v, "inputs"), &mut call);
    let clear = result.is_ok()
        && matches!(
            t(action, "op"),
            "pair"
                | "send"
                | "steer"
                | "queue"
                | "answer"
                | "addMcp"
                | "saveProvider"
                | "servingKey"
        );
    let (mut error, msg) = match result {
        Ok(x) => (String::new(), x),
        Err(e) => (e, String::new()),
    };
    let peer = selected(&st);
    if peer == Null && !matches!(t(&st, "page"), "turn" | "app") {
        put(&mut st, "page", s("hosts"))
    }
    let page = t(&st, "page");
    let mut data = Null;
    let start = Instant::now();
    if !matches!(
        page,
        "hosts" | "settings" | "agent" | "modes" | "app" | "provider" | "modelFolder"
    ) && !(page == "turn" && t(&peer, "sessionId").is_empty())
    {
        let mut q = op(page);
        if page == "autoTune" {
            q = tune_screen::choices(&peer);
            put(&mut q, "op", s("autoTune"))
        }
        if page == "planInstall" {
            q = g(&peer, "plan").clone();
        }
        if matches!(page, "expert" | "tuning") {
            put(&mut q, "model", g(&peer, "editing").clone())
        }
        if page == "turn" || page == "history" {
            put(&mut q, "sync", Bool(true));
            put(&mut q, "cursor", g(&st, "cursor").clone());
            put(&mut q, "sessionId", g(&peer, "sessionId").clone())
        }
        match call(t(&peer, "code"), &q) {
            Ok(value) => data = value,
            Err(e) if error.is_empty() => error = e,
            _ => {}
        }
    }
    if page == "hosts" {
        data = obj(vec![]);
        #[cfg(target_os = "android")]
        put(&mut data, "nearby", discovery::nearby());
        if peer != Null {
            let status = match call(t(&peer, "code"), &op("status")) {
                Ok(v)
                    if !t(g(&peer, "remoteModel"), "modelId").is_empty()
                        && list(&v, "instances").is_empty()
                        && !yes(g(&v, "backend"), "loaded") =>
                {
                    format!("Online · API · {}", t(&peer, "modelName"))
                }
                Ok(v) => server_summary(&v),
                Err(e) => {
                    if e.contains("recognize") {
                        "Connected · companion update available".into()
                    } else {
                        format!("Offline · {e}")
                    }
                }
            };
            put(&mut data, "serverStatus", s(&status));
        }
    }
    let mut screen = render(&st, &data, &error, &msg, start.elapsed().as_millis());
    put(&mut screen, "clear", Bool(clear));
    put(&mut screen, "mode", s(t(&peer, "mode")));
    put(&mut screen, "model", s(t(&peer, "modelName")));
    put(&mut screen, "effort", s(t(&peer, "thinking")));
    put(&mut screen, "live", Bool(yes(&data, "live")));
    put(&mut screen, "status", s(t(&data, "status")));
    put(
        &mut screen,
        "hasSession",
        Bool(!t(&peer, "sessionId").is_empty()),
    );
    put(
        &mut screen,
        "canSend",
        Bool(peer != Null && (data != Null || t(&peer, "sessionId").is_empty())),
    );
    if page == "monitor" && data != Null {
        let n = show(g(&st, "window"))
            .parse::<usize>()
            .unwrap_or(10)
            .clamp(5, 50);
        put(&mut screen, "dashboard", monitor::overview(&data, n));
    }
    if page == "turn" && peer != Null && error.is_empty() {
        match call(t(&peer, "code"), &op("monitor")) {
            Ok(measured) => {
                put(&mut screen, "rate", s(&monitor::badge(&measured)));
                put(&mut screen, "phase", s(t(&measured, "phaseLabel")));
                if !yes(&data, "live") {
                    if let Ok(host) = call(t(&peer, "code"), &op("status")) {
                        let phase = if !t(g(&peer, "remoteModel"), "modelId").is_empty() {
                            format!("Online · API · {}", t(&peer, "modelName"))
                        } else {
                            server_summary(&host)
                        };
                        put(&mut screen, "phase", s(&phase));
                        if t(&peer, "modelName") == "Host default" {
                            if yes(g(&host, "backend"), "loaded") {
                                put(
                                    &mut screen,
                                    "model",
                                    g(g(&host, "backend"), "modelId").clone(),
                                )
                            }
                            if let Some(model) = list(&host, "instances")
                                .iter()
                                .find(|m| t(m, "id") == t(&host, "defaultId"))
                            {
                                put(
                                    &mut screen,
                                    "model",
                                    s(first(model, &["label", "model", "id"])),
                                );
                            }
                        }
                    }
                }
                put(
                    &mut screen,
                    "seconds",
                    Num(if yes(&data, "live") { "1" } else { "3" }.into()),
                );
            }
            Err(_) => {
                put(&mut screen, "phase", s("Host unavailable"));
                put(&mut screen, "seconds", Num("6".into()))
            }
        }
    }
    obj(vec![("state", st), ("view", screen)])
}

fn tuning(peer: &Json, data: &Json, editing: bool) -> Vec<Json> {
    let mut out = Vec::new();
    if data == &Null {
        return out;
    }
    let id = t(peer, "editing");
    let model = list(data, "models")
        .iter()
        .find(|m| t(m, "model") == id)
        .unwrap_or(&Null);
    let draft = g(peer, "loadPlan");
    let opts = if editing { draft } else { &Null };
    let pick = |key: &str, value: Json| {
        let mut o = select(opts, &["gpuRoles", "resourceProfile", "vision"]);
        put(&mut o, key, value);
        obj(vec![("op", s("editLoad")), ("options", o)])
    };
    let values = g(data, "values");
    if editing {
        out.push(card(id,"Changes below take effect when you load this model. Expert settings are saved on the host.",vec![("Tune model",arg("autoTune","model",id)),("Expert settings",arg("expert","model",id)),("Reset choices",arg("tuning","model",id))]));
    } else {
        out.push(card(
            t(peer, "name"),
            &format!(
                "{}\n{} GB RAM · {} GB free disk",
                t(g(data, "cpu"), "name"),
                show(g(data, "ram_gb")),
                show(g(data, "disk_free_gb"))
            ),
            vec![
                ("Server settings", nav("hostSettings")),
                ("Model sharing", nav("network")),
            ],
        ));
    }
    let cards = list(data, "gpus");
    if cards.is_empty() {
        out.push(card(
            "Graphics cards",
            "Strata did not report any GPUs on this host.",
            vec![],
        ))
    }
    let roles = if g(opts, "gpuRoles") != &Null {
        g(opts, "gpuRoles")
    } else {
        g(model, "gpuRoles")
    };
    for gpu in cards {
        let index = show(g(gpu, "index"));
        let role = t(roles, &index);
        let vendor = t(data, "engine_vendor");
        let compatible =
            vendor.is_empty() || t(gpu, "vendor").is_empty() || vendor == t(gpu, "vendor");
        let mut buttons = vec![];
        let mut info = format!(
            "{} GB VRAM · {} GB free",
            show(g(gpu, "vram_gb")),
            g(gpu, "free_gb")
                .string()
                .parse::<f64>()
                .map(|v| format!("{v:.1}"))
                .unwrap_or_else(|_| "—".into())
        );
        if !compatible {
            info.push_str("\nDifferent vendor from this engine")
        }
        if !t(gpu, "problem").is_empty() {
            info.push_str(&format!("\n{}", t(gpu, "problem")))
        }
        if editing && compatible {
            info.push_str(&format!(
                "\nRole · {}",
                if !role.is_empty() {
                    role
                } else if roles == &Null {
                    "Host default"
                } else {
                    "off"
                }
            ));
            for (label, value) in [("Main", "main"), ("Helper", "helper"), ("Off", "off")] {
                let mut next = obj(vec![]);
                for other in cards {
                    let key = show(g(other, "index"));
                    if vendor != "" && t(other, "vendor") != "" && vendor != t(other, "vendor") {
                        continue;
                    }
                    let old = t(roles, &key);
                    let chosen = if key == index {
                        value
                    } else if old == "main" && value == "main" {
                        "helper"
                    } else if old.is_empty() {
                        "off"
                    } else {
                        old
                    };
                    put(&mut next, &key, s(chosen));
                }
                buttons.push((label, pick("gpuRoles", next)))
            }
        }
        out.push(card(
            &format!("GPU {index} · {}", t(gpu, "name")),
            &info,
            buttons,
        ))
    }
    if !editing {
        out.push(heading("Load configuration"));
        for m in list(data, "models").iter().filter(|m| yes(m, "ready")) {
            let mid = t(m, "model");
            out.push(card(
                first(m, &["label", "name", "model"]),
                mid,
                vec![
                    ("Configure load", arg("tuning", "model", mid)),
                    ("Tune model", arg("autoTune", "model", mid)),
                    ("Expert settings", arg("expert", "model", mid)),
                ],
            ));
        }
        if !list(data, "models").iter().any(|m| yes(m, "ready")) {
            out.push(card(
                "No prepared model",
                "Per-model controls become editable when Strata has a prepared quant.",
                vec![("Model catalog", nav("catalog"))],
            ));
        }
        let mut group = "";
        for f in list(data, "fields")
            .iter()
            .filter(|f| g(f, "supported") != &Bool(false))
        {
            if t(f, "group") != group {
                group = t(f, "group");
                out.push(heading(group))
            }
            out.push(card(t(f, "label"), t(f, "hint"), vec![]));
        }
        return out;
    }
    let profile = if t(opts, "resourceProfile").is_empty() {
        t(model, "resourceProfile")
    } else {
        t(opts, "resourceProfile")
    };
    let vision = if !t(opts, "vision").is_empty() {
        t(opts, "vision")
    } else if g(model, "visionEnabled") == &Bool(false) {
        "no"
    } else {
        t(model, "visionDevice")
    };
    out.push(card(
        "Resource profile",
        if profile == "" {
            "Host default"
        } else {
            profile
        },
        vec![
            ("Work", pick("resourceProfile", s("work"))),
            ("Performance", pick("resourceProfile", s("performance"))),
        ],
    ));
    out.push(card(
        "Vision",
        if vision == "" { "Host default" } else { vision },
        vec![
            ("On", pick("vision", s("yes"))),
            ("GPU", pick("vision", s("gpu"))),
            ("CPU", pick("vision", s("cpu"))),
            ("Off", pick("vision", s("no"))),
        ],
    ));
    let mut load = select(opts, &["gpuRoles", "resourceProfile", "vision"]);
    put(&mut load, "op", s("load"));
    put(&mut load, "model", s(id));
    if cards.len() > 1 {
        let split = t(values, "layer_split");
        out.push(card("Layer split",&format!("Saved · {}\nWhen assigning cards, enter auto or one split point per boundary, e.g. 16,32.",if split.is_empty(){"auto"}else{split}),vec![]));
        if g(opts, "gpuRoles") != &Null {
            if !split.is_empty() {
                put(&mut load, "layerSplit", s(split))
            }
            out.push(input("Layer split for this load", "layerSplit"));
        }
    }
    let mut alongside = load.clone();
    put(&mut alongside, "multiple", Bool(true));
    out.push(card(
        "Launch",
        &format!(
            "Memory mode · {}\nGPU order · {}\nVRAM reserve · {} MiB\nParallel slots · {}",
            show(g(model, "lowRamMode")),
            show(g(values, "gpu_order")),
            show(g(values, "vram_reserve_mib")),
            show(g(values, "parallel"))
        ),
        vec![("Load / switch", load), ("Load alongside", alongside)],
    ));
    out
}
