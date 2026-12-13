use super::*;

impl Host {
    pub(super) fn tune(&self, q: &Json) -> Result<Json> {
        let op = field(q, "op")?;
        let model = id(q, "model")?;
        let mut config = obj(vec![("model", s(&model))]);
        let mut query = format!("model={model}");
        for (k, choices) in [
            ("resourceProfile", &["work", "performance"][..]),
            ("vision", &["yes", "no", "gpu", "cpu"][..]),
        ] {
            let v = t(q, k);
            if v.is_empty() {
                continue;
            }
            if !choices.contains(&v) {
                return Err(format!("Invalid {k}"));
            }
            put(&mut config, k, s(v));
            query.push_str(&format!("&{k}={v}"));
        }
        match op {
            "autoTune" => {
                let native = self.get("/api/native")?;
                let mut out = obj(vec![]);
                let jobs = list(&native, "jobs")
                    .iter()
                    .filter(|j| {
                        matches!(t(j, "kind"), "autotune" | "recheck") && t(j, "model") == model
                    })
                    .map(|j| {
                        select(
                            j,
                            &[
                                "id", "kind", "state", "summary", "error", "progress", "result",
                            ],
                        )
                    })
                    .collect::<Vec<_>>();
                let live = jobs.iter().any(|j| t(j, "state") == "running");
                put(&mut out, "jobs", Arr(jobs));
                if !live {
                    let status = self.get(&format!("/api/native/tune/status?{query}"))?;
                    put(
                        &mut out,
                        "tune",
                        select(
                            &status,
                            &[
                                "active",
                                "state",
                                "reasons",
                                "presets",
                                "can_undo",
                                "switched_off",
                                "last_active",
                            ],
                        ),
                    );
                    if let Ok(e) = self.get(&format!("/api/native/tune/effective?{query}")) {
                        put(
                            &mut out,
                            "effective",
                            select(&e, &["applied", "changed", "why_not"]),
                        );
                    }
                }
                Ok(out)
            }
            "startTune" => {
                let kind = field(q, "kind")?;
                if !matches!(kind, "autotune" | "recheck")
                    || !matches!(t(q, "mode"), "quick" | "thorough")
                    || !matches!(t(q, "use"), "chat" | "coding")
                {
                    return Err("Invalid tuning plan".into());
                }
                for key in ["mode", "use", "allowSmallDifferences", "visionUnavailable"] {
                    if let Ok(value) = q.get(key) {
                        put(&mut config, key, value.clone())
                    }
                }
                if !t(q, "presetId").is_empty() {
                    put(&mut config, "presetId", s(&id(q, "presetId")?))
                }
                let result = self.post(
                    "/api/native/operations",
                    obj(vec![("kind", s(kind)), ("args", config)]),
                )?;
                Ok(select(&result, &["id", "state", "model"]))
            }
            "presetAction" => {
                let action = field(q, "action")?;
                match action {
                    "off" | "undo" => {
                        self.post(&format!("/api/native/tune/{action}"), config)?;
                    }
                    "apply" | "rename" | "delete" => {
                        let preset = id(q, "presetId")?;
                        if !(8..=32).contains(&preset.len())
                            || !preset.bytes().all(|b| b.is_ascii_hexdigit())
                        {
                            return Err("Invalid tuning preset".into());
                        }
                        let data = if action == "rename" {
                            select(q, &["name"])
                        } else {
                            obj(vec![])
                        };
                        self.post(&format!("/api/native/tune/presets/{preset}/{action}"), data)?;
                    }
                    _ => return Err("Unknown tuning action".into()),
                }
                Ok(Null)
            }
            _ => Err("Unknown tuning request".into()),
        }
    }
}
