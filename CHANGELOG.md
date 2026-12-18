# Changelog

## Unreleased

Interface polish, using the design-system rules of the `design-taste-frontend` skill (its website parts do not apply to an operator's desk):
- Blue accent instead of violet. Verse is now cyan and pre-chorus pink, so no section colour looks like the accent.
- No text under 13px, sentence case instead of capitals ("Verse 1", "On air").
- Every button answers the pointer and the press; nothing moves when the system asks for reduced motion.
- Larger icon buttons, shared left edges for lists and their headings.

## 0.1.0 (12 December 2026)

First Rust version, with the features of the C++ app and a new interface.

New: separate Stage Displays, layouts edited by dragging, undo, keyboard control, automatic backups, real soft shadow, warning when text does not fit, outputs that return after a restart.

Faults of the C++ app that are gone:
- Saving a song could remove the first letter of a lyric, or damage pre-chorus parts.
- "Jn 3:16" showed Job, and "Máté 5:3" showed Mark.
- Verses went live while the reference was still being typed.
- Text of one output could appear on another, and new outputs showed placeholder text.
- Importing a wrong file emptied the library.
- ő and ű from EasyWorship became õ and û.
- Verse numbers shifted in Bibles that leave verses out. A Bible taken from an old `.ppdb` still has the shift, because the file itself is wrong; import its `.xml` again to fix it.
