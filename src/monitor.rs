use super::*;

fn numeric(row: &Json, key: &str) -> Option<f64> {
    match g(row, key) {
        Num(v) => v.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0),
        _ => None,
    }
}
fn num(v: f64) -> Json {
    Num(format!("{v:.3}"))
}
fn label(v: Option<f64>, unit: &str) -> String {
    match v {
        Some(v) => {
            if unit == "ms" {
                if v >= 1000.0 {
                    format!("{:.2} s", v / 1000.0)
                } else {
                    format!("{v:.0} ms")
                }
            } else {
                format!("{v:.1} {unit}")
            }
        }
        None => "Unavailable".into(),
    }
}
fn tick(v: f64) -> String {
    if v >= 1_000_000.0 {
        format!("{:.1}M", v / 1_000_000.0)
    } else if v >= 10_000.0 {
        format!("{:.1}k", v / 1000.0)
    } else if v.fract().abs() < 0.001 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
    }
}
fn shape(kind: &str, color: &str, fields: Vec<(&str, Json)>) -> Json {
    let mut p = obj(fields);
    put(&mut p, "kind", s(kind));
    put(&mut p, "color", s(color));
    p
}
fn line(x: f64, y: f64, x2: f64, y2: f64, color: &str, width: f64) -> Json {
    shape(
        "line",
        color,
        vec![
            ("x", num(x)),
            ("y", num(y)),
            ("x2", num(x2)),
            ("y2", num(y2)),
            ("width", num(width)),
        ],
    )
}
fn caption(x: f64, y: f64, value: &str, align: &str) -> Json {
    shape(
        "text",
        "muted",
        vec![
            ("x", num(x)),
            ("y", num(y)),
            ("value", s(value)),
            ("size", num(30.0)),
            ("align", s(align)),
        ],
    )
}
fn circle(x: f64, y: f64, r: f64, color: &str) -> Json {
    shape(
        "circle",
        color,
        vec![("x", num(x)), ("y", num(y)), ("radius", num(r))],
    )
}
fn graphic(height: f64, shapes: Vec<Json>) -> Json {
    obj(vec![
        ("width", num(1000.0)),
        ("height", num(height)),
        ("shapes", Arr(shapes)),
    ])
}
fn gauge(title: &str, value: Option<f64>, max: f64, unit: &str, color: &str, source: &str) -> Json {
    let mut paths = vec![shape(
        "arc",
        "border",
        vec![
            ("x", num(90.0)),
            ("y", num(24.0)),
            ("x2", num(350.0)),
            ("y2", num(284.0)),
            ("start", num(135.0)),
            ("sweep", num(270.0)),
            ("width", num(18.0)),
        ],
    )];
    if let Some(v) = value {
        paths.push(shape(
            "arc",
            color,
            vec![
                ("x", num(90.0)),
                ("y", num(24.0)),
                ("x2", num(350.0)),
                ("y2", num(284.0)),
                ("start", num(135.0)),
                ("sweep", num(270.0 * (v / max.max(1.0)).clamp(0.0, 1.0))),
                ("width", num(18.0)),
            ],
        ));
    }
    paths.push(caption(
        220.0,
        168.0,
        if value.is_some() {
            if source.contains("estimated") {
                "ESTIMATE"
            } else {
                "STRATA"
            }
        } else {
            "NO DATA"
        },
        "center",
    ));
    let mut visual = graphic(300.0, paths);
    put(&mut visual, "width", num(440.0));
    obj(vec![
        ("kind", s("gauge")),
        ("title", s(title)),
        (
            "value",
            s(&if source.contains("estimated") && value.is_some() {
                format!("≈{}", label(value, unit))
            } else {
                label(value, unit)
            }),
        ),
        (
            "caption",
            s(&format!("{source}\nScale 0–{}", label(Some(max), unit))),
        ),
        ("visual", visual),
    ])
}
fn series(row: &Json, key: &str) -> Option<f64> {
    numeric(row, key)
}
fn plot(rows: &[Json], title: &str, keys: &[(&str, &str, &str)], unit: &str) -> Json {
    let max = keys
        .iter()
        .flat_map(|(key, _, _)| rows.iter().filter_map(move |r| series(r, key)))
        .fold(0.0, f64::max)
        .max(1.0);
    let mut paths = vec![];
    for fraction in [0.0, 0.5, 1.0] {
        let y = 270.0 - 230.0 * fraction;
        paths.push(line(155.0, y, 970.0, y, "border", 2.0));
        paths.push(caption(135.0, y + 10.0, &tick(max * fraction), "right"));
    }
    paths.push(caption(155.0, 320.0, "Older", "left"));
    paths.push(caption(970.0, 320.0, "Latest", "right"));
    let mut any = false;
    for (key, _, color) in keys {
        let mut prior = None;
        for (i, row) in rows.iter().enumerate() {
            let x = if rows.len() < 2 {
                562.5
            } else {
                155.0 + 815.0 * i as f64 / (rows.len() - 1) as f64
            };
            if let Some(v) = series(row, key) {
                let y = 270.0 - 230.0 * v / max;
                if let Some((px, py)) = prior {
                    paths.push(line(px, py, x, y, color, 5.0));
                }
                paths.push(circle(x, y, 5.0, color));
                prior = Some((x, y));
                any = true;
            } else {
                prior = None;
            }
        }
    }
    if !any {
        paths.push(caption(565.0, 155.0, "No observations yet", "center"));
    }
    obj(vec![
        ("kind", s("plot")),
        ("title", s(title)),
        (
            "caption",
            s(&format!(
                "{unit} · server samples\n{} · gaps mean unavailable",
                keys.iter()
                    .map(|(_, name, _)| *name)
                    .collect::<Vec<_>>()
                    .join(" / ")
            )),
        ),
        (
            "legend",
            Arr(keys
                .iter()
                .map(|(_, name, color)| obj(vec![("label", s(name)), ("color", s(color))]))
                .collect()),
        ),
        ("visual", graphic(340.0, paths)),
    ])
}

