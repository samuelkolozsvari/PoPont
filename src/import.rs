//! Everything that comes in from other files: PoPont libraries, layouts, Bible XML, EasyWorship.
use crate::model::*;
use crate::qini::{Ini, write_list, write_str};
use crate::text::{find_book, header, paginate};
use encoding_rs::{Encoding, UTF_8, WINDOWS_1252};
use quick_xml::{Reader, events::Event};
use regex::Regex;
use rusqlite::{Connection, OpenFlags, types::ValueRef};
use std::collections::HashMap;
use std::path::Path;

pub type Result<T> = std::result::Result<T, String>;

pub struct Library {
    pub songs: Vec<Song>,
    pub bibles: Vec<Bible>,
    /// Entries the old app itself no longer showed. Reported, never imported behind the user's back.
    pub leftover_songs: usize,
}

// ---------------------------------------------------------------- PoPont .ppdb

pub fn library(text: &str) -> Result<Library> {
    let ini = Ini::parse(text);
    let size = |name: &str| ini.int(&format!("{name}/size"));
    let (Some(songs), Some(bibles)) = (size("CachedLyricsData").or(size("BibleLibrary").map(|_| 0)), size("BibleLibrary").or(size("CachedLyricsData").map(|_| 0))) else {
        return Err("This is not a PoPont library.".into());
    };
    let mut lib = Library { songs: vec![], bibles: vec![], leftover_songs: 0 };
    for n in 1.. {
        let key = |f: &str| format!("CachedLyricsData/{n}/{f}");
        let Some(title) = ini.str(&key("Title")) else { break };
        if n > songs {
            lib.leftover_songs += 1;
            continue;
        }
        let blocks = if ini.0.contains_key(&key("Tags")) {
            ini.list(&key("Tags")).into_iter().zip(ini.list(&key("Texts"))).map(|(tag, text)| repair(&tag, text)).collect()
        } else {
            ini.list(&key("Slides")).into_iter().enumerate().map(|(i, text)| Block { tag: format!("v{}", i + 1), text }).collect()
        };
        lib.songs.push(Song { title: title.trim().into(), order: ini.str(&key("VerseOrder")).unwrap_or("").into(), blocks });
    }
    for n in 1..=bibles {
        let key = |f: &str| format!("BibleLibrary/{n}/{f}");
        let Some(id) = ini.str(&key("ID")).filter(|id| !id.to_lowercase().contains("mock")) else { continue };
        let mut bible = Bible { id: id.into(), names: ini.list(&key("BookNames")), custom: vec![String::new(); 66], verses: vec![] };
        bible.names.resize(66, String::new());
        for (i, name) in bible.names.iter_mut().enumerate() {
            // Some old files call John "3 John"; a name that belongs to another book is dropped.
            if BOOKS.iter().position(|b| b == name).is_some_and(|b| b != i) {
                name.clear();
            }
        }
        for (std, custom) in ini.list(&key("CustKeys")).iter().zip(ini.list(&key("CustVals"))) {
            if let Some(i) = BOOKS.iter().position(|b| b == std) {
                bible.custom[i] = custom;
            }
        }
        let prefix = key("Verses/");
        for name in ini.0.range(prefix.clone()..).map(|(k, _)| k).take_while(|k| k.starts_with(&prefix)) {
            let Some((b, c)) = name[prefix.len()..].split_once('_').and_then(|(b, c)| Some((b.parse::<u8>().ok()?, c.parse().ok()?))) else { continue };
            let verses = ini.list(name).into_iter().enumerate().filter(|(_, t)| !t.is_empty());
            if b < 66 {
                bible.verses.extend(verses.map(|(v, t)| ((b, c, v as u16 + 1), t)));
            }
        }
        lib.bibles.push(bible);
    }
    Ok(lib)
}

/// Undoes the damage the C++ editor did to tags: "pre-c1", and "c\na1" where the letter belongs to the lyric.
fn repair(tag: &str, text: String) -> Block {
    let tag = tag.trim().to_lowercase();
    if let Some((kind, rest)) = tag.split_once('\n') {
        let eaten: String = rest.chars().filter(|c| c.is_alphabetic()).flat_map(char::to_uppercase).collect();
        return Block { tag: header(&format!("{kind}1")).unwrap_or_else(|| kind.into()), text: eaten + &text };
    }
    Block { tag: tag.strip_prefix("pre-c").map(|n| format!("p{n}")).unwrap_or(tag), text }
}

