//! The database. Every change is one transaction, and risky changes copy the file first.
use crate::import::Result;
use crate::model::*;
use crate::text::fold;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Serialize, de::DeserializeOwned};
use std::path::{Path, PathBuf};

pub struct Store {
    db: Connection,
    dir: PathBuf,
}

fn err(e: rusqlite::Error) -> String {
    format!("Database error: {e}")
}

impl Store {
    pub fn open(dir: &Path) -> Result<Store> {
        std::fs::create_dir_all(dir.join("backups")).map_err(|e| e.to_string())?;
        let db = Connection::open(dir.join("popont.db")).map_err(err)?;
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS song(title TEXT PRIMARY KEY, play_order TEXT NOT NULL, blocks TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS bible(id TEXT PRIMARY KEY, names TEXT NOT NULL, custom TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS verse(bible TEXT, book INT, chapter INT, verse INT, text TEXT NOT NULL, folded TEXT NOT NULL,
                 PRIMARY KEY(bible, book, chapter, verse)) WITHOUT ROWID;
             CREATE TABLE IF NOT EXISTS setting(key TEXT PRIMARY KEY, value TEXT NOT NULL);
             PRAGMA user_version = 1;",
        )
        .map_err(err)?;
        Ok(Store { db, dir: dir.into() })
    }

    /// Copies the whole database to backups/ and keeps the newest 20 copies.
    pub fn backup(&self, reason: &str) -> Result<String> {
        let stamp: String = self.db.query_row("SELECT strftime('%Y-%m-%d_%H%M%f', 'now', 'localtime')", [], |r| r.get(0)).map_err(err)?;
        let name = format!("{}_{reason}.db", stamp.replace('.', ""));
        let dir = self.dir.join("backups");
        self.db.execute("VACUUM INTO ?1", [dir.join(&name).to_string_lossy()]).map_err(err)?;
        let mut old: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "db")).collect();
        old.sort();
        for p in old.iter().rev().skip(20) {
            let _ = std::fs::remove_file(p);
        }
        Ok(name)
    }

    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let v: String = self.db.query_row("SELECT value FROM setting WHERE key = ?1", [key], |r| r.get(0)).optional().ok()??;
        serde_json::from_str(&v).ok()
    }

    pub fn set<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        let v = serde_json::to_string(value).map_err(|e| e.to_string())?;
        self.db.execute("INSERT OR REPLACE INTO setting VALUES(?1, ?2)", [key, &v]).map(drop).map_err(err)
    }

    pub fn songs(&self) -> Result<Vec<Song>> {
        let mut q = self.db.prepare("SELECT title, play_order, blocks FROM song").map_err(err)?;
        let rows = q
            .query_map([], |r| Ok(Song { title: r.get(0)?, order: r.get(1)?, blocks: serde_json::from_str(&r.get::<_, String>(2)?).unwrap_or_default() }))
            .map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)
    }

    /// Removes `remove`, then writes `add`, or does neither.
    pub fn change_songs(&mut self, remove: &[String], add: &[Song]) -> Result<()> {
        let tx = self.db.transaction().map_err(err)?;
        for t in remove {
            tx.execute("DELETE FROM song WHERE title = ?1", [t]).map_err(err)?;
        }
        for s in add {
            let blocks = serde_json::to_string(&s.blocks).map_err(|e| e.to_string())?;
            tx.execute("INSERT OR REPLACE INTO song VALUES(?1, ?2, ?3)", [&s.title, &s.order, &blocks]).map_err(err)?;
        }
        tx.commit().map_err(err)
    }

    /// A translation that is imported again keeps the book names the user gave it.
    pub fn put_bibles(&mut self, bibles: &[Bible]) -> Result<()> {
        let tx = self.db.transaction().map_err(err)?;
        for b in bibles {
            let old: Option<String> = tx.query_row("SELECT custom FROM bible WHERE id = ?1", [&b.id], |r| r.get(0)).optional().map_err(err)?;
            let custom = match old {
                Some(old) if b.custom.iter().all(String::is_empty) => old,
                _ => serde_json::to_string(&b.custom).map_err(|e| e.to_string())?,
            };
            let names = serde_json::to_string(&b.names).map_err(|e| e.to_string())?;
            tx.execute("INSERT OR REPLACE INTO bible VALUES(?1, ?2, ?3)", [&b.id, &names, &custom]).map_err(err)?;
            tx.execute("DELETE FROM verse WHERE bible = ?1", [&b.id]).map_err(err)?;
            let mut q = tx.prepare("INSERT OR REPLACE INTO verse VALUES(?1, ?2, ?3, ?4, ?5, ?6)").map_err(err)?;
            for ((book, chapter, verse), text) in &b.verses {
                q.execute(params![b.id, book, chapter, verse, text, fold(text)]).map_err(err)?;
            }
        }
        tx.commit().map_err(err)
    }

    /// Translations without their verses.
    pub fn bibles(&self) -> Result<Vec<Bible>> {
        let mut q = self.db.prepare("SELECT id, names, custom FROM bible ORDER BY id").map_err(err)?;
        let list = |s: String| serde_json::from_str(&s).unwrap_or_default();
        let rows = q.query_map([], |r| Ok(Bible { id: r.get(0)?, names: list(r.get(1)?), custom: list(r.get(2)?), verses: vec![] })).map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)
    }

    pub fn set_custom_names(&self, id: &str, names: &[String]) -> Result<()> {
        let v = serde_json::to_string(names).map_err(|e| e.to_string())?;
        self.db.execute("UPDATE bible SET custom = ?2 WHERE id = ?1", [id, &v]).map(drop).map_err(err)
    }

    pub fn all_verses(&self, id: &str) -> Result<Vec<(VerseKey, String)>> {
        self.verses("SELECT book, chapter, verse, text FROM verse WHERE bible = ?1", params![id])
    }

    pub fn chapter(&self, id: &str, book: u8, chapter: u16) -> Result<Vec<(VerseKey, String)>> {
        self.verses("SELECT book, chapter, verse, text FROM verse WHERE bible = ?1 AND book = ?2 AND chapter = ?3 ORDER BY verse", params![id, book, chapter])
    }

    /// The chapter after (or before) this one, crossing into the neighbouring book.
    pub fn neighbour(&self, id: &str, book: u8, chapter: u16, forward: bool) -> Option<(u8, u16)> {
        let (cmp, dir) = if forward { (">", "ASC") } else { ("<", "DESC") };
        let sql = format!("SELECT book, chapter FROM verse WHERE bible = ?1 AND (book, chapter) {cmp} (?2, ?3) ORDER BY book {dir}, chapter {dir} LIMIT 1");
        self.db.query_row(&sql, params![id, book, chapter], |r| Ok((r.get(0)?, r.get(1)?))).ok()
    }

    pub fn find_text(&self, id: &str, query: &str) -> Result<Vec<(VerseKey, String)>> {
        self.verses(
            "SELECT book, chapter, verse, text FROM verse WHERE bible = ?1 AND instr(folded, ?2) > 0 ORDER BY book, chapter, verse LIMIT 100",
            params![id, fold(query)],
        )
    }

    fn verses(&self, sql: &str, args: &[&dyn rusqlite::ToSql]) -> Result<Vec<(VerseKey, String)>> {
        let mut q = self.db.prepare_cached(sql).map_err(err)?;
        let rows = q.query_map(args, |r| Ok(((r.get(0)?, r.get(1)?, r.get(2)?), r.get(3)?))).map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)
    }

    pub fn verse(&self, id: &str, (b, c, v): VerseKey) -> Option<String> {
        self.db
            .prepare_cached("SELECT text FROM verse WHERE bible = ?1 AND book = ?2 AND chapter = ?3 AND verse = ?4")
            .ok()?
            .query_row(params![id, b, c, v], |r| r.get(0))
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_a_restart_and_keeps_custom_names() {
        let dir = std::env::temp_dir().join(format!("popont-test-{}", std::process::id()));
        let song = |t: &str| Song { title: t.into(), order: "v1".into(), blocks: vec![Block { tag: "v1".into(), text: "Őrizz".into() }] };
        let mut bible = Bible { id: "K'ároli".into(), names: vec!["x".into(); 66], custom: vec![String::new(); 66], verses: vec![] };
        bible.verses = vec![((0, 2, 1), "Vége".into()), ((1, 1, 1), "ELŐRE".into())];
        {
            let mut s = Store::open(&dir).unwrap();
            s.change_songs(&[], &[song("A"), song("B")]).unwrap();
            s.change_songs(&["A".into()], &[song("C")]).unwrap();
            s.put_bibles(&[bible.clone()]).unwrap();
            let mut custom = bible.custom.clone();
            custom[1] = "2 Mózes".into();
            s.set_custom_names(&bible.id, &custom).unwrap();
            s.put_bibles(&[bible.clone()]).unwrap();
            s.set("schedule", &vec!["C"]).unwrap();
            s.backup("test").unwrap();
        }
        let s = Store::open(&dir).unwrap();
        assert_eq!(s.songs().unwrap(), [song("B"), song("C")]);
        assert_eq!(s.bibles().unwrap()[0].custom[1], "2 Mózes");
        assert_eq!(s.find_text(&bible.id, "elore").unwrap().len(), 1);
        assert_eq!(s.neighbour(&bible.id, 0, 2, true), Some((1, 1)));
        assert_eq!(s.neighbour(&bible.id, 0, 2, false), None);
        assert_eq!(s.get::<Vec<String>>("schedule").unwrap(), ["C"]);
        assert_eq!(std::fs::read_dir(dir.join("backups")).unwrap().count(), 1);
        drop(s); // Windows will not delete a folder with an open database
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
