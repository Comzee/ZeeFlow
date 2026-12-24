// SPDX-License-Identifier: MIT
//! The little JSON the interface needs: a strict parser for request bodies and three helpers to write answers.
//!
//! Strict on purpose: a name given twice, text after the value, or more than [`DEPTH_MAX`] levels is an error. Two programs that
//! read such a text differently is how a safety field gets lost.

/// Deepest nesting taken. The interface needs 3.
const DEPTH_MAX: usize = 8;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Value>),
    Obj(Vec<(String, Value)>),
}

/// The one value in `text`, or what is wrong and at which byte.
pub fn parse(text: &[u8]) -> Result<Value, String> {
    let text = std::str::from_utf8(text).map_err(|_| "not UTF-8".to_string())?;
    let mut p = Parser { text, at: 0 };
    let v = p.value(0)?;
    p.space();
    if p.at != text.len() { p.fail("text after the value") } else { Ok(v) }
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
}

impl Parser<'_> {
    fn fail<T>(&self, what: &str) -> Result<T, String> {
        Err(format!("JSON: {what} at byte {}", self.at))
    }
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }
    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            self.at += 1;
        }
    }
    fn eat(&mut self, c: u8) -> bool {
        self.space();
        let hit = self.peek() == Some(c);
        self.at += hit as usize;
        hit
    }

    fn value(&mut self, depth: usize) -> Result<Value, String> {
        if depth > DEPTH_MAX {
            return self.fail("nested too deeply");
        }
        self.space();
        match self.peek() {
            Some(b'{') => {
                self.at += 1;
                let mut fields: Vec<(String, Value)> = Vec::new();
                if self.eat(b'}') {
                    return Ok(Value::Obj(fields));
                }
                loop {
                    self.space();
                    let name = self.string()?;
                    if fields.iter().any(|(n, _)| *n == name) {
                        return self.fail("a name given twice");
                    }
                    if !self.eat(b':') {
                        return self.fail("no `:`");
                    }
                    let v = self.value(depth + 1)?;
                    fields.push((name, v));
                    if self.eat(b'}') {
                        return Ok(Value::Obj(fields));
                    }
                    if !self.eat(b',') {
                        return self.fail("no `,` or `}`");
                    }
                }
            }
            Some(b'[') => {
                self.at += 1;
                let mut items = Vec::new();
                if self.eat(b']') {
                    return Ok(Value::Arr(items));
                }
                loop {
                    items.push(self.value(depth + 1)?);
                    if self.eat(b']') {
                        return Ok(Value::Arr(items));
                    }
                    if !self.eat(b',') {
                        return self.fail("no `,` or `]`");
                    }
                }
            }
            Some(b'"') => self.string().map(Value::Str),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => {
                for (word, v) in [("true", Value::Bool(true)), ("false", Value::Bool(false)), ("null", Value::Null)] {
                    if self.text[self.at..].starts_with(word) {
                        self.at += word.len();
                        return Ok(v);
                    }
                }
                self.fail("no value")
            }
        }
    }

    fn digits(&mut self) -> usize {
        let from = self.at;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.at += 1;
        }
        self.at - from
    }

    fn number(&mut self) -> Result<Value, String> {
        let from = self.at;
        self.at += (self.peek() == Some(b'-')) as usize;
        let zero = self.peek() == Some(b'0');
        let n = self.digits();
        if n == 0 || (zero && n > 1) {
            return self.fail("a bad number");
        }
        if self.peek() == Some(b'.') {
            self.at += 1;
            if self.digits() == 0 {
                return self.fail("a bad number");
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.at += 1;
            self.at += matches!(self.peek(), Some(b'+' | b'-')) as usize;
            if self.digits() == 0 {
                return self.fail("a bad number");
            }
        }
        match self.text[from..self.at].parse::<f64>() {
            Ok(v) if v.is_finite() => Ok(Value::Num(v)),
            _ => self.fail("a number out of range"),
        }
    }

    fn string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return self.fail("no string");
        }
        self.at += 1;
        let mut out = String::new();
        loop {
            // Everything up to the next quote, backslash or control character is taken as it is.
            let rest = &self.text[self.at..];
            let n = rest.bytes().position(|b| b == b'"' || b == b'\\' || b < 0x20).unwrap_or(rest.len());
            out.push_str(&rest[..n]);
            self.at += n;
            match self.peek() {
                Some(b'"') => {
                    self.at += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.at += 1;
                    let c = self.peek();
                    self.at += 1;
                    out.push(match c {
                        Some(c @ (b'"' | b'\\' | b'/')) => c as char,
                        Some(b'b') => '\u{8}',
                        Some(b'f') => '\u{c}',
                        Some(b'n') => '\n',
                        Some(b'r') => '\r',
                        Some(b't') => '\t',
                        Some(b'u') => self.unicode()?,
                        _ => {
                            self.at -= 1;
                            return self.fail("a bad escape");
                        }
                    });
                }
                _ => return self.fail("a string that does not end"),
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let Some(h) = self.text.get(self.at..self.at + 4).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit())) else {
            return self.fail("a bad \\u escape");
        };
        self.at += 4;
        Ok(u32::from_str_radix(h, 16).unwrap_or(0))
    }

    /// After `\u`: one character, which may need a second `\u` (a surrogate pair).
    fn unicode(&mut self) -> Result<char, String> {
        let first = self.hex4()?;
        let code = if (0xD800..0xDC00).contains(&first) && self.text[self.at..].starts_with("\\u") {
            self.at += 2;
            let second = self.hex4()?;
            if !(0xDC00..0xE000).contains(&second) {
                return self.fail("half a surrogate pair");
            }
            0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
        } else {
            first
        };
        char::from_u32(code).map_or_else(|| self.fail("half a surrogate pair"), Ok)
    }
}

