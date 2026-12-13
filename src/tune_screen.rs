use super::*;

pub(super) fn choices(peer: &Json) -> Json {
    let mut options = select(
        g(peer, "tunePlan"),
        &[
            "mode",
            "use",
            "resourceProfile",
            "vision",
            "allowSmallDifferences",
            "visionUnavailable",
        ],
    );
    if t(&options, "mode").is_empty() {
        put(&mut options, "mode", s("quick"))
    }
    if t(&options, "use").is_empty() {
        put(&mut options, "use", s("chat"))
    }
    put(&mut options, "model", g(peer, "editing").clone());
    options
}
pub(super) fn render(peer: &Json, data: &Json, seconds: &mut i32) -> Vec<Json> {
    let plan = choices(peer);
    let model = t(&plan, "model");
    let mut result=vec![card(model,"Tuning benchmarks this quant on the selected computer. Strata unloads models during a run. Reload to use the saved settings.",vec![("Expert settings",arg("expert","model",model)),("Refresh",op("refresh"))])];
    if data == &Null {
        return result;
    }
    let job = list(data, "jobs")
        .iter()
        .find(|j| t(j, "state") == "running")
        .or_else(|| {
            list(data, "jobs")
                .iter()
                .find(|j| t(j, "id") == t(peer, "tuneJob"))
        })
        .or_else(|| list(data, "jobs").last());
    if let Some(job) = job {
        let p = g(job, "progress");
        let r = g(job, "result");
        let mut detail = [
            t(job, "summary"),
            t(p, "text"),
            t(job, "error"),
            t(r, "summary"),
            t(r, "message"),
        ]
        .into_iter()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
        if g(p, "runsPlanned") != &Null {
            detail.push_str(&format!(
                "\n{} / {} runs · {} min left",
                show(g(p, "runsDone")),
                show(g(p, "runsPlanned")),
                show(g(p, "minutesLeft"))
            ));
        }
        for point in list(p, "speeds") {
            detail.push_str(&format!(
                "\n{}  {} tok/s",
                t(point, "label"),
                show(g(point, "tok_s"))
            ));
        }
        if g(r, "gain_pct") != &Null {
            detail.push_str(&format!("\nGain {}%", show(g(r, "gain_pct"))));
        }
        let live = t(job, "state") == "running";
        result.push(card(
            &format!("{} · {}", t(job, "kind"), t(job, "state")),
            &detail,
            if live {
                vec![("Stop tuning", arg("cancelJob", "id", t(job, "id")))]
            } else {
                vec![]
            },
        ));
        if live {
            *seconds = 2;
            return result;
        }
    }
    let status = g(data, "tune");
    let active = g(status, "active");
    let choose = |key: &str, value: &str| arg("tuneChoice", key, value);
    let selected = |k: &str| {
        if t(&plan, k).is_empty() {
            "Host default"
        } else {
            t(&plan, k)
        }
    };
    result.push(card(
        "Resource profile",
        selected("resourceProfile"),
        vec![
            ("Default", choose("resourceProfile", "")),
            ("Work", choose("resourceProfile", "work")),
            ("Performance", choose("resourceProfile", "performance")),
        ],
    ));
    result.push(card(
        "Vision",
        selected("vision"),
        vec![
            ("Default", choose("vision", "")),
            ("On", choose("vision", "yes")),
            ("GPU", choose("vision", "gpu")),
            ("CPU", choose("vision", "cpu")),
            ("Off", choose("vision", "no")),
        ],
    ));
    result.push(card(
        "Benchmark",
        &format!("{} · {}", selected("mode"), selected("use")),
        vec![
            ("Quick · ~20 min", choose("mode", "quick")),
            ("Thorough · up to 2 h", choose("mode", "thorough")),
            ("Chat", choose("use", "chat")),
            ("Coding", choose("use", "coding")),
        ],
    ));
    let allow = yes(&plan, "allowSmallDifferences");
    result.push(card(
        "Answer differences",
        if allow {
            "Small differences allowed"
        } else {
            "Keep standard precision"
        },
        vec![(
            if allow {
                "Keep precision"
            } else {
                "Allow small differences"
            },
            obj(vec![
                ("op", s("tuneChoice")),
                ("allowSmallDifferences", Bool(!allow)),
            ]),
        )],
    ));
    let start = |kind: &str| {
        let mut event = arg("startTune", "kind", kind);
        if active != &Null {
            put(&mut event, "presetId", g(active, "id").clone())
        }
        event
    };
    let mut actions = vec![("Start tuning", start("autotune"))];
    if active != &Null {
        actions.push(("Recheck", start("recheck")));
        actions.push(("Turn off", arg("presetAction", "action", "off")));
    }
    if yes(status, "can_undo") {
        actions.push(("Undo", arg("presetAction", "action", "undo")))
    }
    let mut summary = if active == &Null {
        "No active preset".to_owned()
    } else {
        format!("{} · {}", t(active, "name"), t(status, "state"))
    };
    for reason in list(status, "reasons") {
        summary.push_str(&format!("\n{}", show(reason)))
    }
    let effective = g(data, "effective");
    for change in list(effective, "changed") {
        summary.push_str(&format!(
            "\n{}  {} → {}",
            t(change, "flag"),
            show(g(change, "was")),
            show(g(change, "now"))
        ))
    }
    if !t(effective, "why_not").is_empty() {
        summary.push_str(&format!("\n{}", t(effective, "why_not")))
    }
    result.push(card("Current tuning", &summary, actions));
    for preset in list(status, "presets") {
        let id = t(preset, "id");
        let command = |act: &str| {
            obj(vec![
                ("op", s("presetAction")),
                ("action", s(act)),
                ("presetId", s(id)),
            ])
        };
        let mut buttons = vec![];
        if !yes(preset, "active") {
            buttons.push(("Use", command("apply")))
        }
        buttons.push(("Rename", command("rename")));
        if !yes(preset, "active") {
            buttons.push(("Delete", command("delete")))
        }
        result.push(card(
            t(preset, "name"),
            &format!(
                "{} tok/s · {}% gain · {}",
                show(g(preset, "decode_tok_s")),
                show(g(preset, "gain_pct")),
                t(g(preset, "answers"), "class")
            ),
            vec![],
        ));
        result.push(input("New preset name", &format!("preset_{id}")));
        result.push(card("", "", buttons));
    }
    result
}
