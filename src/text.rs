//! Accent-free search, fuzzy matching, and the one place where song headers are read and written.
use crate::model::{ALIASES, BOOKS, Block, Song};
use regex::Regex;
use std::sync::LazyLock;

pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        out.push(match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'ă' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'ő' | 'õ' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'ű' => 'u',
            'ș' | 'ş' => 's',
            'ț' | 'ţ' => 't',
            '\u{300}'..='\u{36f}' => continue,
            c if c.is_whitespace() => ' ',
            c => c,
        });
    }
    out.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Edit distance where swapping two neighbouring letters counts as one mistake.
pub fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + cost);
            }
        }
    }
    d[a.len()][b.len()]
}

fn typos_allowed(word: &str) -> usize {
    match word.chars().count() {
        0..=4 => 0,
        5..=7 => 1,
        _ => 2,
    }
}

/// Every query word must start some target word, give or take a typo. Both sides already folded.
fn fuzzy(target: &str, query: &str) -> bool {
    query.split(' ').all(|q| {
        target.split(' ').any(|t| {
            let head: String = t.chars().take(q.chars().count()).collect();
            t.starts_with(q) || distance(q, &head) <= typos_allowed(q)
        })
    })
}

/// 0 exact, 1 prefix, 2 contains, 3 typo, 4 only in the lyrics.
pub fn song_rank(song: &Song, query: &str) -> Option<u8> {
    let title = fold(&song.title);
    if title == query {
        Some(0)
    } else if title.starts_with(query) {
        Some(1)
    } else if title.contains(query) {
        Some(2)
    } else if fuzzy(&title, query) {
        Some(3)
    } else {
        song.blocks.iter().any(|b| fold(&b.text).contains(query)).then_some(4)
    }
}

/// "1. Kor", "1kor" and "1 Kor" are the same book.
fn book_key(s: &str) -> String {
    fold(s).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Finds a book by display name, English name, Hungarian name or abbreviation.
/// A typo is only forgiven in names of five letters or more, so "Jn" can never become Job.
pub fn find_book(query: &str, names: &[String]) -> Option<usize> {
    let q = book_key(query);
    if q.is_empty() {
        return None;
    }
    let keys: Vec<Vec<String>> = (0..66)
        .map(|i| {
            let mut k: Vec<String> = names.get(i).into_iter().map(|n| book_key(n)).collect();
            k.push(book_key(BOOKS[i]));
            k.extend(ALIASES[i].split('|').map(book_key));
            k.retain(|k| !k.is_empty());
            k
        })
        .collect();
    let first = |test: &dyn Fn(&str) -> bool| keys.iter().position(|k| k.iter().any(|k| test(k)));
    first(&|k| k == q).or_else(|| first(&|k| k.starts_with(&q))).or_else(|| {
        let best = |k: &Vec<String>| {
            // A typo must not turn "2 Peter" into "1 Peter".
            let same_number = |n: &&String| n.chars().next().filter(char::is_ascii_digit) == q.chars().next().filter(char::is_ascii_digit);
            k.iter().filter(same_number).map(|n| distance(n, &q)).min().unwrap_or(99)
        };
        let i = (0..66).min_by_key(|&i| best(&keys[i]))?;
        (best(&keys[i]) <= typos_allowed(&q)).then_some(i)
    })
}

/// "Jn 3:16", "1 Kor 13", "Zsolt 23,4" -> (book text, chapter, verse)
pub fn parse_reference(s: &str) -> Option<(String, u16, Option<u16>)> {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^\s*((?:\d\s*\.?\s*)?\p{L}[^\d]*?)\s*(\d+)(?:\s*[:,.]\s*|\s+|$)(\d+)?(?:\s*[-–]\s*\d*)?\s*$").unwrap());
    let c = RE.captures(s)?;
    Some((c[1].to_string(), c[2].parse().ok()?, c.get(3).and_then(|v| v.as_str().parse().ok())))
}

const NAMES: &str = r"pre-?\s?chorus|chorus|refr[eé]n|verse|vers|bridge|ending|instrumental";

fn letter(name: &str) -> char {
    match fold(name).as_str() {
        n if n.starts_with("pre") => 'p',
        n if n.starts_with('c') || n.starts_with('r') => 'c',
        n if n.starts_with('b') => 'b',
        n if n.starts_with('e') => 'e',
        n if n.starts_with('i') => 'i',
        _ => 'v',
    }
}

/// Reads a line that is nothing but a header ("Verse 2", "CHORUS", "[Intro]", "v1a") and returns its tag.
/// A lyric that merely starts with such a word is not a header.
pub fn header(line: &str) -> Option<String> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(r"(?i)^\W*?(?:({NAMES})(?:\s*(\d+)\s*([a-z])?|\s+([a-z]))?|([vcbpei])\s?(\d+)([a-z])?)\W*$")).unwrap()
    });
    let line = line.trim();
    if let Some(c) = RE.captures(line) {
        let get = |i: usize| c.get(i).map(|m| m.as_str().to_lowercase());
        let kind = get(1).map(|n| letter(&n)).or_else(|| get(5)?.chars().next())?;
        let num = get(2).or(get(6)).unwrap_or("1".into());
        let suffix = get(3).or(get(4)).or(get(7)).unwrap_or_default();
        return Some(format!("{kind}{num}{suffix}"));
    }
    let custom = line.strip_prefix('[')?.strip_suffix(']')?.trim().to_lowercase();
    (!custom.is_empty()).then_some(custom)
}