/// Appends `s` as a JSON string.
pub fn push_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// `s` as a JSON string, or `null`.
pub fn string_or_null(s: Option<&str>) -> String {
    let mut out = String::new();
    match s {
        Some(s) => push_str(&mut out, s),
        None => out.push_str("null"),
    }
    out
}

/// The value as Rust prints it, or `null`. Only for whole numbers and finite floats.
pub fn number_or_null<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map_or_else(|| "null".into(), |v| v.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_json_is() {
        let v = parse(br#" {"a": [1, -2.5e1, true, null, "x\n\u00e9\ud83c\udfb5"], "b": {}} "#).unwrap();
        let want = Value::Obj(vec![
            ("a".into(), Value::Arr(vec![Value::Num(1.0), Value::Num(-25.0), Value::Bool(true), Value::Null, Value::Str("x\n\u{e9}\u{1f3b5}".into())])),
            ("b".into(), Value::Obj(vec![])),
        ]);
        assert_eq!(v, want);
    }

    #[test]
    fn refuses_the_rest() {
        for bad in [
            "", "{", "[1,]", "{\"a\":1,}", "{\"a\":1,\"a\":2}", "01", "1.", ".5", "+1", "1e", "1e999", "NaN", "tru", "\"a", "\"\\x\"", "\"\\ud800\"", "\"\\ud800\\u0041\"", "\"\\u12\"",
            "\"a\nb\"", "1 2", "{a:1}", "'a'", "[[[[[[[[[[1]]]]]]]]]]", "\"\\", "\"\\u\u{e9}\u{e9}\"",
        ] {
            assert!(parse(bad.as_bytes()).is_err(), "{bad}");
        }
        assert!(parse(b"\"\xff\"").is_err());
    }

    /// Every cut and every changed byte of a real request: an answer, never a panic.
    #[test]
    fn damaged_text_never_panics() {
        let good = r#"{"session_id":"s-1","items":[{"item_id":"e1","url":"http://1.2.3.4/x","title":"\u00e9\ud83c\udfb5 é"}],"n":-1.5e-3}"#;
        for i in 0..good.len() {
            let _ = parse(&good.as_bytes()[..i]);
            for b in [0u8, b'"', b'\\', b'{', b'9', 0xC3] {
                let mut t = good.as_bytes().to_vec();
                t[i] = b;
                let _ = parse(&t);
            }
        }
    }

    #[test]
    fn writes_strings_that_read_back() {
        let s = "a\"b\\c\n\u{1}\u{e9}\u{1f3b5}";
        assert_eq!(parse(string_or_null(Some(s)).as_bytes()).unwrap(), Value::Str(s.into()));
        assert_eq!(string_or_null(None), "null");
    }
}