pub fn write_library(songs: &[Song], bibles: &[Bible]) -> String {
    let mut out = String::from("[BibleLibrary]\n");
    for (n, b) in bibles.iter().enumerate().map(|(i, b)| (i + 1, b)) {
        let custom: Vec<usize> = (0..66).filter(|&i| b.custom.get(i).is_some_and(|c| !c.is_empty())).collect();
        out += &format!("{n}\\ID={}\n{n}\\BookNames={}\n", write_str(&b.id), write_list(&b.names));
        out += &format!("{n}\\CustKeys={}\n", write_list(&custom.iter().map(|&i| BOOKS[i].to_string()).collect::<Vec<_>>()));
        out += &format!("{n}\\CustVals={}\n", write_list(&custom.iter().map(|&i| b.custom[i].clone()).collect::<Vec<_>>()));
        let mut chapters: std::collections::BTreeMap<(u8, u16), Vec<String>> = Default::default();
        for ((book, chapter, verse), text) in &b.verses {
            let list = chapters.entry((*book, *chapter)).or_default();
            list.resize((*verse as usize).max(list.len()), String::new()); // the old format numbers verses by position
            list[*verse as usize - 1] = text.clone();
        }
        for ((book, chapter), list) in chapters {
            out += &format!("{n}\\Verses\\{book}_{chapter}={}\n", write_list(&list));
        }
    }
    out += &format!("size={}\n\n[CachedLyricsData]\n", bibles.len());
    for (n, s) in songs.iter().enumerate().map(|(i, s)| (i + 1, s)) {
        let col = |f: fn(&Block) -> &String| write_list(&s.blocks.iter().map(|b| f(b).clone()).collect::<Vec<_>>());
        out += &format!("{n}\\Title={}\n{n}\\VerseOrder={}\n", write_str(&s.title), write_str(&s.order));
        out += &format!("{n}\\Tags={}\n{n}\\Texts={}\n", col(|b| &b.tag), col(|b| &b.text));
    }
    out + &format!("size={}\n", songs.len())
}

// ---------------------------------------------------------------- layouts (the old "presets")

const PREFIX: [&str; 7] = ["P1", "P2", "P3", "P5", "P4", "P7", "P6"];

/// `screens` are the connected monitors in order: the old file only stores a screen number.
pub fn layout(text: &str, screens: &[Target]) -> Result<Vec<Output>> {
    let ini = Ini::parse(text);
    let size = ini.int("Displays/size").unwrap_or(0);
    let mut out = vec![];
    for n in 1..=size {
        let key = |f: &str| format!("Displays/{n}/{f}");
        if !PREFIX.iter().any(|p| ini.0.contains_key(&key(&format!("{p}_W")))) {
            continue;
        }
        let mut o = Output::new(n as u32, ini.str(&key("Name")).unwrap_or("Output"));
        let screen = ini.int(&key("Screen")).unwrap_or(0);
        (o.w, o.h, o.target) = match (n, screen) {
            (1, _) => (288, 162, Target::Off),
            (_, ..=0) => (800, 450, Target::Window),
            (_, s) => match screens.get(s as usize - 1) {
                Some(t @ Target::Monitor { w, h, .. }) => (*w, *h, t.clone()),
                _ => (1920, 1080, Target::Off),
            },
        };
        if n == 1 {
            o.name = "Operator preview".into();
        }
        let rgb = |f, d| ini.int(&key(f)).unwrap_or(d).clamp(0, 255);
        o.bg = format!("#{:02x}{:02x}{:02x}", rgb("ChromaR", 0), rgb("ChromaG", 71), rgb("ChromaB", 187));
        for (p, l) in PREFIX.iter().zip(&mut o.layers) {
            let get = |f: &str| ini.str(&key(&format!("{p}_{f}")));
            let int = |f: &str, d: i32| get(f).and_then(|v| v.trim().parse().ok()).unwrap_or(d);
            let yes = |f: &str, d: bool| get(f).map_or(d, |v| v == "true" || v == "1");
            if get("W").is_none() {
                continue;
            }
            let align = int("Align", 132);
            // "Drop shadow" in the old app only ever drew an outline, so it becomes an outline here.
            let stroke = if yes("SEnab", false) { int("SSpread", 0) } else { 0 };
            *l = Layer {
                visible: yes("Vis", l.visible),
                seconds: yes("ShowSecs", true),
                bible: get("Bible").filter(|b| *b != "None").unwrap_or("").into(),
                font: get("Font").filter(|f| !f.is_empty()).unwrap_or("Arial").into(),
                size: int("Size", 24).max(1),
                weight: match int("Weight", if yes("Bold", false) { 75 } else { 50 }) {
                    ..=25 => 100,
                    26..=50 => 400,
                    51..=63 => 500,
                    64..=75 => 700,
                    76..=99 => 900,
                    w => w.min(900),
                },
                h_align: match align & 0x1f { a if a & 2 != 0 => "right", a if a & 4 != 0 => "center", a if a & 8 != 0 => "justify", _ => "left" }.into(),
                v_align: match align { a if a & 64 != 0 => "bottom", a if a & 128 != 0 => "middle", _ => "top" }.into(),
                caps: yes("AllCaps", false),
                compact: yes("Compact", false),
                color: get("Color").unwrap_or("#ffffff").to_lowercase(),
                stroke,
                shadow: false,
                blur: int("SBlur", 10),
                opacity: int("SOpac", 220).clamp(0, 255),
                dx: int("SOffX", 3),
                dy: int("SOffY", 3),
                x: int("X", 0),
                y: int("Y", 0),
                w: int("W", 100).max(10),
                h: int("H", 100).max(10),
                ..Layer::default()
            };
        }
        out.push(o);
    }
    if out.is_empty() { Err("This file contains no PoPont layout.".into()) } else { Ok(out) }
}