/// "v1a" -> "Verse 1a"
pub fn label(tag: &str) -> String {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([vcbpei])(\d+)([a-z]*)$").unwrap());
    let Some(c) = RE.captures(tag) else {
        let mut c = tag.chars();
        return c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default();
    };
    let name = match &c[1] {
        "v" => "Verse",
        "c" => "Chorus",
        "b" => "Bridge",
        "p" => "Pre-Chorus",
        "i" => "Instrumental",
        _ => "Ending",
    };
    format!("{name} {}{}", &c[2], &c[3])
}

pub fn to_editor(blocks: &[Block]) -> String {
    let head = |tag: &str| {
        let l = label(tag);
        if header(&l).as_deref() == Some(tag) { l } else { format!("[{tag}]") }
    };
    blocks.iter().map(|b| format!("{}\n{}", head(&b.tag), b.text)).collect::<Vec<_>>().join("\n\n")
}

pub fn from_editor(text: &str) -> Vec<Block> {
    static BLANK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n\s*\n").unwrap());
    static INLINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"(?i)^((?:{NAMES})\s*\d*\s*[a-z]?)\s*:[ \t]*(\S.*)$")).unwrap());
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut parts: Vec<(Option<String>, String)> = vec![];
    let mut waiting = None; // a header followed by a blank line belongs to the next block
    for chunk in BLANK.split(&text) {
        let chunk = chunk.trim();
        if chunk.is_empty() {
            continue;
        }
        let (first, rest) = chunk.split_once('\n').unwrap_or((chunk, ""));
        let (tag, body) = if let Some(tag) = header(first) {
            (Some(tag), rest.trim().to_string())
        } else if let Some((tag, c)) = INLINE.captures(first).and_then(|c| Some((header(&c[1])?, c))) {
            (Some(tag), format!("{}\n{rest}", &c[2]).trim().to_string())
        } else {
            (None, chunk.to_string())
        };
        let instrumental = tag.as_ref().is_some_and(|t| Block { tag: t.clone(), text: String::new() }.instrumental());
        if body.is_empty() && !instrumental {
            waiting = tag;
        } else {
            parts.push((tag.or(waiting.take()), body));
            waiting = None;
        }
    }
    let used: Vec<String> = parts.iter().filter_map(|p| p.0.clone()).collect();
    let mut free = (1..).map(|n| format!("v{n}")).filter(|t| !used.contains(t));
    parts.into_iter().map(|(tag, text)| Block { tag: tag.unwrap_or_else(|| free.next().unwrap()), text }).collect()
}