fn rate(v: &Json) -> Option<f64> {
    if t(g(v, "telemetry"), "throughput") == "none" {
        None
    } else {
        numeric(v, "outputTps")
    }
}
fn last(v: &Json) -> Option<&Json> {
    list(v, "requests")
        .iter()
        .find(|r| t(r, "state") == "done" && numeric(r, "tokensOut").is_some_and(|n| n > 0.0))
}
pub fn badge(v: &Json) -> String {
    let Some(value) = rate(v) else {
        return last(v)
            .and_then(|row| numeric(row, "tps"))
            .map(|r| format!("Last {r:.1} tok/s"))
            .unwrap_or_else(|| "— tok/s".into());
    };
    format!(
        "{}{value:.1} tok/s",
        if t(g(v, "telemetry"), "throughput") == "estimated" {
            "≈"
        } else {
            ""
        }
    )
}
pub fn overview(v: &Json, n: usize) -> Json {
    let hw = g(v, "hardware");
    let tel = g(v, "telemetry");
    let source = match t(tel, "throughput") {
        "" | "none" => "Waiting for Strata".into(),
        value => format!("Strata · {value}"),
    };
    let samples: Vec<_> = list(v, "samples")
        .iter()
        .rev()
        .take(n)
        .rev()
        .map(|row| {
            if matches!(row, Num(_)) {
                obj(vec![("outputTps", row.clone())])
            } else {
                row.clone()
            }
        })
        .collect();
    let peak = samples
        .iter()
        .filter_map(|r| numeric(r, "outputTps"))
        .fold(1.0, f64::max);
    let scale = peak.max(rate(v).unwrap_or_default()).max(10.0);
    let live =
        if let Some(r) = last(v).filter(|row| rate(v).is_none() && numeric(row, "tps").is_some()) {
            let speed = numeric(r, "tps");
            gauge(
                "LAST COMPLETED REQUEST",
                speed,
                scale.max(speed.unwrap_or_default()),
                "tok/s",
                "accent",
                &format!(
                    "Strata · {} · {} tokens · {}",
                    t(r, "model"),
                    numeric(r, "tokensOut").map(tick).unwrap_or_default(),
                    label(numeric(r, "durationMs"), "ms")
                ),
            )
        } else {
            gauge("LIVE OUTPUT", rate(v), scale, "tok/s", "accent", &source)
        };
    let mut gauges = vec![
        gauge(
            "PROMPT",
            if t(tel, "throughput") == "none" {
                None
            } else {
                numeric(v, "promptTps")
            },
            1000.0,
            "tok/s",
            "success",
            &source,
        ),
        gauge(
            "FIRST TOKEN",
            numeric(tel, "ttftMs"),
            2000.0,
            "ms",
            "accent",
            "Strata server latency",
        ),
        gauge(
            "CONTEXT",
            numeric(g(v, "context"), "pct"),
            100.0,
            "%",
            "accent",
            "Active context",
        ),
        gauge(
            "HOST RAM",
            numeric(hw, "ramUsedGb"),
            numeric(hw, "ramTotalGb").unwrap_or(16.0),
            "GB",
            "success",
            "System memory",
        ),
    ];
    for (k, title, unit, max) in [
        ("gpuLoad", "GPU LOAD", "%", 100.0),
        (
            "vramUsedGb",
            "GPU MEMORY",
            "GB",
            numeric(hw, "vramTotalGb").unwrap_or(24.0),
        ),
        ("gpuTempC", "TEMPERATURE", "°C", 100.0),
    ] {
        if let Some(v) = numeric(hw, k) {
            gauges.push(gauge(
                title,
                Some(v),
                max,
                unit,
                "warning",
                "Strata hardware",
            ))
        }
    }
    if let Some(row) = last(v) {
        let duration = numeric(row, "durationMs");
        gauges.insert(
            0,
            gauge(
                "LAST REQUEST TIME",
                duration,
                5000f64.max(duration.unwrap_or_default()),
                "ms",
                "success",
                "Total time reported by Strata",
            ),
        );
    }
    let mut charts = vec![];
    if t(tel, "throughput") != "none" {
        charts.push(plot(
            &samples,
            "GENERATION",
            &[
                ("outputTps", "Output", "accent"),
                ("promptTps", "Prompt", "success"),
            ],
            "tok/s",
        ));
    }
    if samples.iter().any(|v| numeric(v, "ramUsedGb").is_some()) {
        charts.push(plot(
            &samples,
            "MEMORY",
            &[
                ("ramUsedGb", "RAM", "accent"),
                ("vramUsedGb", "VRAM", "success"),
            ],
            "GB",
        ));
    }
    let totals = g(v, "totals");
    let queue = g(v, "queue");
    let val = |x: &Json, k: &str| numeric(x, k).map(tick).unwrap_or_else(|| "—".into());
    let info = format!(
        "{} running · {} waiting\n{} input tokens · {} output tokens",
        val(queue, "running"),
        val(queue, "waiting"),
        val(totals, "tokensIn"),
        val(totals, "tokensOut")
    );
    charts.push(obj(vec![
        ("title", s("HOST ACTIVITY")),
        ("caption", s(&info)),
    ]));
    obj(vec![
        ("subtitle", s(t(v, "phaseLabel"))),
        ("window", Num(n.to_string())),
        ("live", live),
        ("gauges", Arr(gauges)),
        ("cards", Arr(charts)),
    ])
}
