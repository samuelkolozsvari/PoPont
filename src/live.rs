//! What is loaded and what is on air. No window, file or network code here.
use crate::model::{Block, VerseKey};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Song,
    Bible,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cue {
    /// `next`: the next slide, None on the last one.
    /// `instrumental`: hidden on the normal outputs; `text` is empty, the comment stays in the app.
    /// `coming`: during an instrumental, the next slide with words. The Stage Displays already show it.
    /// `again`: which time this slide is sung, and how many times, when identical slides follow each other.
    Slide { title: String, i: usize, text: String, instrumental: bool, coming: Option<Box<Cue>>, next: Option<Block>, again: Option<(usize, usize)> },
    Verse(VerseKey),
}

/// A list the operator steps through: the slides of a song, or the verses of a chapter.
#[derive(Debug, Default)]
pub struct Deck {
    pub title: String,
    pub slides: Vec<Block>,
    cues: Vec<Cue>,
    /// Last one that went on air.
    pub shown: Option<usize>,
}

#[derive(Debug, Default)]
pub struct Live {
    pub song: Deck,
    pub bible: Deck,
    /// The list that next and previous move through.
    pub active: Kind,
    pub program: Option<Cue>,
    /// What was on air before an instrumental: the normal outputs fade it out, as Clear does.
    pub fading: Option<Cue>,
    /// Blanks the normal outputs, never the Stage Displays.
    pub cleared: bool,
}

impl Live {
    fn deck(&mut self) -> &mut Deck {
        match self.active {
            Kind::Song => &mut self.song,
            Kind::Bible => &mut self.bible,
        }
    }

    fn cues(title: &str, slides: &[Block]) -> Vec<Cue> {
        let mut again = vec![];
        let mut start = 0;
        while start < slides.len() {
            let words = slides[start].text.trim();
            let end = start + slides[start..].iter().take_while(|b| !words.is_empty() && !b.instrumental() && b.text.trim() == words).count().max(1);
            again.extend((start..end).map(|k| (end - start > 1).then_some((k - start + 1, end - start))));
            start = end;
        }
        let cue = |(i, b): (usize, &Block)| Cue::Slide {
            title: title.into(),
            i,
            text: if b.instrumental() { String::new() } else { b.text.clone() },
            instrumental: b.instrumental(),
            coming: None,
            next: slides.get(i + 1).cloned(),
            again: again[i],
        };
        let mut cues: Vec<Cue> = slides.iter().enumerate().map(cue).collect();
        let mut words = None;
        for c in cues.iter_mut().rev() {
            match c {
                Cue::Slide { instrumental: true, coming, .. } => *coming = words.clone(),
                c => words = Some(Box::new(c.clone())),
            }
        }
        cues
    }

    pub fn load_song(&mut self, title: &str, slides: Vec<Block>) {
        self.active = Kind::Song;
        let cues = Self::cues(title, &slides);
        let kept = self.song.shown.filter(|&i| title == self.song.title && i < cues.len());
        // Coming back to the song that is still on air picks up where it was.
        let playing = match &self.program {
            Some(c @ Cue::Slide { i, .. }) if cues.get(*i) == Some(c) => Some(*i),
            _ => None,
        };
        self.song = Deck { title: title.into(), slides, cues, shown: kept.or(playing) };
    }

    /// The song on air was saved in the editor: its slide shows the new words at once.
    /// `tag` is the part that was on air. When another part is in its place now, the words stay as they were.
    pub fn edited(&mut self, title: &str, slides: &[Block], tag: Option<String>) {
        let Some(Cue::Slide { title: old, i, .. }) = &mut self.program else { return };
        *old = title.into();
        let i = *i;
        if tag.is_some() && slides.get(i).map(|b| &b.tag) == tag.as_ref() {
            self.program = Some(Self::cues(title, slides).swap_remove(i));
        }
    }

