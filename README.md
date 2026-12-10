# Lumen for Mac

Lumen is a native, local-first writing app for long-form nonfiction. Write in chapters, keep research beside the argument it supports, and compile a manuscript with source notes. Requires macOS 15 or later.

![Lumen showing a chapter, a numbered source note and its research margin](docs/workspace.png)

## Open Lumen

Open `build/Lumen.app` in Finder. To build it from this checkout with Apple's Swift command-line tools, run:

```sh
./scripts/build-local
open build/Lumen.app
```

The script signs the app locally for use on this Mac. For development in Xcode, open `Lumen.xcodeproj`, choose the Lumen scheme and run it.

## Write a chapter

1. Choose **New Manuscript** and pick a location. To sync between Macs, create it in iCloud Drive and open that same folder on the other Mac. In Finder, choose **Keep Downloaded** for a project you intend to take offline.
2. Click a chapter and start typing. **File → Import Markdown** copies selected UTF-8 drafts into the current chapter. **Manuscript → Split at Caret** breaks a long draft into sheets. Drag chapters or sheets to reorder them, or use the Move commands.
3. Open **Manuscript → Chapter Research**. Save a quotation or a takeaway, with its author, title, web address or page. **Use Existing Source** attaches an excerpt to another chapter with a separate takeaway.
4. **Insert Source Note** adds a numbered marker at the caret. Command-click the note, or use **Show Source at Caret**, to see the excerpt. **Return to Writing** brings you back to the original position.
5. Use **Focus Writing** for drafting. **Revise Sheet** runs an optional English-language pass for long sentences, repeated wording and common adverbs. Selecting a finding selects that passage in the editor.
6. Use **File → Export** to compile the current chapter or entire manuscript as Markdown or a reading PDF. Attributions follow citation order. Chapter notes and personal takeaways stay in the project.

## Files and recovery

`Manuscript.json` records chapter order, titles and research. `Sheets/` holds UTF-8 Markdown and `Notes/` holds private chapter notes. IDs keep references intact when titles change. Splitting publishes both halves together and retains the original backing file. Copy the entire folder to make an independent backup.

Lumen checks the expected file contents before it saves. Conflicting drafts or chapter orders are preserved in **Manuscript → Open Recovery Folder**. The current disk version remains in the project. Compare the recovered file with that version before restoring any text or ordering. Use **Reload from Disk** to open the current version.

## Verification

`./scripts/check` exercises the real file coordinator, native editor and PDF renderer with temporary manuscripts and a Mac test window. The same checks are available in the Xcode test target. The suite covers splitting, reordering, importing, reopening at the caret, sharing a source between chapters, attribution, private notes, paginated PDF output, revision, recovery, undo and redo, marked input, Focus and a 25,000-word chapter.

Before tagging 1.0, complete a real chapter during a sustained writing session, check VoiceOver and system dictation, and test iCloud Drive on two signed-in Macs. On the two Macs, download the same project, edit different sheets offline, reconnect, and verify both edits. Repeat on one sheet and with competing chapter orders. Verify that both alternatives remain recoverable, then try opening a cloud-only sheet while offline.
