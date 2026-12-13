#[derive(Clone, Debug, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(String),
    Str(String),
    Arr(Vec<Json>),
    Obj(JsonObject),
}
use Json::*;
type Result<T> = std::result::Result<T, String>;

type JsonField = (String, Json);

#[derive(Clone, Debug, Default, PartialEq)]
struct JsonObject(Vec<JsonField>);

impl JsonObject {
    fn new() -> Self {
        Self(Vec::new())
    }

    fn from_parsed_fields(mut fields: Vec<JsonField>) -> Result<Self> {
        fields.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        if fields.windows(2).any(|pair| pair[0].0 == pair[1].0) {
            return Err("Duplicate JSON field".into());
        }
        Ok(Self(fields))
    }

    fn find(&self, key: &str) -> std::result::Result<usize, usize> {
        self.0.binary_search_by(|(name, _)| name.as_str().cmp(key))
    }

    fn get(&self, key: &str) -> Option<&Json> {
        self.find(key).ok().map(|index| &self.0[index].1)
    }

    #[cfg(not(target_os = "android"))]
    fn get_mut(&mut self, key: &str) -> Option<&mut Json> {
        self.find(key).ok().map(|index| &mut self.0[index].1)
    }

    fn insert(&mut self, key: String, value: Json) -> Option<Json> {
        match self.find(&key) {
            Ok(index) => Some(std::mem::replace(&mut self.0[index].1, value)),
            Err(index) => {
                self.0.insert(index, (key, value));
                None
            }
        }
    }

    fn iter(&self) -> impl DoubleEndedIterator<Item = (&String, &Json)> + ExactSizeIterator {
        self.into_iter()
    }
}

impl FromIterator<JsonField> for JsonObject {
    fn from_iter<I: IntoIterator<Item = JsonField>>(fields: I) -> Self {
        let mut fields: Vec<_> = fields.into_iter().collect();
        fields.sort_by(|a, b| a.0.cmp(&b.0));
        fields.dedup_by(|later, earlier| {
            if later.0 != earlier.0 {
                return false;
            }
            std::mem::swap(&mut later.1, &mut earlier.1);
            true
        });
        Self(fields)
    }
}

impl Extend<JsonField> for JsonObject {
    fn extend<I: IntoIterator<Item = JsonField>>(&mut self, fields: I) {
        for (key, value) in fields {
            self.insert(key, value);
        }
    }
}

impl IntoIterator for JsonObject {
    type Item = JsonField;
    type IntoIter = std::vec::IntoIter<JsonField>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a> IntoIterator for &'a JsonObject {
    type Item = (&'a String, &'a Json);
    type IntoIter =
        std::iter::Map<std::slice::Iter<'a, JsonField>, fn(&'a JsonField) -> Self::Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter().map(|(key, value)| (key, value))
    }
}

impl<'a> IntoIterator for &'a mut JsonObject {
    type Item = (&'a String, &'a mut Json);
    type IntoIter =
        std::iter::Map<std::slice::IterMut<'a, JsonField>, fn(&'a mut JsonField) -> Self::Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter_mut().map(|(key, value)| (&*key, value))
    }
}

