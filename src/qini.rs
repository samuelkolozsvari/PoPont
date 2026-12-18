//! Reads and writes the INI dialect of Qt's QSettings, which the C++ PoPont uses for .ppdb and preset files.
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Null,
    One(String),
    Many(Vec<String>),
}

#[derive(Default)]
pub struct Ini(pub BTreeMap<String, Val>);

impl Ini {
    pub fn str(&self, key: &str) -> Option<&str> {
        match self.0.get(key)? {
            Val::One(s) => Some(s),
            Val::Many(v) => v.first().map(String::as_str),
            Val::Null => None,
        }
    }
    pub fn int(&self, key: &str) -> Option<i32> {
        self.str(key)?.trim().parse().ok()
    }
    /// Qt writes a list of one exactly like plain text, so the caller decides what it expects.
    pub fn list(&self, key: &str) -> Vec<String> {
        match self.0.get(key) {
            Some(Val::Many(v)) => v.clone(),
            Some(Val::One(s)) => vec![s.clone()],
            _ => vec![],
        }
    }

    pub fn parse(text: &str) -> Ini {
        let mut ini = Ini::default();
        let mut section = String::new();
        for (line, eq) in lines(text) {
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.split(']').next()) {
                section = match name.to_lowercase().as_str() {
                    "general" => String::new(),
                    "%general" => "General/".into(),
                    _ => unescape_key(name) + "/",
                };
            } else if let Some(eq) = eq {
                ini.0.insert(section.clone() + &unescape_key(line[..eq].trim()), parse_value(&line[eq + 1..]));
            }
        }
        ini
    }
}

/// A newline only ends an entry outside quotes.
fn lines(s: &str) -> Vec<(&str, Option<usize>)> {
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        if b" \t\r\n".contains(&b[i]) {
            i += 1;
        } else if b[i] == b';' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else {
            let (start, mut quoted, mut eq) = (i, false, None);
            while i < b.len() {
                match b[i] {
                    b'\\' => i += 1,
                    b'"' => quoted = !quoted,
                    b'=' if eq.is_none() && !quoted => eq = Some(i - start),
                    b'\r' | b'\n' if !quoted => break,
                    _ => {}
                }
                i += 1;
            }
            i = i.min(b.len());
            out.push((&s[start..i], eq));
        }
    }
    out
}

fn unescape_key(k: &str) -> String {
    let c: Vec<char> = k.chars().collect();
    let hex = |from: usize, n: usize| {
        let s: String = c.get(from..from + n)?.iter().collect();
        char::from_u32(u32::from_str_radix(&s, 16).ok()?)
    };
    let (mut out, mut i) = (String::new(), 0);
    while i < c.len() {
        if c[i] == '%' {
            if c.get(i + 1) == Some(&'U') && let Some(ch) = hex(i + 2, 4) {
                out.push(ch);
                i += 6;
                continue;
            }
            if let Some(ch) = hex(i + 1, 2) {
                out.push(ch);
                i += 3;
                continue;
            }
        }
        out.push(if c[i] == '\\' { '/' } else { c[i] });
        i += 1;
    }
    out
}