// ---------------------------------------------------------------- Bible XML

fn decode_xml(bytes: &[u8]) -> String {
    static ENC: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| Regex::new(r#"encoding=["']([^"']+)"#).unwrap());
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(200)]).into_owned();
    let enc = ENC.captures(&head).and_then(|c| Encoding::for_label(c[1].as_bytes())).unwrap_or(UTF_8);
    enc.decode(bytes).0.into_owned()
}

pub fn bible_xml(id: &str, bytes: &[u8]) -> Result<Bible> {
    let text = decode_xml(bytes);
    let mut reader = Reader::from_str(&text);
    let mut bible = Bible { id: id.into(), names: vec![String::new(); 66], custom: vec![String::new(); 66], verses: vec![] };
    let (mut book, mut order, mut chapter, mut verse) = (None::<usize>, 0, 0u16, 0u16);
    let (mut in_verse, mut in_note, mut buf) = (false, 0, String::new());
    loop {
        match reader.read_event().map_err(|e| format!("The XML file is damaged near position {}: {e}", reader.buffer_position()))? {
            Event::Eof => break,
            Event::Start(e) => {
                let tag = e.local_name().as_ref().to_lowercase();
                let attrs: HashMap<String, String> = e
                    .attributes()
                    .flatten()
                    .map(|a| (a.key.local_name().as_ref().to_lowercase(), unescape(&a.value).trim().to_string()))
                    .collect();
                let attr = |names: &[&str]| names.iter().find_map(|n| attrs.get(*n)).filter(|v| !v.is_empty());
                let num = |names: &[&str]| names.iter().filter_map(|n| attrs.get(*n)).find_map(|v| v.parse::<u16>().ok());
                if in_verse {
                    if in_note > 0 || tag == "note" {
                        in_note += 1;
                    }
                } else if tag == "b" || tag.contains("book") {
                    let name = attr(&["bname", "name", "n"]).filter(|n| n.parse::<u16>().is_err()).cloned().unwrap_or_default();
                    let by_number = num(&["bnumber", "number", "num", "n"]).filter(|n| *n > 0).map(|n| n as usize - 1);
                    let i = by_number.or_else(|| find_book(&name, &[])).unwrap_or(order);
                    (book, order, chapter) = ((i < 66).then_some(i), i + 1, 0);
                    if i < 66 {
                        bible.names[i] = name;
                    }
                } else if tag == "c" || tag == "ch" || tag.contains("chapter") {
                    (chapter, verse) = (num(&["cnumber", "number", "num", "n", "id"]).unwrap_or(chapter + 1), 0);
                } else if tag == "v" || tag == "vers" || tag.contains("verse") {
                    verse = num(&["vnumber", "number", "num", "n", "id"]).unwrap_or(verse + 1);
                    (in_verse, in_note) = (true, 0);
                    buf.clear();
                }
            }
            Event::End(e) if in_verse => {
                let tag = e.local_name().as_ref().to_lowercase();
                if in_note > 0 {
                    in_note -= 1;
                } else if tag == "v" || tag == "vers" || tag.contains("verse") {
                    in_verse = false;
                    let text = buf.split_whitespace().collect::<Vec<_>>().join(" ");
                    if let Some(b) = book && chapter > 0 && verse > 0 && !text.is_empty() {
                        bible.verses.push(((b as u8, chapter, verse), text));
                    }
                }
            }
            Event::Empty(e) if in_verse && e.local_name().as_ref().eq_ignore_ascii_case("br") => buf.push(' '),
            Event::Text(t) if in_verse && in_note == 0 => buf += &t,
            Event::CData(t) if in_verse && in_note == 0 => buf += &t,
            Event::GeneralRef(r) if in_verse && in_note == 0 => buf += &unescape(&format!("&{};", &*r)),
            _ => {}
        }
    }
    if bible.verses.is_empty() {
        return Err("No verses found. Use a Zefania XML file or a simple book/chapter/verse XML file.".into());
    }
    Ok(bible)
}