/// The blocks in play order. A token "v1" also plays "v1a", "v1b" when there is no plain "v1".
pub fn slides(song: &Song) -> Vec<Block> {
    let mut out = vec![];
    for token in song.order.to_lowercase().split_whitespace() {
        let exact: Vec<_> = song.blocks.iter().filter(|b| b.tag == token).collect();
        if exact.is_empty() {
            let part = |b: &&Block| b.tag.strip_prefix(token).is_some_and(|r| !r.is_empty() && r.chars().all(char::is_alphabetic));
            out.extend(song.blocks.iter().filter(part).cloned());
        } else {
            out.extend(exact.into_iter().cloned());
        }
    }
    if out.is_empty() { song.blocks.clone() } else { out }
}

/// EasyWorship lyrics: slides of two lines, a new slide at every blank line or header.
pub fn paginate(text: &str) -> Vec<Block> {
    let (mut out, mut tag, mut lines) = (vec![], "v1".to_string(), Vec::<&str>::new());
    for line in text.lines().map(|l| l.trim_matches(|c: char| c.is_whitespace() || c == '\u{a0}')).chain([""]) {
        let head = header(line);
        if (line.is_empty() || head.is_some()) && !lines.is_empty() {
            out.push(Block { tag: tag.clone(), text: std::mem::take(&mut lines).join("\n") });
        }
        if let Some(h) = head {
            let part = Block { tag: h, text: String::new() };
            // What follows it in an imported song may be sung, so it does not become a comment.
            if part.instrumental() { out.push(part) } else { tag = part.tag }
        } else if !line.is_empty() {
            lines.push(line);
            if lines.len() == 2 {
                out.push(Block { tag: tag.clone(), text: std::mem::take(&mut lines).join("\n") });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn b(tag: &str, text: &str) -> Block {
        Block { tag: tag.into(), text: text.into() }
    }

    #[test]
    fn headers_never_eat_lyrics() {
        // B-01, B-02 and B-03 of the C++ audit
        assert_eq!(from_editor("Chorus\nAmazing grace"), [b("c1", "Amazing grace")]);
        for lyric in ["Versek szólnak", "Bridge over the water", "Refrénje szép", "Verset mondok", "Be", "Ez", "El"] {
            assert_eq!(header(lyric), None, "{lyric}");
            assert_eq!(from_editor(lyric), [b("v1", lyric)]);
        }
        assert_eq!(from_editor("Pre-Chorus 2\nJöjj"), [b("p2", "Jöjj")]);
        assert_eq!(from_editor("Verse 1\n\nIsten"), [b("v1", "Isten")]);
        assert_eq!(from_editor("CHORUS: Isten\njó"), [b("c1", "Isten\njó")]);
    }

    #[test]
    fn editing_without_changes_changes_nothing() {
        let blocks: Vec<Block> =
            ["v1", "v1a", "c1", "c2b", "b1", "p1", "e1", "v12", "intro", "key change 2"].map(|t| b(t, "Őrizz, Uram\nBridge over")).to_vec();
        assert_eq!(from_editor(&to_editor(&blocks)), blocks);
    }

    #[test]
    fn untagged_blocks_get_free_verse_numbers() {
        assert_eq!(from_editor("egy\n \nVerse 1\nkettő\n\nhárom"), [b("v2", "egy"), b("v1", "kettő"), b("v3", "három")]);
    }

    #[test]
    fn instrumental_parts() {
        let text = "Verse 1\nIsten\n\nInstrumental 1\n\nInstrumental: 4 ütem\ngitár\n\n[Instrumental]\n\nutána";
        let blocks = [b("v1", "Isten"), b("i1", ""), b("i1", "4 ütem\ngitár"), b("i1", ""), b("v2", "utána")];
        assert_eq!(from_editor(text), blocks);
        assert_eq!(from_editor(&to_editor(&blocks)), blocks);
        assert_eq!(label("i2"), "Instrumental 2");
        assert_eq!(from_editor("Instrumental zene szól"), [b("v1", "Instrumental zene szól")]);
        assert_eq!(paginate("Verse 2\na\nInstrumental\nb"), [b("v2", "a"), b("i1", ""), b("v2", "b")]);
        for (tag, is) in [("i1", true), ("i2a", true), ("intro", false), ("v1", false), ("i", false)] {
            assert_eq!(b(tag, "").instrumental(), is, "{tag}");
        }
    }

    #[test]
    fn play_order() {
        let mut s = Song { title: "x".into(), order: "c1 V1 c1 v9".into(), blocks: vec![b("v1a", "A"), b("v1b", "B"), b("c1", "C")] };
        let texts = |s: &Song| slides(s).iter().map(|b| b.text.clone()).collect::<String>();
        assert_eq!(texts(&s), "CABC");
        s.order = "v9".into();
        assert_eq!(texts(&s), "ABC");
    }

    #[test]
    fn hungarian_references_find_the_right_book() {
        // B-04: the C++ app showed Job for "Jn" and Mark for "Máté"
        let book = |q: &str| find_book(q, &[]).map(|i| BOOKS[i]);
        for (q, want) in [
            ("Jn", "John"), ("Ján", "John"), ("János", "John"), ("Máté", "Matthew"), ("Mt", "Matthew"), ("Kol", "Colossians"), ("Mik", "Micah"),
            ("Jak", "James"), ("Júdás", "Jude"), ("Lukács", "Luke"), ("Zsolt", "Psalms"), ("Ézsaiás", "Isaiah"), ("Jelenések", "Revelation"),
            ("1 Mózes", "Genesis"), ("1Kor", "1 Corinthians"), ("1. Kor", "1 Corinthians"), ("2 pét", "2 Peter"), ("John", "John"), ("1 John", "1 John"),
            ("Job", "Job"), ("Jób", "Job"), ("Ezékiel", "Ezekiel"), ("Ez", "Ezekiel"), ("Phil", "Philippians"), ("Genezis", "Genesis"),
            ("Corinthinas", "1 Corinthians"),
        ] {
            if q == "Corinthinas" {
                assert_eq!(book(q), None, "no number, so no guess");
            } else {
                assert_eq!(book(q), Some(want), "{q}");
            }
        }
        assert_eq!(book("xq"), None);
    }

    #[test]
    fn references() {
        assert_eq!(parse_reference("Jn 3:16"), Some(("Jn".into(), 3, Some(16))));
        assert_eq!(parse_reference("1 Kor 13"), Some(("1 Kor".into(), 13, None)));
        assert_eq!(parse_reference("1Kor 13 4"), Some(("1Kor".into(), 13, Some(4))));
        assert_eq!(parse_reference("Zsolt 23,4-6"), Some(("Zsolt".into(), 23, Some(4))));
        assert_eq!(parse_reference("3:16"), None);
        assert_eq!(parse_reference("János"), None);
    }

    #[test]
    fn search_ranking() {
        let s = |t: &str| Song { title: t.into(), order: String::new(), blocks: vec![b("v1", "Csendes éj")] };
        assert_eq!(song_rank(&s("Erős vár"), "eros var"), Some(0));
        assert_eq!(song_rank(&s("Erős várunk"), "eros"), Some(1));
        assert_eq!(song_rank(&s("Az erős vár"), "eros"), Some(2));
        assert_eq!(song_rank(&s("Karácsonyi ének"), "karcasonyi"), Some(3));
        assert_eq!(song_rank(&s("Más"), "csendes ej"), Some(4));
        assert_eq!(song_rank(&s("Más"), "semmi"), None);
    }

    #[test]
    fn easyworship_pages() {
        assert_eq!(paginate("Verse 1\na\nb\nc\n\nPre-Chorus\nd"), [b("v1", "a\nb"), b("v1", "c"), b("p1", "d")]);
    }
}
