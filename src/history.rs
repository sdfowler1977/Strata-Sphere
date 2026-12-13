use super::*;
use std::{fs, io::Write, path::PathBuf};

pub(super) struct Store {
    dir: PathBuf,
    secret: [u8; 32],
    lock: Mutex<()>,
}
pub(super) fn phone(key: &str) -> bool {
    key.strip_prefix("sphere-")
        .is_some_and(|v| v.len() == 32 && v.bytes().all(|b| b.is_ascii_hexdigit()))
}
impl Store {
    pub(super) fn read(&self, key: &str) -> Result<Option<Turn>> {
        if !phone(key) {
            return Ok(None);
        }
        let p = self.dir.join(key);
        let raw = match fs::read(p) {
            Ok(v) => v,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(io(e)),
        };
        let plain = crypto::open(&raw, &self.secret)?;
        let v = parse(std::str::from_utf8(&plain).map_err(|_| "Invalid saved chat")?)?;
        if t(&v, "id") != key {
            return Err("Saved conversation identity mismatch".into());
        }
        let interrupted = yes(&v, "live");
        Ok(Some(Turn {
            title: t(&v, "title").into(),
            request: t(&v, "requestId").into(),
            lines: list(&v, "lines").iter().cloned().collect(),
            status: if interrupted {
                "Checking the previous task…".into()
            } else {
                t(&v, "status").into()
            },
            interrupted,
            dirty: yes(&v, "dirty"),
            workspace: t(&v, "workspace").into(),
            ..Default::default()
        }))
    }
    fn write(&self, id: &str, record: Json) -> Result<()> {
        let bytes = crypto::seal(record.string().as_bytes(), &self.secret)?;
        let path = self.dir.join(id);
        let tmp = self.dir.join(format!(".{}.tmp", nonce()?));
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp).map_err(io)?;
        file.write_all(&bytes).map_err(io)?;
        file.sync_all().map_err(io)?;
        drop(file);
        fs::rename(tmp, path).map_err(io)
    }
    pub(super) fn recent(&self) -> Result<Vec<String>> {
        let mut files = vec![];
        for item in fs::read_dir(&self.dir).map_err(io)? {
            let file = item.map_err(io)?;
            let name = file.file_name().to_string_lossy().to_string();
            if phone(&name) && file.file_type().map_err(io)?.is_file() {
                files.push((file.metadata().map_err(io)?.modified().map_err(io)?, name));
            }
        }
        files.sort_unstable_by(|a, b| b.cmp(a));
        Ok(files.into_iter().map(|(_, name)| name).collect())
    }
}
impl Host {
    pub fn persistent(port: u16, dir: PathBuf, secret: [u8; 32]) -> Result<Self> {
        fs::create_dir_all(&dir).map_err(io)?;
        let store = Arc::new(Store {
            dir,
            secret,
            lock: Mutex::new(()),
        });
        let mut h = Self::new(port);
        h.history = Some(store.clone());
        let mut restored = VecDeque::new();
        for id in store.recent()?.into_iter().take(32) {
            match store.read(&id) {
                Ok(Some(turn)) => restored.push_front((id, turn)),
                Ok(None) => {}
                Err(_) => {
                    eprintln!("A saved phone chat could not be opened. Its file was preserved.")
                }
            }
        }
        h.sessions = Arc::new(Mutex::new(restored));
        Ok(h)
    }
    pub(super) fn checkpoint(&self, key: &str) {
        let Some(store) = &self.history else { return };
        if !phone(key) {
            return;
        }
        let Ok(_guard) = store.lock.lock() else {
            return;
        };
        let Ok(record) = self.access(key, |turn| {
            obj(vec![
                ("id", s(key)),
                ("title", s(&turn.title)),
                ("status", s(&turn.status)),
                ("live", Bool(turn.live || turn.interrupted)),
                ("dirty", Bool(turn.dirty)),
                ("workspace", s(&turn.workspace)),
                ("requestId", s(&turn.request)),
                ("lines", Arr(turn.lines.iter().cloned().collect())),
            ])
        }) else {
            return;
        };
        let failed = store.write(key, record).is_err();
        let _ = self.access(key, |turn| turn.save_error = failed);
    }
    pub(super) fn recover(&self, key: &str) -> Result<()> {
        if self.history.is_none() || !phone(key) {
            return Ok(());
        }
        if self.access(key, |_| ()).is_err() {
            if let Some(turn) = self.history.as_ref().unwrap().read(key)? {
                let mut rows = self
                    .sessions
                    .lock()
                    .map_err(|_| "Session store unavailable")?;
                if !rows.iter().any(|(id, _)| id == key) {
                    if rows.len() >= 32 {
                        let i = rows
                            .iter()
                            .position(|(_, t)| !t.live && !t.dirty)
                            .ok_or("All sessions busy")?;
                        rows.remove(i);
                    }
                    rows.push_back((key.into(), turn));
                }
            }
        }
        if !self
            .access(key, |turn| turn.interrupted && !turn.live)
            .unwrap_or(false)
        {
            return Ok(());
        }
        let active = self.get("/api/chat/active")?;
        if let Some(turn) = list(&active, "turns")
            .iter()
            .find(|v| t(v, "chatId") == key)
        {
            let q = obj(vec![
                ("sessionId", s(key)),
                ("requestId", g(turn, "requestId").clone()),
            ]);
            self.begin(&q, true)?;
        } else {
            self.access(key, |turn| {
                if turn.interrupted {
                    turn.interrupted = false;
                    turn.status = "Previous stream ended. Showing the last saved messages.".into();
                }
            })?;
        }
        Ok(())
    }
}