impl Json {
    fn get(&self, k: &str) -> Result<&Json> {
        if let Obj(o) = self {
            o.get(k).ok_or_else(|| format!("Missing {k}"))
        } else {
            Err("Expected object".into())
        }
    }
    fn text(&self) -> Result<&str> {
        if let Str(s) = self {
            Ok(s)
        } else {
            Err("Expected text".into())
        }
    }
    fn array(&self) -> Result<&Vec<Json>> {
        if let Arr(v) = self {
            Ok(v)
        } else {
            Err("Expected array".into())
        }
    }
    fn string(&self) -> String {
        match self {
            Null => "null".into(),
            Bool(b) => b.to_string(),
            Num(s) => s.clone(),
            Str(s) => quote(s),
            Arr(v) => format!(
                "[{}]",
                v.iter().map(Json::string).collect::<Vec<_>>().join(",")
            ),
            Obj(o) => format!(
                "{{{}}}",
                o.iter()
                    .map(|(k, v)| format!("{}:{}", quote(k), v.string()))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
        }
    }
}
fn obj(fields: Vec<(&str, Json)>) -> Json {
    Obj(fields.into_iter().map(|(k, v)| (k.into(), v)).collect())
}
fn s(v: &str) -> Json {
    Str(v.into())
}
fn quote(v: &str) -> String {
    let mut out = String::from("\"");
    for c in v.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}
struct Parser<'a> {
    b: &'a [u8],
    i: usize,
}
impl<'a> Parser<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\n' | b'\r' | b'\t') {
            self.i += 1;
        }
    }
    fn take(&mut self, c: u8) -> bool {
        self.ws();
        if self.b.get(self.i) == Some(&c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn hex(&mut self) -> Result<u32> {
        if self.i + 4 > self.b.len() {
            return Err("Short unicode escape".into());
        }
        let v = std::str::from_utf8(&self.b[self.i..self.i + 4]).map_err(|_| "Invalid unicode")?;
        self.i += 4;
        u32::from_str_radix(v, 16).map_err(|_| "Invalid unicode escape".into())
    }
    fn str(&mut self) -> Result<String> {
        if !self.take(b'"') {
            return Err("Expected quoted text".into());
        }
        let mut out = Vec::new();
        loop {
            let c = *self.b.get(self.i).ok_or("Unterminated text")?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(out).map_err(|_| "Invalid UTF-8".into()),
                b'\\' => {
                    let e = *self.b.get(self.i).ok_or("Missing escape")?;
                    self.i += 1;
                    match e {
                        b'"' | b'\\' | b'/' => out.push(e),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'n' => out.push(10),
                        b'r' => out.push(13),
                        b't' => out.push(9),
                        b'u' => {
                            let mut n = self.hex()?;
                            if (0xd800..=0xdbff).contains(&n) {
                                if self.b.get(self.i..self.i + 2) != Some(b"\\u") {
                                    return Err("Missing surrogate".into());
                                }
                                self.i += 2;
                                let low = self.hex()?;
                                if !(0xdc00..=0xdfff).contains(&low) {
                                    return Err("Invalid surrogate".into());
                                }
                                n = 0x10000 + ((n - 0xd800) << 10) + (low - 0xdc00);
                            }
                            let c = char::from_u32(n).ok_or("Invalid unicode scalar")?;
                            let mut buf = [0; 4];
                            out.extend(c.encode_utf8(&mut buf).as_bytes());
                        }
                        _ => return Err("Invalid escape".into()),
                    }
                }
                0..=31 => return Err("Unescaped control character".into()),
                _ => out.push(c),
            }
        }
    }
    fn value(&mut self, depth: usize) -> Result<Json> {
        if depth > 64 {
            return Err("JSON nesting limit exceeded".into());
        }
        self.ws();
        match self.b.get(self.i).copied() {
            Some(b'"') => Ok(Str(self.str()?)),
            Some(b'{') => {
                self.i += 1;
                let mut fields = Vec::new();
                if self.take(b'}') {
                    return Ok(Obj(JsonObject::new()));
                }
                loop {
                    let k = self.str()?;
                    if !self.take(b':') {
                        return Err("Missing colon".into());
                    }
                    let v = self.value(depth + 1)?;
                    fields
                        .try_reserve(1)
                        .map_err(|_| "Insufficient memory to parse JSON object")?;
                    fields.push((k, v));
                    if self.take(b'}') {
                        break;
                    }
                    if !self.take(b',') {
                        return Err("Missing comma".into());
                    }
                }
                Ok(Obj(JsonObject::from_parsed_fields(fields)?))
            }
            Some(b'[') => {
                self.i += 1;
                let mut v = Vec::new();
                if self.take(b']') {
                    return Ok(Arr(v));
                }
                loop {
                    v.push(self.value(depth + 1)?);
                    if self.take(b']') {
                        break;
                    }
                    if !self.take(b',') {
                        return Err("Missing comma".into());
                    }
                }
                Ok(Arr(v))
            }
            Some(b't') => self.literal(b"true", Bool(true)),
            Some(b'f') => self.literal(b"false", Bool(false)),
            Some(b'n') => self.literal(b"null", Null),
            Some(b'-' | b'0'..=b'9') => {
                let start = self.i;
                if self.b[self.i] == b'-' {
                    self.i += 1;
                }
                match self.b.get(self.i) {
                    Some(b'0') => self.i += 1,
                    Some(b'1'..=b'9') => {
                        while matches!(self.b.get(self.i), Some(b'0'..=b'9')) {
                            self.i += 1
                        }
                    }
                    _ => return Err("Invalid number".into()),
                }
                if self.b.get(self.i) == Some(&b'.') {
                    self.i += 1;
                    let n = self.i;
                    while matches!(self.b.get(self.i), Some(b'0'..=b'9')) {
                        self.i += 1
                    }
                    if self.i == n {
                        return Err("Missing fraction".into());
                    }
                }
                if matches!(self.b.get(self.i), Some(b'e' | b'E')) {
                    self.i += 1;
                    if matches!(self.b.get(self.i), Some(b'+' | b'-')) {
                        self.i += 1
                    }
                    let n = self.i;
                    while matches!(self.b.get(self.i), Some(b'0'..=b'9')) {
                        self.i += 1
                    }
                    if self.i == n {
                        return Err("Missing exponent".into());
                    }
                }
                Ok(Num(std::str::from_utf8(&self.b[start..self.i])
                    .unwrap()
                    .into()))
            }
            _ => Err("Invalid JSON value".into()),
        }
    }
    fn literal(&mut self, w: &[u8], v: Json) -> Result<Json> {
        if self.b.get(self.i..self.i + w.len()) != Some(w) {
            return Err("Invalid literal".into());
        }
        self.i += w.len();
        Ok(v)
    }
}
fn parse(text: &str) -> Result<Json> {
    if text.len() > 256 * 1024 * 1024 {
        return Err("JSON exceeds 256 MiB".into());
    }
    let mut p = Parser {
        b: text.as_bytes(),
        i: 0,
    };
    let v = p.value(0)?;
    p.ws();
    if p.i != p.b.len() {
        return Err("Trailing JSON data".into());
    }
    Ok(v)
}
fn field<'a>(j: &'a Json, k: &str) -> Result<&'a str> {
    j.get(k)?.text()
}
