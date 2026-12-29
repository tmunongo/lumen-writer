# Lumen for Mac

Lumen is a native, local-first writing app for blog posts, YouTube scripts and books. Choose a project type in **File → New Project**. Existing manuscripts open as books. Requires macOS 15 or later.

The [Rust and GPUI experiment](docs/rust-gpui-rewrite.md#try-the-prototype) runs alongside this app. Run `cargo run --locked -p lumen-desktop` to create a local test project. Projects created in the wizard support editing and autosave. Swift projects open read-only.

![Lumen showing a chapter, a numbered source note and its research margin](docs/workspace.png)

## Open Lumen

Open `build/Lumen.app` in Finder. To build it from this checkout with Apple's Swift command-line tools, run:

```sh
./scripts/build-local
open build/Lumen.app
```

The script signs the app locally for use on this Mac. For development in Xcode, open `Lumen.xcodeproj`, choose the Lumen scheme and run it.

Click the icon beside the project title, or right-click a sheet and choose **Choose Icon**. Pick a symbol or import your own image. Lumen keeps a small copy in the project. **Use Default Icon** restores the original appearance.

## Track a writing goal

The count under the project title includes all its drafts. Click **Set a goal** to choose a measure, enter a target and optionally add a deadline.

Click the count at the foot of the editor to set a goal for just that sheet, bullet or beat. Projects and individual drafts support word, character, paragraph, sentence, line and page targets. Character goals include spaces and line breaks. A blank line separates paragraphs. Line goals count hard lines, including blank ones. Page goals estimate one page per 250 words, counting a partial page as one. The ring fills in blue below the target, turns green with a checkmark at the exact count, and turns red with an exclamation mark above it. Click the count again to edit or remove the goal.

A dot beside each sheet with a goal shows the same status in the sidebar, search results and manuscript outline. Hover over it for the exact count. With macOS **Differentiate without color** enabled, the dot also changes shape.

Choose **Reading time** in a book or blog post, or **Narration time** in a YouTube script. Enter whole minutes or a duration like **5:30**. Lumen estimates 250 words per minute for silent reading and 150 for narration.

## Draft a blog post

Choose **Blog Post** and type or paste one outline bullet per line. Select any bullet in the sidebar to draft its paragraph. Drag a bullet to move the prose with it. Turn on **Publish as subheading** for a bullet you want readers to see. Use **Project Actions → Edit Headline** to change the article title.

Open **Preview Post** to read the article in order. Its **Export** menu can copy or save Markdown, including inline links and lists you wrote in the body. Unfinished bullets and private prompts stay in the project.

## Write a YouTube script

Choose **YouTube Script** and paste the beats in playback order. Select a beat to write its narration. Beside it, edit **Shot notes** and attach PNG or JPEG reference visuals. Lumen copies the images into the project’s **Visuals** folder. Drag a beat to move its narration, notes and visuals together.

Open **Rehearse Script** to read the spoken lines and see the estimated runtime alongside your project’s narration target. Only the narration contributes to runtime. Switch to **Shooting copy** to see each beat beside its cues. Export the narration as plain text or the shooting copy as a standalone HTML file with embedded images.

## Write a chapter

The sidebar shows the manuscript’s total directly under its title. The editor footer shows the current sheet’s count. Both show words until you choose a goal measure.

1. Choose **New Project**, select **Book** and pick a location. To sync between Macs, create it in iCloud Drive and open that same folder on the other Mac. In Finder, choose **Keep Downloaded** for a project you intend to take offline.
2. Click a chapter and start typing. **File → Import Markdown** copies selected UTF-8 drafts into the current chapter. **Manuscript → Split at Caret** breaks a long draft into sheets. Drag chapters or sheets to reorder them, or use the Move commands.
3. Open **Manuscript → Chapter Research**. Save a quotation or a takeaway, with its author, title, web address or page. **Use Existing Source** attaches an excerpt to another chapter with a separate takeaway.
4. **Insert Source Note** adds a numbered marker at the caret. Command-click the note, or use **Show Source at Caret**, to see the excerpt. **Return to Writing** brings you back to the original position.
5. Use **Focus Writing** for drafting. **Revise Sheet** runs an optional English-language pass for long sentences, repeated wording and common adverbs. Choose a category under **Show** and use **Previous** or **Next** to select each passage in the editor. The pass skips block quotations and source markers.
6. Use **File → Export** to compile the current chapter or entire manuscript as Markdown or a reading PDF. Attributions follow citation order. Chapter notes and personal takeaways stay in the project.

## Outline a manuscript

Choose **Manuscript Outline** at the top of the sidebar, or press **⌥⌘O**. Add a premise for the book and a synopsis under any chapter or sheet. You can plan a chapter before writing its first line. Click **Add Chapter** to create one, or use **+** beside a chapter to add a sheet there.

Drag chapters to reorder them, or drag sheets within their chapter. Each row’s **…** menu also offers **Rename**, **Move Up**, and **Move Down**. Choose **Move to Chapter** on a sheet to append it to another chapter with its synopsis, comments and citations. Takeaways stay with the chapter where you saved them. Moving the last sheet leaves a blank opening sheet for that chapter. The new order carries through to the draft, read-through, and exports. Click a title to write there, or choose **Done** to return to your place.

![A manuscript outline with its premise, chapters, sheets and synopses](docs/outline.png)

## Format and comment while drafting

Press **⇧⌘J** for **Manuscript → Find in Manuscript**, including in Focus. Type a title or phrase, use the arrow keys to choose a result, and press Return to open it. **⌘[** takes you back to the sheet and selection where you started.

Use the **Format** toolbar menu for headings, subheadings, block quotations, bulleted lists, or body text. Press **⌘B** or **⌘I** to format selected words or switch emphasis on for the next words you type. Return continues a list. Return on an empty bullet ends it. The editor displays the formatted prose by default. Choose **Format → Show Markdown** to see the punctuation stored in your files.

Select a passage and press **⇧⌘M**, or right-click and choose **Add Comment**. Save with **⌘Return**. Commented passages have a soft highlight. Open **Comments** in the toolbar or right-click a highlight to revisit the passage, edit the comment, or resolve it. Drafting and read-through share the same private comments.

## Read and revise the whole manuscript

Press **⇧⌘R** or choose **Manuscript → Read Through Manuscript**. Chapters and sheets flow in their current order. Select a passage within a sheet and choose **Add Comment** to leave a private passage comment. Click the amber margin marker to open its note. **Revise in Draft** opens the sheet with the passage selected. The note stays beside the editor until you resolve or hide it. If the wording moves, Lumen uses the quotation and its surrounding text to find it again.

Open **Sources** in the reader to check your evidence chapter by chapter. **Cited** shows each use and jumps to its location. **Uncited** shows saved research that has yet to appear in that chapter. **Open in Chapter** takes you to the draft with that source open in the research margin.

![A private revision mark in Lumen’s continuous read-through](docs/read-through.png)

## Files and recovery

`Manuscript.json` records chapter order, titles and research. `Sheets/` holds UTF-8 Markdown and `Notes/` holds private chapter notes. The optional `Outline.json` stores the premise and synopses by stable ID and travels with the project in iCloud Drive. These planning notes stay out of manuscript exports. Private passage notes are stored separately in `Revision Notes.json` when the first note is saved. The file travels with the manuscript and stays out of exports. IDs keep references intact when titles change. Splitting publishes both halves together and retains the original backing file. Copy the entire folder to make an independent backup.

Lumen checks the expected file contents before it saves. Conflicting drafts or chapter orders are preserved in **Manuscript → Open Recovery Folder**. The current disk version remains in the project. Compare the recovered file with that version before restoring any text or ordering. Use **Reload from Disk** to open the current version.

## Verification

`./scripts/check` exercises the real file coordinator, native editor and PDF renderer with temporary manuscripts and a Mac test window. The same checks are available in the Xcode test target. The suite covers splitting, reordering, importing, reopening at the caret, sharing a source between chapters, attribution, private notes, paginated PDF output, revision, recovery, undo and redo, marked input, Focus and a 25,000-word chapter.

Before tagging 1.0, complete a real chapter during a sustained writing session, check VoiceOver and system dictation, and test iCloud Drive on two signed-in Macs. On the two Macs, download the same project, edit different sheets offline, reconnect, and verify both edits. Repeat on one sheet and with competing chapter orders. Verify that both alternatives remain recoverable, then try opening a cloud-only sheet while offline.
