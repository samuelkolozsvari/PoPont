# Architecture

```
clicks, menu ─┐
              ├─> Cmd ─> App::run (one lock) ─> full snapshot ─> every window draws it
Stream Deck ──┘                └─> SQLite
```

Rust holds the only truth. A window never changes anything itself: it sends a `Cmd` and draws the snapshot that comes back. Snapshots are always complete and numbered, so a window that missed one is right again with the next.

| File | Job |
|---|---|
| `src/model.rs` | Data types, book names, default layout |
| `src/text.rs` | Search, references, and the only code that reads or writes song headers |
| `src/live.rs` | What is loaded, armed and on air |
| `src/app.rs` | `Cmd`: everything the app can do |
| `src/store.rs` | SQLite and backups |
| `src/import.rs`, `src/qini.rs` | `.ppdb`, old presets, Bible XML, EasyWorship 7 |
| `src/windows.rs` | Output windows and monitors |
| `src/server.rs` | Stream Deck web server |
| `src/main.rs` | Start, menu, and the link between all of these |
| `ui/stage.js` | Draws an output. Used by the projector windows **and** the operator's monitors |
| `ui/main.js`, `workspace.js`, `song.js`, `settings.js` | The operator's pages |

## Decisions

- **Tauri 2.** The only candidate with both text outline and soft shadow as standard features. The price: the picture is drawn by the system's web engine (WebKit on macOS).
- **Plain HTML, CSS and JavaScript.** No framework and no build step, so there is nothing to install or update besides Rust.
- **SQLite instead of one 18 MB text file.** Saving a song took the old app 564 ms and rewrote everything; now it is one small transaction.
- **No macOS full-screen mode for projectors.** It animates and ends when you switch apps. A borderless window above the menu bar is used instead. Tauri only hands out a raw window pointer, so this needs `unsafe`.
- **Quitting always asks.** macOS can end an app from the Dock without a question, and Tauri has no event for it, so a method is added to the app's delegate. This and the line above are the only two `unsafe` places, both in `windows.rs`.
- **Monitors are remembered by name, position and size,** not by number, and are checked every two seconds. An output is never placed over the operator's own screen.
- **Next/Previous follow what was last shown or opened,** not the visible tab. Searching a verse while a song is live can no longer make the Stream Deck replace the lyric.

## Different from the C++ app on purpose

- Typing a reference, opening a chapter or turning a page never shows anything. Enter or a click does.
- Importing a library adds to what is there instead of replacing it. To replace, delete all songs first.
- `/status_song` gives the reference while a verse is on air. Unknown addresses answer 404 instead of "OK".
- Layouts are saved as `.json`. Old `.ini` presets can be opened, but the old app cannot open the new files.
- The old "Drop Shadow" only ever drew an outline, so it is imported as an outline. A real soft shadow is a new option, off by default.
- Double-clicking a schedule row no longer deletes it; use the × or the Delete key, with Undo.
