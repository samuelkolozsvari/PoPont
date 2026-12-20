# Testing

`cargo test` covers the song editor, search, references, live control, the Web control addresses, all importers, export and re-import, the database, backups and the web server. `tests/qt.*` holds values written by Qt itself.

A real library can be timed and round-tripped with:

```bash
POPONT_LIB=/path/to/copy.ppdb cargo test --release big -- --ignored --nocapture
```

To try the interface in a normal browser (development builds only): `POPONT_DEV=1 POPONT_DATA=/tmp/popont cargo run`, then open `http://localhost:8100/ui/index.html`. Anyone on the network can reach that page while it runs.

## Checked by hand, 12 December 2026, one Mac with one screen

Lyrics, schedule drag and drop with undo, both operating modes, clear, Scripture search in both ways, layout dragging and undo, song editor, settings, both themes, 1100 × 680 up to 1512 × 900, a window output, the warning for a missing monitor, outputs returning after a restart.

## Not tested yet

- [ ] A real projector or second monitor: full-screen picture, unplugging, plugging back in
- [ ] Switching apps, Mission Control and sleep while an output is live
- [ ] A two- to three-hour run
- [ ] A real Stream Deck or Companion
- [ ] A real EasyWorship 7 database (only made-up ones)
- [ ] Windows
