use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub tag: String,
    pub text: String,
}

impl Block {
    /// A slide without words. Its text is a comment for the operator and must never reach an output.
    pub fn instrumental(&self) -> bool {
        self.tag.strip_prefix('i').is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit()))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Song {
    pub title: String,
    /// Optional play order, for example "v1 c1 v2 c1". Empty means the order of the blocks.
    pub order: String,
    pub blocks: Vec<Block>,
}

/// Book is 0-based (Genesis = 0), chapter and verse are 1-based.
pub type VerseKey = (u8, u16, u16);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bible {
    pub id: String,
    pub names: Vec<String>,
    pub custom: Vec<String>,
    pub verses: Vec<(VerseKey, String)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layer {
    pub visible: bool,
    pub bible: String,
    pub seconds: bool,
    /// Clock only: 12-hour time, with or without AM / PM.
    pub h12: bool,
    pub ampm: bool,
    /// Repeat counter only: "2/3" instead of "2".
    pub total: bool,
    /// Colour of a box behind the text; empty for none.
    pub plate: String,
    pub radius: i32,
    pub font: String,
    pub size: i32,
    pub weight: i32,
    pub h_align: String,
    pub v_align: String,
    pub caps: bool,
    pub compact: bool,
    pub color: String,
    pub stroke: i32,
    pub shadow: bool,
    pub blur: i32,
    pub opacity: i32,
    pub dx: i32,
    pub dy: i32,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Default for Layer {
    fn default() -> Self {
        Layer {
            visible: true,
            bible: String::new(),
            seconds: true,
            h12: false,
            ampm: false,
            total: true,
            plate: String::new(),
            radius: 0,
            font: "Arial".into(),
            size: 58,
            weight: 400,
            h_align: "center".into(),
            v_align: "middle".into(),
            caps: false,
            compact: false,
            color: "#ffffff".into(),
            stroke: 0,
            shadow: false,
            blur: 10,
            opacity: 220,
            dx: 3,
            dy: 3,
            x: 120,
            y: 120,
            w: 1680,
            h: 290,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Target {
    Off,
    Window,
    /// Remembered by name, position and size: screen numbers change when a cable is unplugged.
    Monitor { name: String, x: i32, y: i32, w: i32, h: i32 },
}

pub const PRIMARY: usize = 0;
pub const SECONDARY: usize = 1;
pub const REF1: usize = 2;
pub const REF2: usize = 3;
pub const LYRICS: usize = 4;
pub const NEXT: usize = 5;
pub const CLOCK: usize = 6;
/// Fills in only while a slide repeats the one before it, so the singers know which time they are on.
pub const REPEAT: usize = 7;
/// A third translation, for a third language, with its reference.
pub const THIRD: usize = 8;
pub const REF3: usize = 9;
/// More translations, added in the settings: THIRD + 2n and REF3 + 2n for n = 0, 1.
#[allow(dead_code)] // reached as THIRD + 2n and REF3 + 2n
pub const FOURTH: usize = 10;
#[allow(dead_code)]
pub const REF4: usize = 11;
pub const LAYERS: usize = 12;
pub const MORE: usize = 2;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Output {
    pub id: u32,
    pub name: String,
    /// A Stage Display: for the people on stage. It is never cleared.
    #[serde(default)]
    pub stage: bool,
    pub target: Target,
    /// Canvas size the layers are laid out on. It is scaled to whatever screen shows it.
    pub w: i32,
    pub h: i32,
    pub bg: String,
    /// In the order of the constants above; the clock is last and the page fills it in itself.
    pub layers: Vec<Layer>,
}

impl Output {
    pub fn new(id: u32, name: &str) -> Self {
        let l = |y, h, size| Layer { y, h, size, ..Layer::default() };
        Output {
            id,
            name: name.into(),
            stage: false,
            target: Target::Off,
            w: 1920,
            h: 1080,
            bg: "#0047bb".into(),
            layers: vec![
                l(120, 340, 58),
                l(480, 340, 58),
                l(840, 80, 44),
                l(930, 80, 44),
                Layer { weight: 700, ..l(240, 480, 76) },
                Layer { color: "#aaaaaa".into(), ..l(760, 240, 48) },
                Layer { visible: false, weight: 700, h_align: "right".into(), v_align: "bottom".into(), x: 1400, w: 480, ..l(940, 110, 48) },
                Layer { color: "#ffd54a".into(), weight: 700, h_align: "right".into(), v_align: "top".into(), x: 1400, w: 400, ..l(60, 160, 96) },
                Layer { visible: false, ..l(480, 340, 58) },
                Layer { visible: false, ..l(1010, 60, 36) },
                Layer { visible: false, ..l(480, 340, 58) },
                Layer { visible: false, ..l(1010, 60, 36) },
            ],
        }
    }

    /// Layouts saved before a layer existed get it, in its default place.
    pub fn pad_layers(&mut self) {
        let fresh = Output::new(self.id, "").layers;
        for l in fresh.into_iter().skip(self.layers.len()) {
            self.layers.push(l);
        }
    }

    /// Moves the layout onto a canvas of another size; text keeps its shape. False when nothing changed.
    pub fn resize(&mut self, w: i32, h: i32) -> bool {
        if (self.w, self.h) == (w, h) || w < 100 || h < 100 {
            return false;
        }
        let (sx, sy) = (w as f64 / self.w as f64, h as f64 / self.h as f64);
        let by = |v: i32, k: f64| (v as f64 * k).round() as i32;
        for l in &mut self.layers {
            (l.x, l.w, l.y, l.h) = (by(l.x, sx), by(l.w, sx), by(l.y, sy), by(l.h, sy));
            let k = sx.min(sy);
            (l.size, l.stroke, l.blur, l.dx, l.dy, l.radius) = (by(l.size, k), by(l.stroke, k), by(l.blur, k), by(l.dx, k), by(l.dy, k), by(l.radius, k));
        }
        (self.w, self.h) = (w, h);
        true
    }

    /// Black, with large text, the next lyrics and a clock.
    pub fn stage(id: u32, name: &str) -> Self {
        let mut o = Output { stage: true, bg: "#000000".into(), ..Output::new(id, name) };
        let place = |l: &mut Layer, y, h, size| (l.y, l.h, l.size) = (y, h, size);
        place(&mut o.layers[PRIMARY], 60, 720, 80);
        place(&mut o.layers[REF1], 800, 80, 48);
        place(&mut o.layers[LYRICS], 60, 620, 90);
        place(&mut o.layers[NEXT], 700, 240, 56);
        o.layers[SECONDARY].visible = false;
        o.layers[REF2].visible = false;
        o.layers[CLOCK].visible = true;
        o
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub light: bool,
    pub search_bible: String,
    /// Translation of the primary text and Reference 1, and of the secondary text and Reference 2, unless an output's layer picks its own.
    pub primary_bible: String,
    pub secondary_bible: String,
    /// Translations added after the primary and secondary one, at most `MORE`.
    pub more_bibles: Vec<String>,
    pub api_port: u16,
    /// false: only this computer may use the Web control server.
    pub api_lan: bool,
    /// Seconds the outputs take to fade when cleared or shown again.
    pub clear_fade: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { light: false, search_bible: String::new(), primary_bible: String::new(), secondary_bible: String::new(), more_bibles: vec![], api_port: 8100, api_lan: true, clear_fade: 0.2 }
    }
}

pub const BOOKS: [&str; 66] = [
    "Genesis", "Exodus", "Leviticus", "Numbers", "Deuteronomy", "Joshua", "Judges", "Ruth", "1 Samuel", "2 Samuel",
    "1 Kings", "2 Kings", "1 Chronicles", "2 Chronicles", "Ezra", "Nehemiah", "Esther", "Job", "Psalms", "Proverbs",
    "Ecclesiastes", "Song of Solomon", "Isaiah", "Jeremiah", "Lamentations", "Ezekiel", "Daniel", "Hosea", "Joel",
    "Amos", "Obadiah", "Jonah", "Micah", "Nahum", "Habakkuk", "Zephaniah", "Haggai", "Zechariah", "Malachi", "Matthew",
    "Mark", "Luke", "John", "Acts", "Romans", "1 Corinthians", "2 Corinthians", "Galatians", "Ephesians", "Philippians",
    "Colossians", "1 Thessalonians", "2 Thessalonians", "1 Timothy", "2 Timothy", "Titus", "Philemon", "Hebrews",
    "James", "1 Peter", "2 Peter", "1 John", "2 John", "3 John", "Jude", "Revelation",
];

/// Hungarian names and usual abbreviations, plus English abbreviations that are not prefixes of the name.
pub const ALIASES: [&str; 66] = [
    "1 Mózes|1 Móz|Ter", "2 Mózes|2 Móz|Kiv", "3 Mózes|3 Móz|Lev", "4 Mózes|4 Móz|Szám", "5 Mózes|5 Móz|MTörv|Dt",
    "Józsué|Józs", "Bírák|Bír", "Ruth|Rut", "1 Sámuel|1 Sám", "2 Sámuel|2 Sám",
    "1 Királyok|1 Kir", "2 Királyok|2 Kir", "1 Krónikák|1 Krón", "2 Krónikák|2 Krón", "Ezsdrás|Ezsd", "Nehémiás|Neh",
    "Eszter|Eszt", "Jób", "Zsoltárok|Zsoltár|Zsolt|Zs", "Példabeszédek|Péld",
    "Prédikátor|Préd", "Énekek éneke|Énekek|Én", "Ézsaiás|Ézs|Iz", "Jeremiás|Jer", "Jeremiás siralmai|Siralmak|JSir|Sir",
    "Ezékiel|Ez", "Dániel|Dán", "Hóseás|Hós|Oz", "Jóel|Jóel",
    "Ámósz|Ámós|Ám", "Abdiás|Abd", "Jónás|Jón", "Mikeás|Mik", "Náhum|Náh", "Habakuk|Hab", "Zofóniás|Sofóniás|Zof|Sof",
    "Haggeus|Aggeus|Hag", "Zakariás|Zak", "Malakiás|Mal", "Máté|Mát|Mt",
    "Márk|Már|Mk", "Lukács|Luk|Lk", "János|Ján|Jn", "Apostolok cselekedetei|Cselekedetek|ApCsel|Csel", "Róma|Rómaiak|Róm",
    "1 Korinthus|1 Korintus|1 Kor", "2 Korinthus|2 Korintus|2 Kor", "Galata|Galaták|Gal", "Efezus|Efézus|Ef", "Filippi|Fil",
    "Kolossé|Kolossze|Kol", "1 Thesszalonika|1 Thessz|1 Tessz", "2 Thesszalonika|2 Thessz|2 Tessz", "1 Timóteus|1 Tim",
    "2 Timóteus|2 Tim", "Titusz|Tit", "Filemon|Filem", "Zsidók|Zsidókhoz|Zsid",
    "Jakab|Jak", "1 Péter|1 Pét|1 Pt", "2 Péter|2 Pét|2 Pt", "1 János|1 Ján|1 Jn", "2 János|2 Ján|2 Jn", "3 János|3 Ján|3 Jn",
    "Júdás|Júd", "Jelenések|Jel",
];
