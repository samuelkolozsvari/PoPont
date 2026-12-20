# PoPont

Presentation software for church services: song lyrics and Bible verses on projectors, stage screens and chroma-key outputs. Built with Rust and Tauri, one small app for macOS and Windows.

![Lyrics: schedule, library, slides, two live previews](docs/screenshots/lyrics.jpg)

![Scripture with three translations on one output](docs/screenshots/scripture.jpg)

![Outputs: design every layer on the real monitor size](docs/screenshots/outputs.jpg)

![Settings: primary, secondary and extra translations](docs/screenshots/settings.jpg)

## Download

Installers are on the [Releases page](../../releases): a `.dmg` for macOS (Apple silicon and Intel) and an `.exe` or `.msi` installer for Windows. The builds are not signed with a paid certificate, so macOS asks you to open the app with right-click, Open the first time, and Windows may show a SmartScreen warning ("More info", "Run anyway").

## What it does

- Songs with a schedule, notes, sections in any order, EasyWorship 7 and `.ppdb` import.
- Bible search by reference or text, up to four translations at once, each with its own reference line.
- Any number of outputs on any monitor, each laid out by dragging, at the monitor's own pixel size.
- Independent Stage Displays that are never cleared, with next lyrics and a clock.
- A repeat counter (2/3) for slides that are sung several times.
- Control from Companion, Stream Deck or any browser through plain web addresses, including hiding an output window so another program can be on top.

## Run

```bash
cargo run                # development
cargo test               # all automatic tests
cargo tauri build        # the app and installer for this computer, in target/release/bundle/
```

Needs Rust 1.94 or newer. `cargo tauri` comes from `cargo install tauri-cli --version '^2' --locked`. No Node, no npm. The finished app needs macOS 14 or newer, or Windows 10 or newer.

## First steps

1. **Settings > Import and backup**: bring in songs (EasyWorship 7 or an old `.ppdb`) and Bibles (`.xml`).
2. **Outputs**: choose the monitor under "Screen". The layout then takes that monitor's own pixel size and shape, so you design at exactly what it shows.
3. **Lyrics**: drag songs into the schedule, click a song, click a slide.

A click shows a slide at once. **Clear** (or Esc) blanks the outputs and leaves Stage Displays alone.

**Stage Displays** are extra outputs for the people on stage. Add them under Outputs; each has its own screen and layout, and its own Open and Close button under the two On air pictures. Each picture can show any output or Stage Display. They are never cleared.

**Hide an output window**: `/output/N/hide`, `/output/N/show` and `/output/N/toggle` (N counts the normal outputs from 1) take the window of an output away and bring it back, for example when vMix runs on the same screen and must be on top. `/output/N/status_hidden` answers 1 or 0 for a button label. What is on air does not change.

**Layout guides**: while you are on the Outputs page, the real screen of the output you are editing draws the box of every visible layer with its name, so you can see whether the text fits. They disappear when you leave the page.

**More translations**: Settings, Bible, press + to add a third and then a fourth translation (the most there can be). Each adds a text layer and a reference layer on the Outputs page, listed after Primary and Secondary. Without a + they do not exist. Show them with the eye icon.

**Primary and secondary Bible**: Settings, Bible, "On the outputs" sets which translation fills Primary text and Reference 1, and which fills Secondary text and Reference 2. A layer on the Outputs page can still pick its own.

A Bible file brings its own book names (the `bname` of each book). For a Hungarian file, `tools/bibles/hungarian_names.py` writes the Hungarian names into it before the import.

**Schedule notes**: double-click a song in the schedule (or press F2) to write a short note under its title. Enter saves, Escape cancels. Notes are saved with the schedule file, and `/status_note/N` gives note N to Companion.

**Repeat counter**: when the same slide comes several times in a row, the singers see which time they are on (1/3, 2/3, 3/3). Place and style it on the Outputs page, layer "Repeat counter". It stays empty on slides that are not repeated.

## Where things are kept

`~/Library/Application Support/hu.popont.next/popont.db`, with the newest 20 automatic copies in `backups/`. The old app's folder is never read or written. Set `POPONT_DATA` to use another folder.

## Web control (Stream Deck, Companion)

Same port (8100) and addresses as the old app, listed under Settings > Web control. Only one program can use the port: while the old PoPont is open, the new one says so in the top bar and keeps trying.

## Web control and Companion

PoPont answers GET requests on port 8100, for example `http://127.0.0.1:8100/next`. In Companion, use the “Generic HTTP Requests” connection. Every address is listed in PoPont under Settings, Web control.
