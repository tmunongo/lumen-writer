# Writing a blog post, a YouTube script or a book in Lumen

The three project types are available in **New Project**. Follow the [usage guide](../README.md) to try them. The examples below describe the design and its writing trials.

Lumen opens a new manuscript in “Chapter One,” saves research takeaways against a chapter and inserts chapter headings on export. That fits a book. A blog post might start with three bullets that become one article. A video might start with the same bullets, but the writer needs to see which shot goes with each line as the script changes. [Project creation](../Lumen/Manuscript.swift) · [Chapter research](../Lumen/Research.swift) · [Markdown and PDF export](../Lumen/Compile.swift)

**New Project** offers **Blog Post**, **YouTube Script** and **Book**. The choice determines what opens under the cursor, what the writer reviews and what leaves the project. All three use Lumen’s local drafts, autosave, Focus and private passage comments. Existing manuscripts open directly as books. [Lumen’s writing workflows](../README.md)

## Blog post

1. **Capture the bullets.** Open a post and type or paste a rough list. For “How to read a tide mark on a quay,” the list might be “spot the pale line,” “compare it with the notebook” and “explain what the mark can tell us.” Let the headline come later if the angle emerges while drafting.
2. **Expand a bullet in place.** Pick whichever point is ready and write the paragraph beneath it. Keep the remaining bullets visible so it’s easy to resume tomorrow. Drag a point to move its prose with it. A bullet is a private prompt by default. Promote it to a visible subheading when the wording works for readers.
3. **Read it as a visitor.** Preview the headline, lead, subheadings and links together. Can someone who skims the page find the example the headline promised? Jump back to the paragraph that needs work.
4. **Take it to the blog editor.** Copy or export one Markdown article with the headline, chosen subheadings, prose and inline links. Outline prompts and private revision comments stay in the project. Bullet lists written in the article body publish as ordinary lists.

**Try it with the next post.** Paste three outline bullets, draft the middle one first, then move it to the top. Open the preview and paste the export into the usual blog editor. The drafted paragraph should lead in both places. Reopen the project and pick up at either unfinished bullet.

## YouTube script

1. **Turn bullets into beats.** Type or paste the rough sequence, one bullet per beat. Expand each into narration as it takes shape. For the harbour video, “spot the pale line” might become “See this line just above the mooring ring?”
2. **Put the shot beside the line.** In that beat’s row, keep the narration on the left and its shot notes and reference visuals on the right. Beside the mooring-ring line, write “Hold the wide shot until I say ‘ring’, then cut to the close-up” and attach the reference photo. A beat can have several cues or just narration.
3. **Reorder and rehearse.** Move the beat and its narration, notes and photos travel together. Rewriting the spoken line keeps the cues attached and visible for a wording check. Read the narration aloud in sequence. An estimated read time should count only spoken copy, so adding camera directions leaves it unchanged.
4. **Prepare to record.** A narration copy should contain the words to say. A shooting copy should pair each beat’s narration with its shot notes and reference visuals. Both should follow the rehearsed order.

**Try it with the next recording.** Move the mooring-ring beat after the notebook reveal, then rewrite its first line. Reopen the script and check the shooting copy. Can you tell exactly when to cut and which photo to match? Read the narration copy aloud and check that every line is meant to be spoken.

## Book

Start with a premise and a provisional chapter outline. Research a claim, save its excerpt and chapter-specific takeaway, then draft the passage as a sheet. Read across chapter boundaries to check when the reader learns each fact. Leave a passage comment where an argument arrives too early, revise it in the draft and compile the chapters with their source notes. [Outlining, research and read-through in Lumen](../README.md)

**Try it in the existing outline.** Use **Move to Chapter** to move an argument after drafting it. The command appends a sheet to the chosen chapter. **Move Up** can then fine-tune its position. [Lumen’s outline](../Lumen/OutlineView.swift) · [Rearranging documents in Scrivener](https://www.literatureandlatte.com/blog/5-ways-to-move-and-rearrange-files-and-folders-in-the-scrivener-binder)

Try moving “A record in salt” from “Along the seawall” to “The missing tide tables” with a synopsis, a highlighted comment and a citation attached. Can the writer reopen the comment in the new chapter, follow the citation to its excerpt and find the sheet in the right place in an export? The takeaway explaining why the source matters to the original chapter belongs there. Moving a chapter’s last sheet also needs to leave that chapter writable. [The Working Coast outline](outline.png) · [Lumen’s chapter and sheet model](../Lumen/Manuscript.swift) · [Chapter-specific takeaways](../Lumen/Research.swift)

## Further drafting and revision trials

### Look up a passage from Focus

Ulysses offers Open Quickly from the keyboard. Lumen’s sidebar search already matches chapter titles, sheet titles and the first matching passage in each sheet. In Focus the sidebar is hidden. Try exposing those same results through **Find in Manuscript…**, with arrow keys to choose a result and Return to open it. [Ulysses search on Mac](https://help.ulysses.app/en_US/general/how-can-i-search-in-ulysses) · [Lumen’s manuscript search](../Lumen/Workspace.swift) · [Lumen’s Focus design](../DESIGN.md)

While drafting a later chapter, look up “line on the quay” to check the earlier description. A **Back** action should return to the sentence where the lookup began. Try the round trip using only the keyboard and check whether the writer can type their next word immediately. [Sample passage in Lumen](workspace.png)

### Revise one kind of problem at a time

Hemingway lets writers toggle individual highlight categories in Edit mode and hide them while drafting. Lumen’s **Revise Sheet** already identifies long sentences, repeated wording and common adverbs. Selecting a finding takes the writer to its passage. Try a category picker and **Previous** and **Next** within that inspector. A writer could work through just the long sentences and decide which ones deserve the space. [Hemingway’s guide to writing and editing modes](https://hemingwayapp.com/help/docs/quick-start-guide) · [Lumen’s current revision pass](../Lumen/Revision.swift)

The pass currently reads the stored Markdown, including citation markers and block quotations. Run the trial on a sheet containing a block quotation from A. Bell’s *Harbour field notebook* and a long sentence of the writer’s own. Exclude the quotation and citation markup from style checks. After the writer edits one finding, Next should land on the next relevant sentence even if its position has shifted. [Lumen’s source marker format](../Lumen/Research.swift) · [Sample research margin](workspace.png)
