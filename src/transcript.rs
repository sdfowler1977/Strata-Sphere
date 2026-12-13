use super::*;

fn iso_now() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = now.as_secs();
    let mut days = seconds / 86400;
    let mut year = 1970;
    let leap = |y: u64| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    loop {
        let length = if leap(year) { 366 } else { 365 };
        if days < length {
            break;
        }
        days -= length;
        year += 1
    }
    let mut month = 1;
    for n in [
        31,
        if leap(year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ] {
        if days < n {
            break;
        }
        days -= n;
        month += 1
    }
    format!(
        "{year:04}-{month:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        days + 1,
        seconds / 3600 % 24,
        seconds / 60 % 60,
        seconds % 60,
        now.subsec_millis()
    )
}
fn text(m: &Json) -> &str {
    if t(m, "text").is_empty() {
        t(m, "content")
    } else {
        t(m, "text")
    }
}
fn row(m: &Json) -> Json {
    let mut r = select(m, &["role", "id", "at", "local", "requestId", "error"]);
    put(&mut r, "text", s(text(m)));
    r
}

impl Turn {
    pub(super) fn page(&self, q: &Json) -> Json {
        let mut result = self.view();
        let size = 48 * 1024;
        let mut count = 0;
        let mut pages = vec![vec![]];
        for m in &self.lines {
            let mut rest = text(m);
            loop {
                let n = rest.floor_char_boundary(size.min(rest.len()));
                let mut part = row(m);
                put(&mut part, "text", s(&rest[..n]));
                let bytes = part.string().len();
                if count > 0 && (count + bytes > 384 * 1024 || pages.last().unwrap().len() >= 64) {
                    pages.push(vec![]);
                    count = 0;
                }
                count += bytes;
                pages.last_mut().unwrap().push(part);
                rest = &rest[n..];
                if rest.is_empty() {
                    break;
                }
            }
        }
        let last = pages.len() - 1;
        let index = t(q, "cursor").parse::<usize>().unwrap_or(last).min(last);
        put(&mut result, "lines", Arr(pages.swap_remove(index)));
        put(&mut result, "pageIndex", s(&index.to_string()));
        put(&mut result, "lastPage", s(&last.to_string()));
        put(&mut result, "syncError", s(&self.sync_error));
        result
    }
}
impl Host {
    pub(super) fn refresh_chat(&self, key: &str) -> Result<()> {
        let _lock = self.sync.lock().map_err(|_| "Chat sync unavailable")?;
        let (live, dirty, workspace) = self
            .access(key, |turn| {
                (
                    turn.live || turn.interrupted,
                    turn.dirty,
                    turn.workspace.clone(),
                )
            })
            .unwrap_or_default();
        if live {
            return Ok(());
        }
        let path = format!("/api/chats/{key}");
        let data = match self.get(&path) {
            Ok(d) => d,
            Err(e) if e.starts_with("Strata 404 ") && history::phone(key) && dirty => Null,
            Err(e) => return Err(e),
        };
        let mut session = g(&data, "session").clone();
        if data != Null && t(&session, "id").is_empty() {
            put(&mut session, "id", s(key))
        }
        if data != Null && (t(&session, "id") != key || !matches!(g(&session, "messages"), Arr(_)))
        {
            return Err("Unexpected Strata transcript".into());
        }
        let mut messages = list(&session, "messages").to_vec();
        let rev = g(&data, "rev").string().parse::<u64>().unwrap_or(0);
        if dirty {
            let (title, local) =
                self.access(key, |turn| (turn.title.clone(), turn.lines.clone()))?;
            let same = messages.iter().zip(&local).all(|(a, b)| {
                text(a) == text(b)
                    && (t(a, "role") == t(b, "role") || yes(a, "local") && t(b, "role") == "notice")
            });
            if !same {
                return Err("Desktop and phone chats both changed. Both copies were kept. Review the desktop before continuing.".into());
            }
            if messages.len() < local.len() {
                let stamp = iso_now();
                if session == Null {
                    session = obj(vec![
                        ("id", s(key)),
                        ("title", s(&title)),
                        ("createdAt", s(&stamp)),
                        ("workspace", s(&workspace)),
                        ("tokensIn", Num("0".into())),
                        ("tokensOut", Num("0".into())),
                    ]);
                }
                for line in local.iter().skip(messages.len()) {
                    let mut item = select(line, &["role", "id", "at", "requestId", "error"]);
                    if t(&item, "id").is_empty() {
                        put(&mut item, "id", s(&nonce()?))
                    }
                    if t(&item, "at").is_empty() {
                        put(&mut item, "at", s(&stamp))
                    }
                    if t(line, "role") == "notice" {
                        put(&mut item, "role", s("system"));
                        put(&mut item, "local", Bool(true))
                    }
                    put(&mut item, "content", s(text(line)));
                    messages.push(item)
                }
                put(&mut session, "messages", Arr(messages.clone()));
                put(&mut session, "updatedAt", s(&stamp));
                let result = http::save_chat(self.port, &path, &session, rev)?;
                if yes(&result, "conflict") {
                    return Err(
                        "Strata reported a simultaneous save. Check the desktop conflict copy."
                            .into(),
                    );
                }
            }
        }
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "Session store unavailable")?;
        let i = if let Some(index) = sessions.iter().position(|(k, _)| k == key) {
            index
        } else {
            if sessions.len() >= 32 {
                let i = sessions
                    .iter()
                    .position(|(_, v)| !v.live && !v.dirty)
                    .ok_or("All sessions busy")?;
                sessions.remove(i);
            }
            sessions.push_back((
                key.to_owned(),
                Turn {
                    status: "Saved conversation".into(),
                    ..Default::default()
                },
            ));
            sessions.len() - 1
        };
        let turn = &mut sessions[i].1;
        if turn.live {
            return Ok(());
        }
        turn.lines = messages.iter().map(row).collect();
        turn.title = t(&session, "title").into();
        turn.workspace = t(&session, "workspace").into();
        turn.dirty = false;
        turn.sync_error.clear();
        drop(sessions);
        if dirty {
            self.checkpoint(key)
        }
        Ok(())
    }
    pub(super) fn synced(&self, key: &str, q: &Json) -> Result<Json> {
        self.recover(key)?;
        if let Err(e) = self.refresh_chat(key) {
            self.access(key, |v| v.sync_error = e.clone())
                .map_err(|_| e)?
        }
        self.access(key, |v| v.page(q))
    }
}