fn unescape(s: &str) -> String {
    quick_xml::escape::unescape(s).map(|c| c.into_owned()).unwrap_or_else(|_| s.into())
}

// ---------------------------------------------------------------- EasyWorship 7

/// Returns the songs and the number of entries without usable lyrics.
pub fn easyworship(picked: &Path) -> Result<(Vec<Song>, usize)> {
    let dir = picked.parent().ok_or("No folder")?;
    let (songs, words) = (dir.join("Songs.db"), dir.join("SongWords.db"));
    if !songs.exists() || !words.exists() {
        return Err("EasyWorship keeps titles in Songs.db and lyrics in SongWords.db. Put both files in the same folder.".into());
    }
    let not_ew = |e: rusqlite::Error| format!("This is not an EasyWorship 7 database: {e}");
    let db = Connection::open_with_flags(&songs, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(not_ew)?;
    db.execute("ATTACH DATABASE ?1 AS w", [words.to_string_lossy()]).map_err(not_ew)?;
    let mut q = db.prepare("SELECT song.title, w.word.words FROM song JOIN w.word ON song.rowid = w.word.song_id").map_err(not_ew)?;
    let mut rows = q.query([]).map_err(not_ew)?;
    let (mut out, mut failed) = (vec![], 0);
    let text = |v: ValueRef| match v {
        ValueRef::Text(b) | ValueRef::Blob(b) => String::from_utf8_lossy(b).into_owned(),
        _ => String::new(),
    };
    while let Some(r) = rows.next().map_err(not_ew)? {
        let title = text(r.get_ref(0).map_err(not_ew)?).trim().to_string();
        let blocks = paginate(&lyrics_text(&text(r.get_ref(1).map_err(not_ew)?)));
        if title.is_empty() || blocks.is_empty() {
            failed += 1;
        } else {
            out.push(Song { title, order: String::new(), blocks });
        }
    }
    Ok((out, failed))
}

fn lyrics_text(raw: &str) -> String {
    static BREAK: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| Regex::new(r"(?i)<br\s*/?>").unwrap());
    static TAG: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| Regex::new(r"</?[a-zA-Z][^>]*>").unwrap());
    let raw = raw.trim_matches(['\0', ' ', '\r', '\n']);
    let s = if raw.starts_with("{\\rtf") { rtf(raw) } else { raw.replace("\r\n", "\n") };
    let s = BREAK.replace_all(&s, "\n").replace("</p>", "\n\n");
    TAG.replace_all(&s, "").chars().filter(|c| *c == '\n' || *c == '\t' || !c.is_control()).collect()
}