    pub fn pick_verse(&mut self, keys: &[VerseKey], i: usize) {
        let cues: Vec<Cue> = keys.iter().copied().map(Cue::Verse).collect();
        if self.bible.cues != cues {
            self.bible = Deck { cues, ..Deck::default() };
        }
        self.pick(Kind::Bible, i);
    }

    /// A click shows the slide at once.
    pub fn pick(&mut self, kind: Kind, i: usize) {
        self.active = kind;
        self.show(i);
    }

    pub fn next(&mut self) {
        let i = self.deck().shown.map_or(0, |i| i + 1);
        self.show(i);
    }

    pub fn prev(&mut self) {
        if let Some(i) = self.deck().shown.and_then(|i| i.checked_sub(1)) {
            self.show(i);
        }
    }

    fn show(&mut self, i: usize) {
        let deck = self.deck();
        let Some(cue) = deck.cues.get(i).cloned() else { return };
        deck.shown = Some(i);
        let instrumental = |c: &Option<Cue>| matches!(c, Some(Cue::Slide { instrumental: true, .. }));
        let before = self.program.replace(cue);
        if instrumental(&self.program) && !instrumental(&before) {
            self.fading = before;
        }
    }

    pub fn on_air(&self, deck: &Deck) -> Option<usize> {
        deck.shown.filter(|&i| deck.cues.get(i) == self.program.as_ref())
    }

    pub fn verse_at(&self, i: Option<usize>) -> Option<VerseKey> {
        match self.bible.cues.get(i?) {
            Some(Cue::Verse(k)) => Some(*k),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn song(n: usize) -> Vec<Block> {
        (1..=n).map(|i| Block { tag: format!("v{i}"), text: format!("t{i}") }).collect()
    }
    fn air(l: &Live) -> String {
        match &l.program {
            None => "-".into(),
            Some(Cue::Slide { title, text, next, .. }) => format!("{title}/{text}/{}", next.as_ref().map_or("", |b| &b.text)),
            Some(Cue::Verse((b, c, v))) => format!("{b} {c}:{v}"),
        }
    }

    #[test]
    fn direct_mode_works_like_the_old_app() {
        let mut l = Live::default();
        l.load_song("A", song(3));
        assert_eq!(air(&l), "-", "loading a song shows nothing");
        l.prev();
        assert_eq!(air(&l), "-");
        l.next();
        assert_eq!(air(&l), "A/t1/t2");
        l.pick(Kind::Song, 2);
        l.next(); // end of the song
        assert_eq!(air(&l), "A/t3/");
        l.load_song("B", song(2));
        assert_eq!(air(&l), "A/t3/");
        assert_eq!(l.on_air(&l.song), None);
        l.load_song("A", song(3));
        assert_eq!(l.on_air(&l.song), Some(2));
        l.load_song("B", song(2));
        l.next();
        assert_eq!(air(&l), "B/t1/t2");
    }

    #[test]
    fn scripture_and_back_to_the_song() {
        let mut l = Live::default();
        l.load_song("A", song(3));
        l.next();
        l.pick_verse(&[(42, 3, 16), (42, 3, 17)], 0);
        l.next();
        assert_eq!(air(&l), "42 3:17");
        l.next(); // end of the chapter
        assert_eq!(air(&l), "42 3:17");
        l.active = Kind::Song;
        l.next();
        assert_eq!(air(&l), "A/t2/t3");
        l.pick_verse(&[(42, 3, 16), (42, 3, 17)], 0);
        l.pick(Kind::Song, 1); // B-22: the same slide again must work
        assert_eq!(air(&l), "A/t2/t3");
    }

    #[test]
    fn saving_an_edit_keeps_the_place() {
        let mut l = Live::default();
        l.load_song("A", song(3));
        l.pick(Kind::Song, 1);
        l.load_song("A", song(3));
        l.next();
        assert_eq!(air(&l), "A/t3/");
    }
}
