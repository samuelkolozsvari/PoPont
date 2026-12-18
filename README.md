# PoPont (Rust)

Shows song lyrics and Bible verses on projectors, stage screens and chroma-key outputs. This is the Rust rewrite of the C++/Qt app in `../PoPont`, which stays untouched.

## Run

```bash
cargo run                # development
cargo test               # all automatic tests
cargo tauri build        # target/release/bundle/macos/PoPont.app
```

Needs Rust 1.94 or newer. `cargo tauri` comes from `cargo install tauri-cli --version '^2' --locked`. No Node, no npm. The finished app needs macOS 14 or newer.

## First steps

1. **Settings > Import and backup**: bring in songs (EasyWorship 7 or an old `.ppdb`) and Bibles (`.xml`).
2. **Outputs**: choose the monitor under "Screen". The layout then takes that monitor's own pixel size and shape, so you design at exactly what it shows.
3. **Lyrics**: drag songs into the schedule, click a song, click a slide.

A click shows a slide at once. **Clear** (or Esc) blanks the outputs and leaves Stage Displays alone.

**Stage Displays** are extra outputs for the people on stage. Add them under Outputs; each has its own screen and layout, and its own Open and Close button under the two On air pictures. Each picture can show any output or Stage Display. They are never cleared.

**Schedule notes**: double-click a song in the schedule (or press F2) to write a short note under its title. Enter saves, Escape cancels. Notes are saved with the schedule file, and `/status_note/N` gives note N to Companion.

**Repeat counter**: when the same slide comes several times in a row, the singers see which time they are on (1/3, 2/3, 3/3). Place and style it on the Outputs page, layer "Repeat counter". It stays empty on slides that are not repeated.

## Where things are kept

`~/Library/Application Support/hu.popont.next/popont.db`, with the newest 20 automatic copies in `backups/`. The old app's folder is never read or written. Set `POPONT_DATA` to use another folder.

## Stream Deck

Same port (8100) and addresses as the old app, listed under Settings > Stream Deck. Only one program can use the port: while the old PoPont is open, the new one says so in the top bar and keeps trying.

## Stream Deck and Companion

PoPont answers GET requests on port 8100, for example `http://127.0.0.1:8100/next`. In Companion, use the “Generic HTTP Requests” connection. Every address is listed in PoPont under Settings, Stream Deck.