/// RTF to plain text. Letters like ő are stored as bytes whose meaning depends on the font's code page.
fn rtf(s: &str) -> String {
    static FONT: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| Regex::new(r"\\f(\d+)[^;{}]*?\\fcharset(\d+)").unwrap());
    static PAGE: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| Regex::new(r"\\ansicpg(\d+)").unwrap());
    let page = |n: &str| Encoding::for_label(format!("windows-{n}").as_bytes());
    let default = PAGE.captures(s).and_then(|c| page(&c[1])).unwrap_or(WINDOWS_1252);
    let fonts: HashMap<i32, &'static Encoding> = FONT
        .captures_iter(s)
        .filter_map(|c| {
            let code = match &c[2] { "238" => "1250", "204" => "1251", "161" => "1253", "162" => "1254", "186" => "1257", _ => return None };
            Some((c[1].parse().ok()?, page(code)?))
        })
        .collect();

    #[derive(Clone, Copy)]
    struct State { hidden: bool, enc: &'static Encoding, uc: i32 }
    let c: Vec<char> = s.chars().collect();
    let mut state = State { hidden: false, enc: default, uc: 1 };
    let (mut stack, mut out, mut i, mut skip) = (vec![], Vec::<u16>::new(), 0, 0);
    let push = |out: &mut Vec<u16>, state: &State, text: &str| if !state.hidden { out.extend(text.encode_utf16()) };
    while i < c.len() {
        match c[i] {
            '{' => stack.push(state),
            '}' => state = stack.pop().unwrap_or(state),
            '\r' | '\n' => {}
            '\\' => {
                i += 1;
                match c.get(i) {
                    Some('\'') => {
                        let hex: String = c.iter().skip(i + 1).take(2).collect();
                        i += 2;
                        if skip > 0 {
                            skip -= 1;
                        } else if let Ok(b) = u8::from_str_radix(&hex, 16) {
                            push(&mut out, &state, &state.enc.decode_without_bom_handling(&[b]).0);
                        }
                    }
                    Some('*') => state.hidden = true,
                    Some('~') => push(&mut out, &state, " "),
                    Some('_') => push(&mut out, &state, "-"),
                    Some(ch @ ('\\' | '{' | '}')) => push(&mut out, &state, &ch.to_string()),
                    Some(ch) if ch.is_ascii_alphabetic() => {
                        let end = |from: usize, f: fn(&char) -> bool| from + c[from..].iter().take_while(|c| f(c)).count();
                        let e = end(i, char::is_ascii_alphabetic);
                        let word: String = c[i..e].iter().collect();
                        let e2 = end(e + usize::from(c.get(e) == Some(&'-')), char::is_ascii_digit);
                        let arg: Option<i32> = c[e..e2].iter().collect::<String>().parse().ok();
                        i = if arg.is_some() { e2 } else { e };
                        if c.get(i) != Some(&' ') {
                            i -= 1;
                        }
                        match word.as_str() {
                            "par" | "line" => push(&mut out, &state, "\n"),
                            "page" | "sect" => push(&mut out, &state, "\n\n"),
                            "tab" => push(&mut out, &state, " "),
                            "lquote" | "rquote" => push(&mut out, &state, "'"),
                            "ldblquote" | "rdblquote" => push(&mut out, &state, "\""),
                            "endash" | "emdash" => push(&mut out, &state, "–"),
                            "f" => state.enc = arg.and_then(|n| fonts.get(&n).copied()).unwrap_or(default),
                            "uc" => state.uc = arg.unwrap_or(1),
                            "u" => {
                                if !state.hidden {
                                    out.push(arg.unwrap_or(0) as u16);
                                }
                                skip = state.uc;
                            }
                            "fonttbl" | "colortbl" | "stylesheet" | "info" | "pict" | "header" | "footer" => state.hidden = true,
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
            _ if skip > 0 => skip -= 1,
            ch => push(&mut out, &state, &ch.to_string()),
        }
        i += 1;
    }
    String::from_utf16_lossy(&out)
}

#[cfg(test)]
mod tests {
    use super::*;
    const HEAD: &str = r"{\rtf1\ansi\ansicpg1250\deff0{\fonttbl{\f0\fnil Arial;}}{\colortbl;\red0\green0\blue0;}\viewkind4\uc1\pard\cf1\f0\fs40 ";

    #[test]
    fn easyworship_rtf() {
        let t = |s: &str| lyrics_text(&format!("{HEAD}{s}}}"));
        assert_eq!(t(r"H\'e1l\'e1s, \'f5szinte \'fb\par\'d5 \'db"), "Hálás, őszinte ű\nŐ Ű");
        assert_eq!(t(r"\u337?s\u369\'fb \u-10179?\u-8704?"), "őső 😀".replace("őső", "ősű"));
        assert_eq!(t(r"Jesus\b0  lives\tab now"), "Jesus lives now");
        assert_eq!(t(r"a\\b \{c\}"), "a\\b {c}");
        // cp1252 document, but the font itself is Central European
        let s = r"{\rtf1\ansi\ansicpg1252{\fonttbl{\f0\fnil\fcharset238 Arial;}{\f1\fnil\fcharset0 Arial;}}\f0 \'f5\f1 \'f5}";
        assert_eq!(lyrics_text(s), "őõ");
        assert_eq!(lyrics_text("egy<br>kettő</p>3 < 4"), "egy\nkettő\n\n3 < 4");
    }

    #[test]
    fn library_round_trip() {
        let b = |tag: &str, text: &str| Block { tag: tag.into(), text: text.into() };
        let songs = vec![
            Song { title: "#Őrizz, \"Uram\"".into(), order: "v1 c1".into(), blocks: vec![b("v1", "a, b\nc"), b("c1", "=;@x")] },
            Song { title: "egy".into(), order: "".into(), blocks: vec![b("v1", "csak egy")] },
        ];
        let mut bible = Bible { id: "Károli".into(), names: BOOKS.map(String::from).to_vec(), custom: vec![String::new(); 66], verses: vec![] };
        bible.custom[42] = "János".into();
        bible.verses = vec![((42, 3, 16), "Mert úgy, \"szerette\"".into()), ((42, 3, 18), "x".into())]; // verse 17 is missing on purpose
        let lib = library(&write_library(&songs, &[bible.clone()])).unwrap();
        assert_eq!((lib.songs, lib.bibles, lib.leftover_songs), (songs, vec![bible], 0));
    }

    #[test]
    fn library_repairs_and_leftovers() {
        let lib = library("[CachedLyricsData]\n1\\Title=A\n1\\Tags=pre-c1, \"c\\na1\"\n1\\Texts=x, mazing\n2\\Title=B\n2\\Slides=q\nsize=1\n").unwrap();
        assert_eq!(lib.songs[0].blocks, [Block { tag: "p1".into(), text: "x".into() }, Block { tag: "c1".into(), text: "Amazing".into() }]);
        assert_eq!((lib.songs.len(), lib.leftover_songs), (1, 1));
        let lib = library("[BibleLibrary]\n1\\ID=B\n1\\BookNames=1 Mózes, Leviticus, Leviticus\nsize=1\n").unwrap();
        assert_eq!(lib.bibles[0].names[..3], ["1 Mózes", "", "Leviticus"]);
        assert!(library("just some text\nnot a library").is_err());
    }

    #[test]
    fn bible_files() {
        let xml = r#"<XMLBIBLE><BIBLEBOOK bnumber="40" bname="Máté"><CHAPTER cnumber="17">
            <VERS vnumber="20">húsz <STYLE css="i">dőlt</STYLE> &amp; vége<NOTE>jegyzet</NOTE></VERS><VERS vnumber="22">x</VERS></CHAPTER></BIBLEBOOK></XMLBIBLE>"#;
        let b = bible_xml("t", xml.as_bytes()).unwrap();
        assert_eq!(b.verses, [((39, 17, 20), "húsz dőlt & vége".into()), ((39, 17, 22), "x".into())]);
        assert_eq!(b.names[39], "Máté");
        let b = bible_xml("t", br#"<bible><b n="John"><c n="3"><v n="16">a</v><v>b</v></c></b></bible>"#).unwrap();
        assert_eq!(b.verses, [((42, 3, 16), "a".into()), ((42, 3, 17), "b".into())]);
        assert!(bible_xml("t", b"plain text").is_err());
    }

    #[test]
    fn layouts() {
        let ini = "[Displays]\n1\\Name=Slot 0\n1\\P1_W=268\n2\\Name=STAGE\n2\\Screen=1\n2\\ChromaB=0\n2\\P4_W=700\n2\\P4_Align=66\n2\\P4_Weight=75\n2\\P4_SEnab=true\n2\\P4_SSpread=3\nsize=2\n";
        let screen = Target::Monitor { name: "Hall".into(), x: 0, y: 0, w: 1280, h: 720 };
        let out = layout(ini, std::slice::from_ref(&screen)).unwrap();
        let l = &out[1].layers[LYRICS];
        assert_eq!((out[1].w, &out[1].target, out[1].bg.as_str()), (1280, &screen, "#004700"));
        assert_eq!((l.w, l.weight, l.stroke, l.h_align.as_str(), l.v_align.as_str()), (700, 700, 3, "right", "bottom"));
        assert!(layout("[General]\nfoo=bar\n[Displays]\nsize=1\n1\\Name=Weird\n", &[]).is_err());
    }
}
