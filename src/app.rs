//! The one place that changes anything. Clicks, menus and the Web control all send a `Cmd`.
use crate::import::{self, Result};
use crate::live::{Cue, Kind, Live};
use crate::model::*;
use crate::store::Store;
use crate::text;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Cmd {
    State,
    Snapshot,
    LoadSong { title: String, row: Option<usize> },
    Pick { i: usize },
    PickVerse { i: usize },
    Next,
    Prev,
    NextSong,
    PrevSong,
    /// Normal outputs only.
    Clear { on: Option<bool> },
    AddStage,
    StageOpen { id: u32, open: bool },
    /// Hides or shows the window of a normal output (None: the other one), so another program can be on top.
    OutputHidden { id: u32, hidden: Option<bool> },
    ShowingLyrics,
    SearchSongs { q: String },
    Suggest { q: String },
    Scripture { q: String, deep: bool },
    Chapter { book: u8, chapter: u16 },
    TurnChapter { book: u8, chapter: u16, forward: bool },
    GetSong { title: String },
    SplitSong { text: String },
    SaveSong { old: String, title: String, order: String, text: String, replace: bool },
    DeleteSong { title: String },
    /// The output being laid out on the Outputs page: its screen shows the boxes of its layers. None when not editing.
    Editing { id: Option<u32> },
    SetSchedule { titles: Vec<String>, #[serde(default)] notes: Vec<String>, row: Option<usize> },
    SetOutputs { outputs: Vec<Output> },
    SetSettings { settings: Settings },
    BookNames { id: String },
    SetBookNames { id: String, names: Vec<String> },
    Import { kind: String, paths: Vec<PathBuf>, replace: bool },
    Export { kind: String, path: PathBuf },
    WipeSongs,
}

/// What the caller has to do after the lock is released.
#[derive(Debug, Default, PartialEq)]
pub struct Effect {
    pub live: bool,
    pub lists: bool,
    pub windows: bool,
}

/// Everything Companion can ask for, as listed in the settings. A new address goes here and into `http`;
/// a test calls each one. N is a number counted from 1.
pub const ADDRESSES: [(&str, &[(&str, &str)]); 5] = [
    ("Slides and songs", &[
        ("/next", "Next slide or verse"),
        ("/prev", "Previous slide or verse"),
        ("/slide/N", "Show slide N of the open song"),
        ("/next_song", "Open the next song in the schedule"),
        ("/prev_song", "Open the previous song in the schedule"),
        ("/song/N", "Open song N in the schedule"),
        ("/open_song/TITLE", "Open a song from the library"),
        ("/lyrics", "Next and previous go back to the song"),
        ("/verse/REFERENCE", "Show a verse, for example /verse/John%203:16"),
    ]),
    ("Clear", &[("/clear_toggle", "Clear the outputs, or show again"), ("/clear_on", "Clear the outputs"), ("/clear_off", "Show the outputs again")]),
    ("Stage Displays", &[
        ("/stage/N/open", "Open Stage Display N"),
        ("/stage/N/close", "Close it"),
        ("/stage/N/status_open", "1 when open, otherwise 0"),
    ]),
    ("Hide an output window", &[
        ("/output/N/hide", "Take the window of output N away, for example to see vMix underneath"),
        ("/output/N/show", "Bring it back"),
        ("/output/N/toggle", "Hide it, or bring it back"),
        ("/output/N/status_hidden", "1 when hidden, otherwise 0"),
    ]),
    ("Button labels and feedback", &[
        ("/status_clear", "1 when cleared, otherwise 0"),
        ("/status_song", "Title or reference on air"),
        ("/status_slide", "Slide on air, for example 2/4"),
        ("/status_text", "Words on air"),
        ("/status_next", "Words of the next slide, INSTRUMENTAL, or NEXT: and the title of the next song"),
        ("/status_repeat", "Which time a repeated slide is sung, for example 2/3"),
        ("/status_schedule/N", "Title of song N in the schedule"),
        ("/status_note/N", "Note under song N in the schedule"),
    ]),
];

/// Turns %20 and the like back into characters.
fn decode(s: &str) -> String {
    let hex = |b: u8| (b as char).to_digit(16);
    let (bytes, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < bytes.len() {
        match bytes[i..] {
            [b'%', a, b, ..] if hex(a).is_some() && hex(b).is_some() => {
                out.push((hex(a).unwrap() * 16 + hex(b).unwrap()) as u8);
                i += 3;
            }
            _ => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub struct App {
    store: Store,
    songs: Vec<Song>,
    bibles: Vec<Bible>,
    schedule: Vec<String>,
    /// A short note under each song of the schedule, in the same order.
    notes: Vec<String>,
    row: Option<usize>,
    pub outputs: Vec<Output>,
    pub settings: Settings,
    live: Live,
    /// Closed Stage Displays. They are never cleared.
    stage_closed: HashSet<u32>,
    editing: Option<u32>,
    results: Vec<VerseKey>,
    pub screens: Vec<Target>,
    /// The real pixel size of each of `screens`.
    pub pixels: Vec<(i32, i32)>,
    rev: u64,
}

impl App {
    pub fn open(dir: &Path) -> Result<App> {
        let store = Store::open(dir)?;
        let settings: Settings = store.get("settings").unwrap_or_default();
        let mut app = App {
            songs: vec![],
            bibles: store.bibles()?,
            schedule: store.get("schedule").unwrap_or_default(),
            notes: store.get("schedule_notes").unwrap_or_default(),
            row: None,
            outputs: store.get::<Vec<Output>>("outputs").map_or_else(|| vec![Output::new(1, "Main output")], |mut all| { all.iter_mut().for_each(Output::pad_layers); all }),
            live: Live::default(),
            stage_closed: HashSet::new(),
            editing: None,
            settings,
            results: vec![],
            screens: vec![],
            pixels: vec![],
            rev: 0,
            store,
        };
        app.notes.resize(app.schedule.len(), String::new());
        app.read_songs()?;
        Ok(app)
    }

    fn read_songs(&mut self) -> Result<()> {
        self.songs = self.store.songs()?;
        self.songs.sort_by_cached_key(|s| text::fold(&s.title));
        Ok(())
    }

    fn song(&self, title: &str) -> Option<&Song> {
        self.songs.iter().find(|s| s.title == title)
    }

    fn bible(&self, id: &str) -> Option<&Bible> {
        self.bibles.iter().find(|b| b.id == id)
    }

    /// The translation that search uses.
    fn search_bible(&self) -> Option<&Bible> {
        self.bible(&self.settings.search_bible).or(self.bible(&self.settings.primary_bible)).or(self.bibles.first())
    }

    fn book_name(bible: Option<&Bible>, i: usize) -> String {
        let pick = |v: &Vec<String>| v.get(i).filter(|n| !n.is_empty()).cloned();
        bible.and_then(|b| pick(&b.custom).or_else(|| pick(&b.names))).unwrap_or_else(|| BOOKS[i].into())
    }

    fn reference(&self, bible: Option<&Bible>, (b, c, v): VerseKey) -> String {
        format!("{} {c}:{v}", Self::book_name(bible, b as usize))
    }

    /// The text of every layer of one output.
    fn texts(&self, out: &Output, cue: Option<&Cue>) -> [String; LAYERS] {
        let mut t: [String; LAYERS] = Default::default();
        match cue {
            None => {}
            Some(Cue::Slide { instrumental: true, .. }) if !out.stage => return self.texts(out, self.live.fading.as_ref()),
            Some(Cue::Slide { coming: Some(slide), .. }) => return self.texts(out, Some(slide)),
            Some(Cue::Slide { text, again, .. }) => {
                t[LYRICS] = text.clone();
                t[NEXT] = self.up_next(cue, out.stage);
                if let Some((n, of)) = again {
                    t[REPEAT] = if out.layers[REPEAT].total { format!("{n}/{of}") } else { n.to_string() };
                }
            }
            Some(Cue::Verse(key)) => {
                let verse = |b: Option<&Bible>| b.and_then(|b| self.store.verse(&b.id, *key)).unwrap_or_default();
                // Translations come only from the settings, never from an output's layers.
                let primary = self.bible(&self.settings.primary_bible).or(self.bibles.first());
                let secondary = self.bible(&self.settings.secondary_bible);
                t[PRIMARY] = verse(primary);
                t[SECONDARY] = verse(secondary);
                for (layer, bible) in [(REF1, primary), (REF2, secondary)] {
                    if !verse(bible).is_empty() {
                        t[layer] = self.reference(bible, *key);
                    }
                }
                for (n, id) in self.settings.more_bibles.iter().take(MORE).enumerate() {
                    let bible = self.bible(id);
                    t[THIRD + 2 * n] = verse(bible);
                    if !verse(bible).is_empty() {
                        t[REF3 + 2 * n] = self.reference(bible, *key);
                    }
                }
            }
        }
        t
    }

    /// The words of the slide after `cue`. An instrumental one is announced on the Stage Displays only. On the last slide of a song, NEXT: and the title of the next song in the schedule.
    fn up_next(&self, cue: Option<&Cue>, stage: bool) -> String {
        let Some(Cue::Slide { title, next, .. }) = cue else { return String::new() };
        if let Some(slide) = next {
            return if !slide.instrumental() { slide.text.clone() } else if stage { "INSTRUMENTAL".into() } else { String::new() };
        }
        // A song that was opened outside the schedule has no next one.
        let Some(row) = self.row else { return String::new() };
        // When the next song is already open, but not on air yet, it is the one at `row`.
        let to = if *title == self.live.song.title { self.known_after(row) } else { Some(row) };
        to.and_then(|i| self.schedule.get(i)).map(|t| format!("NEXT: {t}")).unwrap_or_default()
    }

    fn title_on_air(&self) -> String {
        match &self.live.program {
            None => String::new(),
            Some(Cue::Slide { title, .. }) => title.clone(),
            Some(Cue::Verse(k)) => self.reference(self.search_bible(), *k),
        }
    }

    /// Everything the windows need to draw. Always complete, so a window that missed one is still right.
    pub fn snapshot(&mut self) -> Value {
        self.rev += 1;
        let l = &self.live;
        let instrumental = matches!(l.program, Some(Cue::Slide { instrumental: true, .. }));
        let outputs: Vec<Value> = self
            .outputs
            .iter()
            .map(|o| {
                let cleared = (l.cleared || instrumental) && !o.stage;
                json!({ "id": o.id, "program": self.texts(o, l.program.as_ref()), "cleared": cleared, "closed": self.stage_closed.contains(&o.id), "editing": self.editing == Some(o.id), "config": o })
            })
            .collect();
        let slides: Vec<Value> = l.song.slides.iter().map(|b| json!({ "tag": b.tag, "label": text::label(&b.tag), "text": b.text, "comment": b.instrumental() })).collect();
        json!({
            "rev": self.rev, "cleared": l.cleared, "active": l.active, "fade": self.settings.clear_fade,
            "onAir": self.title_on_air(),
            "onAirSong": matches!(l.program, Some(Cue::Slide { .. })), "outputs": outputs, "row": self.row,
            "song": { "title": l.song.title, "slides": slides, "live": l.on_air(&l.song) },
            "verse": { "live": l.verse_at(l.on_air(&l.bible)) },
        })
    }

    fn state(&self) -> Value {
        let songs: Vec<Value> = self
            .songs
            .iter()
            .map(|s| json!({ "title": s.title, "first": s.blocks.first().and_then(|b| b.text.lines().next()).unwrap_or(""), "slides": text::slides(s).len() }))
            .collect();
        let schedule: Vec<Value> = self.schedule.iter().enumerate().map(|(i, t)| json!({ "title": t, "note": self.notes[i], "slides": self.song(t).map(|s| text::slides(s).len()) })).collect();
        let bibles: Vec<&str> = self.bibles.iter().map(|b| b.id.as_str()).collect();
        json!({ "songs": songs, "schedule": schedule, "bibles": bibles, "searchBible": self.search_bible().map(|b| &b.id), "settings": self.settings, "screens": self.screens, "addresses": ADDRESSES })
    }

    fn load(&mut self, title: &str, row: Option<usize>) -> Result<()> {
        let song = self.song(title).ok_or_else(|| format!("“{title}” is not in the song library."))?;
        let slides = text::slides(song);
        self.live.load_song(title, slides);
        self.row = row;
        Ok(())
    }

    /// Songs that are missing from the library are stepped over.
    fn known_after(&self, row: usize) -> Option<usize> {
        (row + 1..self.schedule.len()).find(|&i| self.song(&self.schedule[i]).is_some())
    }

    fn step_song(&mut self, forward: bool) {
        let known = |i: &usize| self.song(&self.schedule[*i]).is_some();
        let to = match (self.row, forward) {
            (None, true) => (0..self.schedule.len()).find(known),
            (None, false) => None,
            (Some(r), true) => self.known_after(r),
            (Some(r), false) => (0..r.min(self.schedule.len())).rev().find(known),
        };
        if let Some(i) = to {
            let _ = self.load(&self.schedule[i].clone(), Some(i));
        }
    }

    /// `notes` None keeps the notes as they are, for a change that does not move songs.
    fn set_schedule(&mut self, titles: Vec<String>, notes: Option<Vec<String>>) -> Result<()> {
        let mut notes = notes.unwrap_or_else(|| self.notes.clone());
        notes.resize(titles.len(), String::new());
        for n in &mut notes {
            *n = n.replace(['\t', '\n', '\r'], " ").trim().chars().take(200).collect();
        }
        self.store.set("schedule", &titles)?;
        self.store.set("schedule_notes", &notes)?;
        self.schedule = titles;
        self.notes = notes;
        self.row = self.row.filter(|&r| r < self.schedule.len());
        Ok(())
    }

    fn rows(&mut self, verses: Vec<(VerseKey, String)>, label: String, hit: Option<usize>, nav: Option<(u8, u16)>) -> Value {
        self.results = verses.iter().map(|v| v.0).collect();
        let bible = self.search_bible();
        let rows: Vec<Value> = verses.iter().map(|(k, t)| json!({ "key": k, "ref": self.reference(bible, *k), "text": t })).collect();
        json!({ "label": label, "rows": rows, "hit": hit, "nav": nav })
    }

    fn chapter(&mut self, book: u8, chapter: u16, verse: Option<u16>) -> Result<Value> {
        let Some(bible) = self.search_bible().filter(|_| book < 66) else { return Ok(Value::Null) };
        let verses = self.store.chapter(&bible.id, book, chapter)?;
        let label = format!("{} {chapter}", Self::book_name(Some(bible), book as usize));
        let hit = verse.and_then(|v| verses.iter().position(|x| x.0.2 == v));
        Ok(self.rows(verses, label, hit, Some((book, chapter))))
    }

    fn scripture(&mut self, q: &str, deep: bool) -> Result<Value> {
        let Some(bible) = self.search_bible() else { return Ok(Value::Null) };
        if q.trim().chars().count() < 2 {
            return Ok(Value::Null);
        }
        if deep {
            let found = self.store.find_text(&bible.id, q.trim())?;
            return Ok(self.rows(found, String::new(), None, None));
        }
        let Some((book, chapter, verse)) = text::parse_reference(q) else { return Ok(Value::Null) };
        let names: Vec<String> = (0..66).map(|i| Self::book_name(Some(bible), i)).collect();
        let Some(i) = text::find_book(&book, &names).or_else(|| text::find_book(&book, &bible.names)) else { return Ok(Value::Null) };
        self.chapter(i as u8, chapter.max(1), verse)
    }

    /// Adds songs. A title that exists is replaced or gets " (2)"; two songs of one import never overwrite each other.
    fn add_songs(&mut self, songs: Vec<Song>, replace: bool) -> Result<usize> {
        let old: std::collections::HashSet<String> = self.songs.iter().map(|s| s.title.clone()).collect();
        let mut new = std::collections::HashSet::new();
        let mut add = vec![];
        for mut s in songs {
            let taken = |t: &String| new.contains(t) || (!replace && old.contains(t));
            if taken(&s.title) {
                s.title = (2..).map(|n| format!("{} ({n})", s.title)).find(|t| !taken(t) && !old.contains(t)).unwrap();
            }
            new.insert(s.title.clone());
            add.push(s);
        }
        self.store.change_songs(&[], &add)?;
        self.read_songs()?;
        Ok(add.len())
    }

    fn add_bibles(&mut self, bibles: Vec<Bible>) -> Result<()> {
        self.store.put_bibles(&bibles)?;
        self.bibles = self.store.bibles()?;
        Ok(())
    }

    fn import(&mut self, kind: &str, paths: &[PathBuf], replace: bool, effect: &mut Effect) -> Result<String> {
        let read = |p: &PathBuf| std::fs::read(p).map_err(|e| format!("Could not read {}: {e}", p.display()));
        let first = paths.first().ok_or("No file was chosen.")?;
        let plural = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
        match kind {
            "layout" => {
                let bytes = read(first)?;
                let s = String::from_utf8_lossy(&bytes);
                let mut outputs = serde_json::from_str::<Vec<Output>>(&s).or_else(|_| import::layout(&s, &self.screens))?;
                // A layout without Stage Displays (every old preset) leaves the ones there are.
                if !outputs.iter().any(|o| o.stage) {
                    let kept: Vec<Output> = self.outputs.iter().filter(|o| o.stage).cloned().collect();
                    let mut free = kept.iter().chain(&outputs).map(|o| o.id).max().unwrap_or(0);
                    for o in &mut outputs {
                        if kept.iter().any(|s| s.id == o.id) {
                            free += 1;
                            o.id = free;
                        }
                    }
                    outputs.extend(kept);
                }
                self.store.backup("before-layout")?;
                self.set_outputs(outputs)?;
                *effect = Effect { live: true, lists: true, windows: true };
                Ok("Layout opened.".into())
            }
            "schedule" => {
                let bytes = read(first)?;
                let s = String::from_utf8(bytes).map_err(|_| "This is not a schedule file.")?;
                // A line is the title, and after a tab its note.
                let lines = s.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty());
                let (titles, notes): (Vec<String>, Vec<String>) = lines.map(|l| l.split_once('\t').map_or((l, ""), |(t, n)| (t.trim(), n)) ).map(|(t, n)| (t.to_string(), n.to_string())).unzip();
                let missing = titles.iter().filter(|t| self.song(t).is_none()).count();
                let n = titles.len();
                self.set_schedule(titles, Some(notes))?;
                self.row = None;
                let note = if missing > 0 { format!(" Not in the library: {missing}.") } else { String::new() };
                Ok(format!("Schedule opened: {}.{note}", plural(n, "song")))
            }
            "bible" => {
                let mut bibles = vec![];
                for p in paths {
                    let id = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    bibles.push(import::bible_xml(&id, &read(p)?).map_err(|e| format!("{id}: {e}"))?);
                }
                let sum: Vec<String> = bibles.iter().map(|b| format!("{} ({} verses)", b.id, b.verses.len())).collect();
                self.store.backup("before-import")?;
                self.add_bibles(bibles)?;
                effect.live = true;
                Ok(format!("Imported {}.", sum.join(", ")))
            }
            "library" => {
                let lib = import::library(&String::from_utf8_lossy(&read(first)?))?;
                self.store.backup("before-import")?;
                let b = lib.bibles.len();
                self.add_bibles(lib.bibles)?;
                let n = self.add_songs(lib.songs, replace)?;
                effect.live = true;
                let note = if lib.leftover_songs > 0 { format!(" Skipped {} that had already been removed in the earlier PoPont.", plural(lib.leftover_songs, "song")) } else { String::new() };
                Ok(format!("Imported {} and {}.{note}", plural(n, "song"), plural(b, "Bible")))
            }
            "easyworship" => {
                let (songs, failed) = import::easyworship(first)?;
                self.store.backup("before-import")?;
                let n = self.add_songs(songs, replace)?;
                let note = if failed > 0 { format!(" Skipped {failed} without lyrics.") } else { String::new() };
                Ok(format!("Imported {}.{note}", plural(n, "song")))
            }
            _ => Err("Unknown import.".into()),
        }
    }

    fn export(&self, kind: &str, path: &Path) -> Result<String> {
        let data = match kind {
            "layout" => serde_json::to_string_pretty(&self.outputs).map_err(|e| e.to_string())?,
            "schedule" => self.schedule.iter().zip(&self.notes).map(|(t, n)| if n.is_empty() { format!("{t}\n") } else { format!("{t}\t{n}\n") }).collect(),
            "library" => {
                let mut bibles = self.bibles.clone();
                for b in &mut bibles {
                    b.verses = self.store.all_verses(&b.id)?;
                }
                import::write_library(&self.songs, &bibles)
            }
            _ => return Err("Unknown export.".into()),
        };
        // Written next to the target first: a full disk must not destroy the previous copy.
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".part");
        std::fs::write(&tmp, data).and_then(|_| std::fs::rename(&tmp, path)).map_err(|e| format!("Could not save {}: {e}", path.display()))?;
        Ok(format!("Saved {}.", path.file_name().unwrap_or_default().to_string_lossy()))
    }

    fn set_outputs(&mut self, mut outputs: Vec<Output>) -> Result<()> {
        outputs.iter_mut().for_each(Output::pad_layers);
        if outputs.iter().all(|o| o.stage) || outputs.iter().any(|o| o.layers.len() != LAYERS) {
            return Err("This layout is damaged.".into());
        }
        let mut ids = HashSet::new();
        for o in &mut outputs {
            if !ids.insert(o.id) {
                return Err("This layout is damaged: two outputs have the same number.".into());
            }
            (o.w, o.h) = (o.w.clamp(100, 10000), o.h.clamp(100, 10000));
            for l in &mut o.layers {
                l.size = l.size.clamp(4, 1000);
                l.stroke = l.stroke.clamp(0, 100);
                l.blur = l.blur.clamp(0, 100);
                l.opacity = l.opacity.clamp(0, 255);
                l.radius = l.radius.clamp(0, 1000);
                (l.x, l.y) = (l.x.clamp(-10000, 10000), l.y.clamp(-10000, 10000));
                (l.w, l.h) = (l.w.clamp(10, 10000), l.h.clamp(10, 10000));
            }
        }
        // Choosing another screen for a closed or hidden output opens it there.
        let old = &self.outputs;
        self.stage_closed.retain(|&id| outputs.iter().any(|o| o.id == id && old.iter().any(|p| p.id == id && p.target == o.target)));
        self.outputs = outputs;
        self.fit_canvases();
        self.store.set("outputs", &self.outputs)
    }

    /// Records the connected monitors. True when they changed.
    pub fn set_screens(&mut self, screens: Vec<Target>, pixels: Vec<(i32, i32)>) -> Result<bool> {
        if (&self.screens, &self.pixels) == (&screens, &pixels) {
            return Ok(false);
        }
        (self.screens, self.pixels) = (screens, pixels);
        if self.fit_canvases() {
            self.store.set("outputs", &self.outputs)?;
        }
        Ok(true)
    }

    /// An output on a monitor is laid out in that monitor's own pixels.
    fn fit_canvases(&mut self) -> bool {
        let screens: Vec<&Target> = self.screens.iter().collect();
        let mut changed = false;
        for o in &mut self.outputs {
            let found = crate::windows::find(&o.target, &screens, &[]).and_then(|m| screens.iter().position(|s| std::ptr::eq(*s, m)));
            if let Some(&(w, h)) = found.and_then(|i| self.pixels.get(i)) {
                changed |= o.resize(w, h);
            }
        }
        changed
    }

    /// The outputs that should have a window, when their screen is not "Off".
    pub fn open_outputs(&self) -> Vec<Output> {
        self.outputs.iter().filter(|o| !self.stage_closed.contains(&o.id)).cloned().collect()
    }

    fn stage(&self, id: u32) -> Result<&Output> {
        Ok(self.outputs.iter().find(|o| o.id == id && o.stage).ok_or("This Stage Display no longer exists.")?)
    }

    fn add_stage(&mut self) -> Result<u32> {
        let id = self.outputs.iter().map(|o| o.id).max().unwrap_or(0) + 1;
        let name = (1..).map(|n| format!("Stage {n}")).find(|n| self.outputs.iter().all(|o| o.name != *n)).unwrap();
        let mut o = Output::stage(id, &name);
        let mut outputs = self.outputs.clone();
        outputs.push(o);
        self.set_outputs(outputs)?;
        Ok(id)
    }

    fn open_stage(&mut self, id: u32, open: bool) -> Result<()> {
        let off = self.stage(id)?.target == Target::Off;
        if !open {
            self.stage_closed.insert(id);
            return Ok(());
        }
        // Without a chosen screen it opens as a window, which can be moved to one.
        if off {
            let mut outputs = self.outputs.clone();
            outputs.iter_mut().filter(|o| o.id == id).for_each(|o| o.target = Target::Window);
            self.set_outputs(outputs)?;
        }
        self.stage_closed.remove(&id);
        Ok(())
    }

    fn save_song(&mut self, old: String, title: String, order: String, body: &str, replace: bool) -> Result<()> {
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        let blocks = text::from_editor(body);
        if title.is_empty() {
            return Err("Enter a title for the song.".into());
        }
        if blocks.is_empty() {
            return Err("Add lyrics before saving the song.".into());
        }
        if title != old && self.song(&title).is_some() && !replace {
            return Err("exists".into());
        }
        // The part of this song that is on air, if it is.
        let on_air = match &self.live.program {
            Some(Cue::Slide { title: t, i, .. }) if *t == old || *t == title => Some(self.song(t).and_then(|s| Some(text::slides(s).get(*i)?.tag.clone()))),
            _ => None,
        };
        let remove = if old != title && !old.is_empty() { vec![old.clone()] } else { vec![] };
        self.store.change_songs(&remove, &[Song { title: title.clone(), order: order.trim().to_lowercase(), blocks }])?;
        self.read_songs()?;
        if !remove.is_empty() {
            let renamed = self.schedule.iter().map(|t| if *t == old { title.clone() } else { t.clone() }).collect();
            self.set_schedule(renamed, None)?;
        }
        let open = &self.live.song.title;
        if !open.is_empty() && (*open == old || *open == title) {
            self.live.song.title = title.clone();
            let active = self.live.active;
            self.load(&title, self.row)?;
            self.live.active = active;
        }
        if let (Some(tag), Some(song)) = (on_air, self.song(&title)) {
            let slides = text::slides(song);
            self.live.edited(&title, &slides, tag);
        }
        Ok(())
    }

    pub fn run(&mut self, cmd: Cmd) -> Result<(Value, Effect)> {
        let live = Effect { live: true, ..Effect::default() };
        let mut effect = live;
        let mut value = Value::Null;
        match cmd {
            Cmd::State => (value, effect) = (self.state(), Effect::default()),
            Cmd::Snapshot => (value, effect) = (self.snapshot(), Effect::default()),
            Cmd::LoadSong { title, row } => self.load(&title, row)?,
            Cmd::Pick { i } => self.live.pick(Kind::Song, i),
            Cmd::PickVerse { i } => self.live.pick_verse(&self.results.clone(), i),
            Cmd::Next => self.live.next(),
            Cmd::Prev => self.live.prev(),
            Cmd::NextSong => self.step_song(true),
            Cmd::PrevSong => self.step_song(false),
            Cmd::Clear { on } => self.live.cleared = on.unwrap_or(!self.live.cleared),
            Cmd::AddStage => value = self.add_stage()?.into(),
            Cmd::StageOpen { id, open } => {
                self.open_stage(id, open)?;
                effect.windows = true;
            }
            Cmd::OutputHidden { id, hidden } => {
                if !self.outputs.iter().any(|o| o.id == id && !o.stage) {
                    return Err("This output no longer exists.".into());
                }
                if hidden.unwrap_or(!self.stage_closed.contains(&id)) {
                    self.stage_closed.insert(id);
                } else {
                    self.stage_closed.remove(&id);
                }
                effect.windows = true;
            }
            Cmd::ShowingLyrics => self.live.active = Kind::Song,
            Cmd::SearchSongs { q } => {
                let q = text::fold(&q);
                let mut hits: Vec<(u8, usize)> = self.songs.iter().enumerate().filter_map(|(i, s)| Some((text::song_rank(s, &q)?, i))).collect();
                hits.sort();
                value = hits.iter().map(|(r, i)| json!({ "i": i, "lyrics": *r == 4 })).collect();
                effect = Effect::default();
            }
            Cmd::Suggest { q } => {
                let (q, bible) = (text::fold(&q), self.search_bible());
                let names = (0..66).map(|i| (i, Self::book_name(bible, i)));
                let mut hits: Vec<(bool, usize, String)> = names
                    .filter_map(|(i, n)| {
                        let all = format!("{}|{}|{}", text::fold(&n), text::fold(BOOKS[i]), text::fold(ALIASES[i]));
                        let start = all.split('|').any(|n| n.starts_with(&q));
                        (start || all.contains(&q)).then_some((!start, i, n))
                    })
                    .collect();
                hits.sort();
                value = hits.into_iter().take(8).map(|h| h.2).collect();
                effect = Effect::default();
            }
            Cmd::Scripture { q, deep } => (value, effect) = (self.scripture(&q, deep)?, Effect::default()),
            Cmd::Chapter { book, chapter } => (value, effect) = (self.chapter(book, chapter, None)?, Effect::default()),
            Cmd::TurnChapter { book, chapter, forward } => {
                let to = self.search_bible().and_then(|b| self.store.neighbour(&b.id, book, chapter, forward));
                if let Some((b, c)) = to {
                    value = self.chapter(b, c, None)?;
                }
                effect = Effect::default();
            }
            Cmd::GetSong { title } => {
                let s = self.song(&title).ok_or("This song no longer exists.")?;
                value = json!({ "title": s.title, "order": s.order, "text": text::to_editor(&s.blocks) });
                effect = Effect::default();
            }
            Cmd::SplitSong { text } => {
                value = text::from_editor(&text).iter().map(|b| json!({ "tag": b.tag, "label": text::label(&b.tag), "text": b.text, "comment": b.instrumental() })).collect();
                effect = Effect::default();
            }
            Cmd::SaveSong { old, title, order, text, replace } => {
                self.save_song(old, title, order, &text, replace)?;
                effect.lists = true;
            }
            Cmd::DeleteSong { title } => {
                self.store.backup("before-delete")?;
                self.store.change_songs(&[title], &[])?;
                self.read_songs()?;
                effect.lists = true;
            }
            Cmd::SetSchedule { titles, notes, row } => {
                self.set_schedule(titles, Some(notes))?;
                self.row = row.filter(|&r| r < self.schedule.len());
                effect.lists = true;
            }
            Cmd::SetOutputs { outputs } => {
                self.set_outputs(outputs)?;
                effect.windows = true;
            }
            Cmd::Editing { id } => {
                self.editing = id;
                effect.live = true;
            }
            Cmd::SetSettings { settings } => {
                self.store.set("settings", &settings)?;
                self.settings = settings;
                effect.lists = true;
                effect.live = true;
            }
            Cmd::BookNames { id } => {
                let b = self.bible(&id).ok_or("This Bible no longer exists.")?;
                value = json!({ "standard": BOOKS.as_slice(), "names": b.names, "custom": b.custom });
                effect = Effect::default();
            }
            Cmd::SetBookNames { id, names } => {
                self.store.set_custom_names(&id, &names)?;
                self.bibles = self.store.bibles()?;
            }
            Cmd::Import { kind, paths, replace } => {
                effect = Effect { lists: true, live: true, windows: false };
                value = self.import(&kind, &paths, replace, &mut effect)?.into();
            }
            Cmd::Export { kind, path } => (value, effect) = (self.export(&kind, &path)?.into(), Effect::default()),
            Cmd::WipeSongs => {
                let name = self.store.backup("before-wipe")?;
                let all: Vec<String> = self.songs.iter().map(|s| s.title.clone()).collect();
                self.store.change_songs(&all, &[])?;
                self.read_songs()?;
                value = format!("All songs deleted. A backup was saved as backups/{name}.").into();
                effect.lists = true;
            }
        }
        Ok((value, effect))
    }

    /// The Web control and Companion addresses (`ADDRESSES`). Live control only: the server has no
    /// password, so nothing here edits or deletes. None means there is nothing at this address.
    pub fn http(&mut self, path: &str) -> Option<(String, Effect)> {
        let (name, arg) = path.strip_prefix('/')?.split_once('/').map_or((&path[1..], None), |(n, a)| (n, Some(a)));
        let read = |text: String| Some((text, Effect::default()));
        let number = |s: &str| s.parse::<usize>().ok()?.checked_sub(1);
        let flag = |on: bool| if on { "1" } else { "0" }.to_string();
        let on_air = self.live.on_air(&self.live.song);
        let cmd = match (name, arg) {
            ("status_clear", None) => return read(flag(self.live.cleared)),
            ("status_song", None) => return read(self.title_on_air()),
            ("status_slide", None) => return read(on_air.map(|i| format!("{}/{}", i + 1, self.live.song.slides.len())).unwrap_or_default()),
            ("status_text", None) => return read(match &self.live.program {
                Some(Cue::Slide { text, .. }) => text.clone(),
                Some(Cue::Verse(k)) => self.search_bible().and_then(|b| self.store.verse(&b.id, *k)).unwrap_or_default(),
                None => String::new(),
            }),
            ("status_repeat", None) => return read(match &self.live.program {
                Some(Cue::Slide { again: Some((n, of)), .. }) => format!("{n}/{of}"),
                _ => String::new(),
            }),
            ("status_next", None) => return read(self.up_next(self.live.program.as_ref(), true)),
            ("status_note", Some(n)) => return read(self.notes.get(number(n)?).cloned().unwrap_or_default()),
            ("status_schedule", Some(n)) => return read(self.schedule.get(number(n)?).cloned().unwrap_or_default()),
            ("next", None) => Cmd::Next,
            ("prev", None) => Cmd::Prev,
            ("next_song", None) => Cmd::NextSong,
            ("prev_song", None) => Cmd::PrevSong,
            ("lyrics", None) => Cmd::ShowingLyrics,
            ("slide", Some(n)) => Cmd::Pick { i: number(n).filter(|&i| i < self.live.song.slides.len())? },
            ("song", Some(n)) => {
                let i = number(n)?;
                Cmd::LoadSong { title: self.schedule.get(i)?.clone(), row: Some(i) }
            }
            ("open_song", Some(title)) => {
                let want = text::fold(&decode(title));
                let title = self.songs.iter().find(|s| text::fold(&s.title) == want)?.title.clone();
                Cmd::LoadSong { title, row: None }
            }
            ("verse", Some(reference)) => return self.http_verse(&decode(reference)),
            ("clear_toggle", None) => Cmd::Clear { on: None },
            ("clear_on", None) => Cmd::Clear { on: Some(true) },
            ("clear_off", None) => Cmd::Clear { on: Some(false) },
            ("output", Some(rest)) => {
                let (n, action) = rest.split_once('/')?;
                let o = self.outputs.iter().filter(|o| !o.stage).nth(number(n)?)?;
                let id = o.id;
                match action {
                    "status_hidden" => return read(flag(self.stage_closed.contains(&id))),
                    "hide" => Cmd::OutputHidden { id, hidden: Some(true) },
                    "show" => Cmd::OutputHidden { id, hidden: Some(false) },
                    "toggle" => Cmd::OutputHidden { id, hidden: None },
                    _ => return None,
                }
            }
            ("stage", Some(rest)) => {
                let (n, action) = rest.split_once('/')?;
                let o = self.outputs.iter().filter(|o| o.stage).nth(number(n)?)?;
                let id = o.id;
                match action {
                    "status_open" => return read(flag(o.target != Target::Off && !self.stage_closed.contains(&id))),
                    "open" => Cmd::StageOpen { id, open: true },
                    "close" => Cmd::StageOpen { id, open: false },
                    _ => return None,
                }
            }
            _ => return None,
        };
        let effect = self.run(cmd).ok()?.1;
        Some(("OK".into(), effect))
    }

    fn http_verse(&mut self, reference: &str) -> Option<(String, Effect)> {
        // The operator may be looking at search results, and a click there counts on them staying.
        let results = std::mem::take(&mut self.results);
        let hit = self.scripture(reference, false).ok().and_then(|v| v["hit"].as_u64());
        let done = hit.and_then(|i| self.run(Cmd::PickVerse { i: i as usize }).ok());
        self.results = results;
        Some(("OK".into(), done?.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(App, PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.1);
        }
    }
    fn app(name: &str) -> Temp {
        let dir = std::env::temp_dir().join(format!("popont-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Temp(App::open(&dir).unwrap(), dir)
    }
    fn fixture(f: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(f)
    }
    fn save(a: &mut App, title: &str, text: &str) -> Result<()> {
        a.run(Cmd::SaveSong { old: String::new(), title: title.into(), order: String::new(), text: text.into(), replace: false }).map(drop)
    }
    fn program(a: &mut App) -> Value {
        a.snapshot()["outputs"][0]["program"].clone()
    }

    #[test]
    fn a_service_driven_by_the_stream_deck() {
        let mut t = app("deck");
        let a = &mut t.0;
        save(a, "Első", "Verse 1\nŐrizz\n\nChorus\nIsten").unwrap();
        save(a, "Második", "szöveg").unwrap();
        a.run(Cmd::SetSchedule { titles: vec!["Első".into(), "hiányzik".into(), "Második".into()], notes: vec![], row: None }).unwrap();
        for (path, song, text) in [("/next_song", "", ""), ("/next", "Első", "Őrizz"), ("/next", "Első", "Isten"), ("/next", "Első", "Isten"), ("/prev", "Első", "Őrizz"), ("/next_song", "Első", "Őrizz"), ("/next", "Második", "szöveg"), ("/prev_song", "Második", "szöveg"), ("/next", "Első", "Őrizz")] {
            assert_eq!(a.http(path).unwrap().0, "OK");
            assert_eq!(a.http("/status_song").unwrap().0, song, "{path}");
            assert_eq!(program(a)[LYRICS], text, "{path}");
        }
        assert_eq!(program(a)[NEXT], "Isten");
        a.http("/clear_toggle");
        assert_eq!(a.http("/status_clear").unwrap().0, "1");
        a.http("/clear_off");
        assert_eq!(a.http("/status_clear").unwrap().0, "0");
        assert!(a.http("/favicon.ico").is_none());
    }

    #[test]
    fn the_last_slide_announces_the_next_song() {
        let mut t = app("upnext");
        let a = &mut t.0;
        for (title, words) in [("Egy", "a\n\nb"), ("Kettő", "c"), ("Három", "d"), ("Külön", "e")] {
            save(a, title, words).unwrap();
        }
        let schedule = |a: &mut App, titles: &[&str], row| a.run(Cmd::SetSchedule { titles: titles.iter().map(|t| t.to_string()).collect(), notes: vec![], row }).map(drop).unwrap();
        // What the outputs and Companion both say.
        let next = |a: &mut App| {
            let shown = program(a)[NEXT].as_str().unwrap().to_string();
            assert_eq!(a.http("/status_next").unwrap().0, shown);
            shown
        };
        schedule(a, &["Egy", "hiányzik", "Kettő", "Három"], None);
        a.http("/song/1");
        assert_eq!(next(a), "", "nothing is on air");
        a.http("/next");
        assert_eq!(next(a), "b");
        a.http("/next");
        assert_eq!(next(a), "NEXT: Kettő", "a song missing from the library is stepped over");
        a.http("/next_song");
        assert_eq!(next(a), "NEXT: Kettő", "open, but not on air yet");
        a.http("/next");
        assert_eq!(next(a), "NEXT: Három");
        // The schedule changes while the last slide is on air.
        schedule(a, &["Egy", "Kettő", "Egy"], Some(1));
        assert_eq!(next(a), "NEXT: Egy");
        // Editing or renaming the song on air does not announce the song itself.
        a.run(Cmd::SaveSong { old: "Kettő".into(), title: "Két".into(), order: String::new(), text: "szavak".into(), replace: false }).unwrap();
        assert_eq!((a.http("/status_song").unwrap().0.as_str(), next(a).as_str()), ("Két", "NEXT: Egy"));
        a.http("/song/3");
        a.http("/slide/2");
        assert_eq!(next(a), "", "the end of the schedule");
        a.run(Cmd::LoadSong { title: "Külön".into(), row: None }).unwrap();
        a.http("/next");
        assert_eq!(next(a), "", "a song outside the schedule");
    }

    #[test]
    fn an_instrumental_slide_is_for_the_stage_only() {
        let mut t = app("instrumental");
        let a = &mut t.0;
        save(a, "Dal", "Verse 1\negy\n\nInstrumental 1\ntitkos 4 ütem\n\nVerse 2\nkettő\n\nInstrumental 2\ntitkos vég").unwrap();
        save(a, "Más", "szavak").unwrap();
        a.run(Cmd::SetSchedule { titles: vec!["Dal".into(), "Más".into()], notes: vec![], row: None }).unwrap();
        a.run(Cmd::AddStage).unwrap();
        a.http("/song/1");
        // Of the normal output and the Stage Display: hidden or not, the words, and the next words.
        let seen = |a: &mut App| {
            let s = a.snapshot();
            assert!(!s["outputs"].to_string().contains("titkos"), "a comment never reaches an output");
            assert!(!a.http("/status_text").unwrap().0.contains("titkos") && !a.http("/status_next").unwrap().0.contains("titkos"));
            [0, 1].map(|n| {
                let o = &s["outputs"][n];
                format!("{}|{}|{}", if o["cleared"] == true { "hidden" } else { "shown" }, o["program"][LYRICS].as_str().unwrap(), o["program"][NEXT].as_str().unwrap())
            })
        };
        a.http("/next");
        assert_eq!(seen(a), ["shown|egy|", "shown|egy|INSTRUMENTAL"]);
        a.http("/next");
        assert_eq!(seen(a), ["hidden|egy|", "shown|kettő|INSTRUMENTAL"]);
        assert_eq!((a.http("/status_slide").unwrap().0.as_str(), a.http("/status_clear").unwrap().0.as_str()), ("2/4", "0"));
        assert_eq!(a.snapshot()["song"]["slides"][1]["text"], "titkos 4 ütem", "the operator sees the comment");
        a.http("/next");
        assert_eq!(seen(a), ["shown|kettő|", "shown|kettő|INSTRUMENTAL"]);
        a.http("/next");
        assert_eq!(seen(a), ["hidden|kettő|", "shown||NEXT: Más"]);
        a.http("/next_song");
        a.http("/next");
        assert_eq!(seen(a), ["shown|szavak|", "shown|szavak|"]);
        // Several in a row, before a repeated slide: the stage shows the first one with words, its counter included.
        save(a, "Sor", "Instrumental 1\n\nInstrumental 2\n\nVerse 1\nx\n\nVerse 2\nx\n\nVerse 3\ny").unwrap();
        a.run(Cmd::LoadSong { title: "Sor".into(), row: None }).unwrap();
        for i in [0, 1] {
            a.run(Cmd::Pick { i }).unwrap();
            assert_eq!(seen(a), ["hidden|szavak|", "shown|x|x"]);
            assert_eq!(a.snapshot()["outputs"][1]["program"][REPEAT], "1/2");
        }
        a.http("/next");
        assert_eq!(seen(a), ["shown|x|x", "shown|x|x"], "nothing moves on the stage when the singing starts");
        // A library file keeps it, with and without a comment.
        save(a, "Üres", "Instrumental 1\n\nVerse 1\na\n\nInstrumental 2\nx").unwrap();
        let file = crate::import::write_library(&a.songs, &[]);
        assert_eq!(crate::import::library(&file).unwrap().songs, a.songs);
    }

    #[test]
    fn saving_the_song_on_air_shows_the_new_lines() {
        let mut t = app("edited");
        let a = &mut t.0;
        let write = |a: &mut App, title: &str, order: &str, text: &str| a.run(Cmd::SaveSong { old: title.into(), title: title.into(), order: order.into(), text: text.into(), replace: true }).map(drop).unwrap();
        let shows = |a: &mut App| (program(a)[LYRICS].as_str().unwrap().to_string(), program(a)[NEXT].as_str().unwrap().to_string());
        write(a, "Dal", "", "Verse 1\nIsten jó\nmindig\n\nVerse 2\nvége");
        write(a, "Más", "", "szavak");
        a.run(Cmd::LoadSong { title: "Dal".into(), row: None }).unwrap();
        a.http("/slide/1");
        write(a, "Dal", "", "Verse 1\nIsten\njó\nmindig\n\nVerse 2\núj vége");
        assert_eq!(shows(a), ("Isten\njó\nmindig".into(), "új vége".into()));
        assert_eq!(a.http("/status_slide").unwrap().0, "1/2", "the slide is still marked as on air");
        // Also when another song is open.
        a.run(Cmd::LoadSong { title: "Más".into(), row: None }).unwrap();
        write(a, "Dal", "", "Verse 1\negy\n\nVerse 2\nkét");
        assert_eq!(shows(a), ("egy".into(), "két".into()));
        write(a, "Más", "", "más szavak");
        assert_eq!(shows(a).0, "egy", "another song changes nothing on air");
        // Another part took the place of the one on air: the congregation keeps what it sings.
        write(a, "Dal", "v2 v1", "Verse 1\nhárom\n\nVerse 2\nkét");
        assert_eq!(shows(a).0, "egy");
    }

    #[test]
    fn bible_import_search_and_two_languages() {
        let mut t = app("bible");
        let a = &mut t.0;
        a.run(Cmd::Import { kind: "bible".into(), paths: vec![fixture("AAHun.xml"), fixture("KJVtest.xml")], replace: true }).unwrap();
        let mut outputs = a.outputs.clone();
        let mut settings = a.settings.clone();
        settings.primary_bible = "AAHun".into();
        settings.secondary_bible = "KJVtest".into();
        a.run(Cmd::SetSettings { settings }).unwrap();
        for q in ["Jn 3:16", "János 3:16", "john 3 16", "jános 3,16-18"] {
            let r = a.run(Cmd::Scripture { q: q.into(), deep: false }).unwrap().0;
            assert_eq!((r["label"].as_str(), r["hit"].as_i64()), (Some("János 3"), Some(15)), "{q}");
        }
        assert_eq!(program(a)[PRIMARY], "", "searching shows nothing");
        a.run(Cmd::PickVerse { i: 15 }).unwrap();
        let p = program(a);
        assert!(p[PRIMARY].as_str().unwrap().starts_with("Mert úgy szerette"));
        assert!(p[SECONDARY].as_str().unwrap().starts_with("For God so loved"));
        assert_eq!((p[REF1].as_str(), p[REF2].as_str()), (Some("János 3:16"), Some("John 3:16")));
        let r = a.run(Cmd::Scripture { q: "orok elete".into(), deep: true }).unwrap().0;
        assert_eq!(r["rows"][0]["ref"], "János 3:16");
        let r = a.run(Cmd::TurnChapter { book: 42, chapter: 3, forward: true }).unwrap().0;
        assert_eq!(r["nav"], json!([43, 1]), "the next chapter crosses into the next book");
        assert_eq!(a.run(Cmd::Suggest { q: "jan".into() }).unwrap().0[0], "János");
    }

    /// What one output shows: its text, or nothing when it is cleared.
    fn shows(a: &mut App, id: u32) -> String {
        let s = a.snapshot();
        let o = s["outputs"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap().clone();
        if o["cleared"] == true { String::new() } else { o["program"][LYRICS].as_str().unwrap().into() }
    }
    fn stage(a: &mut App) -> u32 {
        a.run(Cmd::AddStage).unwrap().0.as_u64().unwrap() as u32
    }

    #[test]
    fn the_output_being_edited_says_so() {
        let mut t = app("editing");
        let a = &mut t.0;
        let editing = |a: &mut App| a.snapshot()["outputs"][0]["editing"].clone();
        assert_eq!(editing(a), false);
        a.run(Cmd::Editing { id: Some(a.outputs[0].id) }).unwrap();
        assert_eq!(editing(a), true);
        a.run(Cmd::Editing { id: None }).unwrap();
        assert_eq!(editing(a), false);
    }

    #[test]
    fn settings_choose_primary_and_secondary_bibles() {
        let mut t = app("bibles");
        let a = &mut t.0;
        let bible = |id: &str, w: &str| Bible { id: id.into(), names: vec![String::new(); 66], custom: vec![String::new(); 66], verses: vec![((42, 3, 16), w.into())] };
        a.store.put_bibles(&[bible("A", "alfa"), bible("B", "béta"), bible("C", "gamma")]).unwrap();
        a.bibles = a.store.bibles().unwrap();
        a.live.pick_verse(&[(42, 3, 16)], 0);
        let p = program(a);
        assert_eq!((p[PRIMARY].as_str(), p[SECONDARY].as_str()), (Some("alfa"), Some("")));
        let mut settings = a.settings.clone();
        (settings.primary_bible, settings.secondary_bible) = ("B".into(), "A".into());
        a.run(Cmd::SetSettings { settings }).unwrap();
        let p = program(a);
        assert_eq!((p[PRIMARY].as_str(), p[SECONDARY].as_str(), p[REF1].as_str(), p[REF2].as_str()), (Some("béta"), Some("alfa"), Some("John 3:16"), Some("John 3:16")));
        // Not added in the settings: nothing there. Added: the text and its reference. A fourth needs no third.
        assert_eq!((p[THIRD].as_str(), p[REF3].as_str()), (Some(""), Some("")));
        let mut settings = a.settings.clone();
        settings.more_bibles = vec!["C".into(), "A".into()];
        a.run(Cmd::SetSettings { settings }).unwrap();
        let p = program(a);
        assert_eq!((p[THIRD].as_str(), p[REF3].as_str(), p[FOURTH].as_str(), p[REF4].as_str()), (Some("gamma"), Some("John 3:16"), Some("alfa"), Some("John 3:16")));
    }

    #[test]
    fn schedule_notes_follow_their_songs() {
        let mut t = app("notes");
        let a = &mut t.0;
        save(a, "Egy", "a").unwrap();
        save(a, "Kettő", "b").unwrap();
        let get = |a: &mut App, path: &str| a.http(path).map(|r| r.0);
        a.run(Cmd::SetSchedule { titles: vec!["Egy".into(), "Kettő".into(), "Egy".into()], notes: vec!["capo 2".into(), "".into(), "\tlassan\n".into()], row: None }).unwrap();
        assert_eq!((get(a, "/status_note/1").unwrap(), get(a, "/status_note/2").unwrap(), get(a, "/status_note/3").unwrap()), ("capo 2".into(), "".into(), "lassan".into()));
        // A rename keeps the notes, fewer songs than notes cuts them.
        a.run(Cmd::SaveSong { old: "Kettő".into(), title: "Két".into(), order: String::new(), text: "b".into(), replace: false }).unwrap();
        assert_eq!(a.schedule, ["Egy", "Két", "Egy"]);
        assert_eq!(a.notes, ["capo 2", "", "lassan"]);
        a.run(Cmd::SetSchedule { titles: vec!["Egy".into()], notes: vec!["capo 2".into(), "x".into()], row: None }).unwrap();
        assert_eq!(a.notes, ["capo 2"]);
        // Saved to a file and opened again, notes included.
        let file = std::env::temp_dir().join(format!("popont-notes-{}.txt", std::process::id()));
        a.export("schedule", &file).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "Egy\tcapo 2\n");
        a.run(Cmd::SetSchedule { titles: vec![], notes: vec![], row: None }).unwrap();
        a.run(Cmd::Import { kind: "schedule".into(), paths: vec![file.clone()], replace: true }).unwrap();
        assert_eq!((a.schedule.clone(), a.notes.clone()), (vec!["Egy".to_string()], vec!["capo 2".to_string()]));
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn repeated_slides_count_themselves() {
        let mut t = app("repeat");
        let a = &mut t.0;
        save(a, "Dal", "egy\n\negy\n\negy\n\nkettő\n\nkettő\n\nhárom").unwrap();
        a.run(Cmd::LoadSong { title: "Dal".into(), row: None }).unwrap();
        let get = |a: &mut App, path: &str| a.http(path).map(|r| r.0);
        let mut seen = vec![];
        for _ in 0..6 {
            a.run(Cmd::Next).unwrap();
            seen.push((program(a)[LYRICS].as_str().unwrap().to_string(), program(a)[REPEAT].as_str().unwrap().to_string(), get(a, "/status_repeat").unwrap()));
        }
        let want = [("egy", "1/3"), ("egy", "2/3"), ("egy", "3/3"), ("kettő", "1/2"), ("kettő", "2/2"), ("három", "")];
        for (got, (words, count)) in seen.iter().zip(want) {
            assert_eq!((got.0.as_str(), got.1.as_str(), got.2.as_str()), (words, count, count));
        }
        // Without the total only the number shows.
        let mut outputs = a.outputs.clone();
        outputs[0].layers[REPEAT].total = false;
        a.run(Cmd::SetOutputs { outputs }).unwrap();
        a.run(Cmd::Pick { i: 1 }).unwrap();
        assert_eq!(program(a)[REPEAT], "2");
        // A layout saved before the counter existed gets it.
        let mut old = Output::new(1, "Old");
        old.layers.pop();
        let mut outputs = a.outputs.clone();
        outputs[0] = old;
        a.run(Cmd::SetOutputs { outputs }).unwrap();
        assert_eq!(a.outputs[0].layers.len(), LAYERS);
    }

    #[test]
    fn an_output_on_a_monitor_takes_its_pixel_size() {
        let mut t = app("pixels");
        let a = &mut t.0;
        let screen = Target::Monitor { name: "TV".into(), x: 0, y: 0, w: 1280, h: 800 };
        assert!(a.set_screens(vec![screen.clone()], vec![(2560, 1600)]).unwrap());
        let mut outputs = a.outputs.clone();
        outputs[0].target = screen.clone();
        a.run(Cmd::SetOutputs { outputs }).unwrap();
        let o = &a.outputs[0];
        assert_eq!((o.w, o.h), (2560, 1600));
        assert_eq!((o.layers[LYRICS].x, o.layers[LYRICS].w, o.layers[LYRICS].size), (160, 2240, 101));
        // The same monitor at another resolution.
        assert!(a.set_screens(vec![screen], vec![(1280, 800)]).unwrap());
        assert_eq!((a.outputs[0].w, a.outputs[0].h), (1280, 800));
    }

    #[test]
    fn a_missing_monitor_leaves_its_output_untouched() {
        let mut t = app("missing");
        let a = &mut t.0;
        let tv = Target::Monitor { name: "TV".into(), x: 0, y: 0, w: 1920, h: 1080 };
        a.set_screens(vec![tv.clone()], vec![(1920, 1080)]).unwrap();
        let mut outputs = a.outputs.clone();
        outputs[0].target = tv.clone();
        a.run(Cmd::SetOutputs { outputs }).unwrap();
        let before = serde_json::to_string(&a.outputs[0]).unwrap();
        // Unplugged: the laptop screen has the same place and size but is not the TV.
        let laptop = Target::Monitor { name: "Built-in".into(), x: 0, y: 0, w: 1920, h: 1080 };
        a.set_screens(vec![laptop], vec![(2880, 1800)]).unwrap();
        a.set_screens(vec![], vec![]).unwrap();
        assert_eq!(serde_json::to_string(&a.outputs[0]).unwrap(), before);
    }

    #[test]
    fn clear_and_output_changes_leave_stage_displays_alone() {
        let mut t = app("stage");
        let a = &mut t.0;
        save(a, "Dal", "egy\n\nkettő").unwrap();
        let (one, two) = (stage(a), stage(a));
        for id in [one, two] {
            a.run(Cmd::StageOpen { id, open: true }).unwrap();
        }
        a.run(Cmd::LoadSong { title: "Dal".into(), row: None }).unwrap();
        a.run(Cmd::Next).unwrap();
        assert_eq!((shows(a, 1), shows(a, one), shows(a, two)), ("egy".into(), "egy".into(), "egy".into()));

        // Clear, from the button or the Web control, is for normal outputs only.
        assert!(!a.run(Cmd::Clear { on: None }).unwrap().1.windows);
        assert_eq!((shows(a, 1), shows(a, one), shows(a, two)), ("".into(), "egy".into(), "egy".into()));
        a.run(Cmd::Next).unwrap();
        assert_eq!((shows(a, 1), shows(a, one)), ("".into(), "kettő".into()));
        a.http("/clear_off");

        // The fade time reaches the output windows as soon as it is saved.
        let settings = crate::model::Settings { clear_fade: 1.5, ..a.settings.clone() };
        assert!(a.run(Cmd::SetSettings { settings }).unwrap().1.live);
        assert_eq!(a.snapshot()["fade"], 1.5);

        let open = |a: &App| a.open_outputs().iter().map(|o| o.id).collect::<Vec<_>>();
        a.run(Cmd::StageOpen { id: two, open: false }).unwrap();
        assert_eq!(open(a), [1, one]);

        // Editing a normal output leaves each Stage Display as it was.
        let mut outputs = a.outputs.clone();
        outputs[0].target = Target::Window;
        a.run(Cmd::SetOutputs { outputs }).unwrap();
        assert_eq!((open(a), shows(a, one)), (vec![1, one], "kettő".into()));

        assert!(a.run(Cmd::StageOpen { id: 1, open: false }).is_err(), "a normal output is not a Stage Display");
        let only_stage: Vec<Output> = a.outputs.iter().filter(|o| o.stage).cloned().collect();
        assert!(a.run(Cmd::SetOutputs { outputs: only_stage }).is_err());
    }

    #[test]
    fn a_layout_without_stage_displays_keeps_them() {
        let mut t = app("layout");
        let file = t.1.join("old.json");
        let a = &mut t.0;
        let id = stage(a);
        std::fs::write(&file, serde_json::to_string(&[Output::new(id, "Projector")]).unwrap()).unwrap();
        a.run(Cmd::Import { kind: "layout".into(), paths: vec![file], replace: true }).unwrap();
        let names: Vec<&str> = a.outputs.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(names, ["Projector", "Stage 1"]);
        assert_eq!(a.outputs.iter().find(|o| o.stage).unwrap().id, id);
        assert_ne!(a.outputs[0].id, id);
    }

    #[test]
    fn companion_controls_the_service() {
        let mut t = app("companion");
        let a = &mut t.0;
        a.run(Cmd::Import { kind: "bible".into(), paths: vec![fixture("AAHun.xml")], replace: true }).unwrap();
        save(a, "Őrizz Uram", "egy\n\nkettő").unwrap();
        a.run(Cmd::SetSchedule { titles: vec!["Őrizz Uram".into()], notes: vec![], row: None }).unwrap();
        stage(a);
        let get = |a: &mut App, path: &str| a.http(path).map(|r| r.0);
        let ok = Some("OK".to_string());

        assert_eq!(get(a, "/open_song/orizz%20uram"), ok);
        assert_eq!(get(a, "/slide/2"), ok);
        assert_eq!((get(a, "/status_slide").unwrap(), get(a, "/status_text").unwrap()), ("2/2".into(), "kettő".into()));
        assert_eq!(get(a, "/status_schedule/1").unwrap(), "Őrizz Uram");
        for path in ["/slide/0", "/slide/3", "/song/2", "/open_song/nincs", "/verse/xyz", "/stage/2/open", "/stage/1/delete", "/next/1", "/", ""] {
            assert_eq!(get(a, path), None, "{path}");
        }

        // A verse from Companion leaves the list the operator is looking at alone.
        a.run(Cmd::Scripture { q: "Jn 3:16".into(), deep: false }).unwrap();
        let listed = a.results.clone();
        assert_eq!(get(a, "/verse/J%C3%A1nos%203:1"), ok);
        assert_eq!(get(a, "/status_song").unwrap(), "János 3:1");
        assert_eq!(a.results, listed);
        assert_eq!(get(a, "/lyrics"), ok);

        assert!(a.http("/stage/1/open").unwrap().1.windows);
        assert_eq!(get(a, "/stage/1/status_open").unwrap(), "1");
        assert_eq!(get(a, "/stage/1/clear_on"), None, "a Stage Display cannot be cleared");
        a.http("/stage/1/close");
        assert_eq!(get(a, "/stage/1/status_open").unwrap(), "0");

        // A normal output can be hidden, so another program's window is on top, and shown again. Stage Displays have their own.
        let shown = |a: &App| a.open_outputs().iter().filter(|o| !o.stage).count();
        let before = shown(a);
        assert!(a.http("/output/1/hide").unwrap().1.windows);
        assert_eq!((get(a, "/output/1/status_hidden").unwrap(), shown(a)), ("1".into(), before - 1));
        a.http("/output/1/show");
        assert_eq!((get(a, "/output/1/status_hidden").unwrap(), shown(a)), ("0".into(), before));
        a.http("/output/1/toggle");
        assert_eq!(get(a, "/output/1/status_hidden").unwrap(), "1");
        a.http("/output/1/toggle");
        assert_eq!(get(a, "/output/1/status_hidden").unwrap(), "0");
        assert_eq!(get(a, "/output/9/hide"), None);

        // Everything listed in the settings answers.
        for (address, _) in ADDRESSES.iter().flat_map(|g| g.1) {
            let path = address.replace("/N", "/1").replace("TITLE", "Őrizz Uram").replace("REFERENCE", "Jn 3:16");
            assert!(get(a, &path).is_some(), "{address}");
        }
    }

    #[test]
    fn titles_are_never_overwritten_silently() {
        let mut t = app("titles");
        let a = &mut t.0;
        save(a, "Dal", "egy").unwrap();
        assert_eq!(save(a, " Dal ", "kettő").unwrap_err(), "exists");
        assert!(save(a, "Üres", " \n ").is_err());
        assert_eq!(a.live.song.title, "", "saving a new song does not open it");
        a.run(Cmd::SetSchedule { titles: vec!["Dal".into()], notes: vec![], row: None }).unwrap();
        a.run(Cmd::SaveSong { old: "Dal".into(), title: "Új".into(), order: "".into(), text: "egy".into(), replace: false }).unwrap();
        assert_eq!((a.schedule.clone(), a.songs.len()), (vec!["Új".to_string()], 1));
    }

    #[test]
    fn easyworship_import() {
        let mut t = app("ew");
        let a = &mut t.0;
        save(a, "Áldott légy Uram", "saját").unwrap();
        let import = |a: &mut App, replace| a.run(Cmd::Import { kind: "easyworship".into(), paths: vec![fixture("ew_normal/Songs.db")], replace }).unwrap().0;
        assert_eq!(import(a, false), "Imported 5 songs. Skipped 1 without lyrics.");
        assert_eq!(a.song("Áldott légy Uram").unwrap().blocks[0].text, "saját");
        assert!(a.song("Áldott légy Uram (2)").is_some());
        assert_eq!(a.song("EW Hex Dal").unwrap().blocks[0].text, "Hálás vagyok, őszinte ű tisztelet\nmásodik sor");
        assert_eq!(a.song("EW Hex Dal").unwrap().blocks[2].tag, "p1");
        import(a, true);
        assert_eq!(a.songs.len(), 6);
        assert!(a.song("Áldott légy Uram").unwrap().blocks[0].text.starts_with("DUPLICATE"));
    }

    #[test]
    fn a_wrong_file_changes_nothing() {
        let mut t = app("wrong");
        let a = &mut t.0;
        save(a, "Dal", "egy").unwrap();
        for kind in ["library", "layout", "bible", "easyworship"] {
            assert!(a.run(Cmd::Import { kind: kind.into(), paths: vec![fixture("qt.json")], replace: true }).is_err(), "{kind}");
        }
        assert_eq!((a.songs.len(), a.outputs.len()), (1, 1));
        let file = t.1.join("x.ppdb");
        let a = &mut t.0;
        a.run(Cmd::Export { kind: "library".into(), path: file.clone() }).unwrap();
        a.run(Cmd::WipeSongs).unwrap();
        assert_eq!(a.songs.len(), 0);
        a.run(Cmd::Import { kind: "library".into(), paths: vec![file], replace: true }).unwrap();
        assert_eq!(a.songs.len(), 1);
    }

    /// Run by hand with a copy of a real library: POPONT_LIB=/copy.ppdb cargo test --release big -- --ignored --nocapture
    #[test]
    #[ignore]
    fn big_library() {
        let mut t = app("big");
        let a = &mut t.0;
        let time = |what: &str, f: &mut dyn FnMut() -> String| {
            let t = std::time::Instant::now();
            let r = f();
            println!("{what}: {:?} {r}", t.elapsed());
        };
        let lib = PathBuf::from(std::env::var_os("POPONT_LIB").unwrap());
        time("import", &mut || a.run(Cmd::Import { kind: "library".into(), paths: vec![lib.clone()], replace: true }).unwrap().0.to_string());
        time("song search", &mut || a.run(Cmd::SearchSongs { q: "szent".into() }).unwrap().0.as_array().unwrap().len().to_string());
        time("typo search", &mut || a.run(Cmd::SearchSongs { q: "dicsoseg kiraly".into() }).unwrap().0.as_array().unwrap().len().to_string());
        time("bible text", &mut || a.run(Cmd::Scripture { q: "szeretet".into(), deep: true }).unwrap().0["rows"].as_array().map_or(0, Vec::len).to_string());
        time("state", &mut || a.run(Cmd::State).unwrap().0["songs"].as_array().unwrap().len().to_string());
        time("save song", &mut || format!("{:?}", save(a, "Próba", "egy")));
        for q in ["Jn 3:16", "Máté 5:3", "Zsolt 23:1", "1 Kor 13:4"] {
            time(q, &mut || a.run(Cmd::Scripture { q: q.into(), deep: false }).unwrap().0["label"].to_string());
        }
        let out = t.1.join("out.ppdb");
        let a = &mut t.0;
        let before = (a.songs.clone(), a.store.all_verses(&a.bibles[0].id).unwrap());
        time("export", &mut || a.run(Cmd::Export { kind: "library".into(), path: out.clone() }).unwrap().0.to_string());
        a.run(Cmd::WipeSongs).unwrap();
        a.run(Cmd::Import { kind: "library".into(), paths: vec![out.clone()], replace: true }).unwrap();
        assert!(before == (a.songs.clone(), a.store.all_verses(&a.bibles[0].id).unwrap()), "export and import must give the same library");
    }
}
