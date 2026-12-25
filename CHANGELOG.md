# Changelog

## 0.2.7 (December 2026)

New:
- A cleaner look on every page, dark and light: panels from edge to edge with thin lines between them, underlined tabs, and the on-air title in the middle of the top bar.
- Every extra preview on the desk can be removed, not only the last one. The × appears when you point at the preview.
- Lyrics page: drag the line between the schedule and the song list to give either one more room. Double-click it to reset.
- On the last slide of a song, the "Next lyrics" layer shows "NEXT:" and the title of the next song in the schedule. `/status_next` in Companion says the same.
- Song editor: Instrumental adds a slide without words. The normal outputs are hidden while it is on air, as with Clear, and the Stage Displays already show the coming slide. Lines written under it are a comment that only the operator sees.
- Join lines: when the joined text does not fit its box, it gets smaller until it does.

Changed:
- Saving the song that is on air changes its lines on the outputs at once, without clicking the slide again.
- What is on air has a red bar and a soft tint instead of a red outline.
- Desk: the previews are equally large, under each other, and as big as the window allows. The name of the output is above each one, with a red dot while it is on air.
- Desk: a new preview shows an output that is not shown yet.
- Desk: when a text does not fit its box, "Text too long" stands next to the output's name. Point at it to see which layer.
- Removed the "Next" text under the previews and the "Drag to move" hint in the output editor.

Fixed:
- Light mode: the frame of the selected layer can be seen on a blue output.

## 0.2.6 (December 2026)

New:
- The output editor shows the lyrics or Scripture that is on air.
- Desk: one preview by default, a + button adds up to 3.

Changed:
- Clear sits on top of the displays; smaller Previous and Next are pinned at the bottom.
- Removed the "Enter shows ..." hint in the Scripture chapter bar.
- Removed the red outline around the previews and the dot in the on-air label.

## 0.2.5 (December 2026)

Fixed:
- An unplugged monitor can no longer be replaced by another screen at the same place and size. Its output keeps its layout and waits for the monitor to come back.

Changed:
- Lyrics: the song search and list sit under the schedule in one panel.
- Scripture: no schedule panel.

## 0.2.4 (December 2026)

Changed:
- The Windows app icon is a rounded square instead of a circle.

## 0.2.3 (December 2026)

New:
- The schedule, song list and on-air panels can be resized by dragging their edge (double-click resets). The previews on the desk grow with the panel.

Fixed:
- Typing a number in the output editor no longer drops the cursor after the first digit.

Changed:
- The Black / Key blue / Key green background buttons are gone; use the color picker.

## 0.2.2 (December 2026)

Fixed:
- Windows: the menu bar follows the app's light/dark setting.
- Windows: shortcuts work with Ctrl (New song, Settings, Open/Save schedule, Import, Lyrics/Scripture/Outputs, Quit), and hints say Ctrl instead of ⌘.
- Round, sharp app icon.

Changed:
- The Stage Displays list under the desk is gone. Stage Displays are opened from the Outputs screen.

## 0.2.1 (December 2026)

Changed:
- The Bible translation can only be chosen in the settings. The per-layer Translation picker in the editor is gone, and outputs no longer keep their own translation.

## 0.2.0 (December 2026)

New:
- Stage Displays are independent: Clear only affects the normal outputs, and a Stage Display cannot be cleared at all.
- Two live previews on the desk, each showing any output or Stage Display.
- Repeat counter: a layer that shows 1/3, 2/3, 3/3 when the same slide comes several times in a row.
- Notes under songs in the schedule (double-click, or F2).
- Primary and secondary translation in the settings, and a + to add a third and a fourth, each with its own text and reference layer.
- Outputs on a monitor take that monitor's pixel size; the editor lays out on it directly.
- Layout guides: the real screen of the output being edited draws the boxes of its layers.
- Clock options (12-hour, AM/PM, seconds, background box), clear fade time, ⌘T to search in text, ⌘Enter to jump to search.
- Companion / web control: every live function has an address, including hiding and showing an output window (`/output/N/hide`, `/show`, `/toggle`). "Stream Deck" is now called "Web control".
- Simpler, more modern design with shorter wording.
- Installers for macOS (dmg) and Windows (exe, msi).

Fixed:
- The double-click that added a song to the schedule is gone.
- Károli verse numbering: the corrected English and Romanian Bible files in `BibleXML` follow it.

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