fn parse_value(s: &str) -> Val {
    let c: Vec<char> = s.chars().collect();
    let blank = |i: usize| c.get(i).is_some_and(|c| *c == ' ' || *c == '\t');
    // UTF-16 units, because old files escape characters one unit at a time
    let (mut items, mut cur, mut keep) = (Vec::<Vec<u16>>::new(), Vec::<u16>::new(), 0);
    let (mut list, mut quoted, mut open, mut i) = (false, false, false, 0);
    let chop = |cur: &mut Vec<u16>, keep: usize| {
        while cur.len() > keep && matches!(cur.last(), Some(32 | 9)) {
            cur.pop();
        }
    };
    while blank(i) {
        i += 1;
    }
    while i < c.len() {
        match c[i] {
            '\\' => {
                i += 1;
                let Some(&e) = c.get(i) else { break };
                i += 1;
                let mut number = |radix: u32, first: u32, i: &mut usize| {
                    let mut v = first;
                    while let Some(d) = c.get(*i).and_then(|c| c.to_digit(radix)) {
                        v = (v * radix + d) & 0xffff;
                        *i += 1;
                    }
                    cur.push(v as u16);
                };
                match e {
                    'x' => number(16, 0, &mut i),
                    '0'..='7' => number(8, e as u32 - 48, &mut i),
                    'n' => cur.push(10),
                    'r' => cur.push(13),
                    't' => cur.push(9),
                    'a' => cur.push(7),
                    'b' => cur.push(8),
                    'f' => cur.push(12),
                    'v' => cur.push(11),
                    '"' | '?' | '\'' | '\\' => cur.push(e as u16),
                    _ => {}
                }
                keep = cur.len();
            }
            '"' => {
                i += 1;
                quoted = true;
                open = !open;
                while !open && blank(i) {
                    i += 1;
                }
            }
            ',' if !open => {
                if !quoted {
                    chop(&mut cur, keep);
                }
                items.push(std::mem::take(&mut cur));
                (list, quoted, keep) = (true, false, 0);
                i += 1;
                while blank(i) {
                    i += 1;
                }
            }
            ch => {
                cur.extend_from_slice(ch.encode_utf16(&mut [0; 2]));
                i += 1;
            }
        }
    }
    if !quoted {
        chop(&mut cur, keep);
    }
    items.push(cur);
    let mut items: Vec<String> = items.iter().map(|u| String::from_utf16_lossy(u)).collect();
    if list {
        return Val::Many(items.into_iter().map(|s| at(s).unwrap_or_default()).collect());
    }
    at(items.remove(0)).map_or(Val::Null, Val::One)
}

/// Qt marks typed values with a leading '@'.
fn at(s: String) -> Option<String> {
    if s == "@Invalid()" {
        return None;
    }
    if let Some(inner) = s.strip_prefix("@String(").and_then(|s| s.strip_suffix(')')) {
        return Some(inner.into());
    }
    Some(if s.starts_with("@@") { s[1..].into() } else { s })
}

fn escape(s: &str) -> String {
    let s = if s.starts_with('@') { format!("@{s}") } else { s.into() };
    let quote = s.contains([';', ',', '=']) || s.starts_with(' ') || s.ends_with(' ');
    let (mut out, mut after_hex) = (String::new(), false);
    for c in s.chars() {
        let hex = after_hex && c.is_ascii_hexdigit();
        after_hex = false;
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' || hex => {
                out.push_str(&format!("\\x{:x}", c as u32));
                after_hex = true;
            }
            c => out.push(c),
        }
    }
    if quote { format!("\"{out}\"") } else { out }
}

pub fn write_list(items: &[String]) -> String {
    if items.is_empty() { "@Invalid()".into() } else { items.iter().map(|s| escape(s)).collect::<Vec<_>>().join(", ") }
}

pub fn write_str(s: &str) -> String {
    escape(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The expected values were produced by Qt 6.11 itself.
    #[test]
    fn matches_qt() {
        let ini = Ini::parse(include_str!("../tests/qt.ini"));
        let want: serde_json::Map<String, serde_json::Value> = serde_json::from_str(include_str!("../tests/qt.json")).unwrap();
        assert_eq!(ini.0.len(), want.len());
        for (key, want) in want {
            let got = match &ini.0[&key] {
                Val::Null => serde_json::Value::Null,
                Val::One(s) if s.starts_with("@ByteArray") => continue, // PoPont never stores these
                Val::One(s) => s.clone().into(),
                Val::Many(v) => v.clone().into(),
            };
            assert_eq!(got, want, "{key}");
        }
    }

    #[test]
    fn writes_what_it_reads() {
        let list: Vec<String> = ["a", "", "b, c", "d\"q\"", "@at", " sp ", "l1\nl2", "ő\u{1}ff", "x=y;z", "\\n"].map(String::from).to_vec();
        assert_eq!(parse_value(&write_list(&list)), Val::Many(list));
        assert_eq!(parse_value(&write_list(&[])), Val::Null);
    }
}
