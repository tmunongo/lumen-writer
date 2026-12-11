# Three writing workflows to try in Lumen

Design proposal for the workflows following Lumen 0.4.0.

I’d try moving a sheet between chapters first. A nonfiction writer can research a claim, draft it, and only then discover where it belongs. Lumen already has the outline, synopses, sources and passage comments that make that decision possible. Moving the argument intact would close a gap in that workflow with one command in an existing menu. [Lumen’s writing and outlining workflows](../README.md)

## Move an argument to another chapter

Scrivener lets a writer drop a document into a different folder. Lumen’s outline can already reorder chapters and reorder sheets within a chapter. Try **Move to Chapter…** in a sheet’s actions menu. Picking a chapter would append the sheet there, where the existing Move Up action can fine-tune its position. [Scrivener’s guide to rearranging documents](https://www.literatureandlatte.com/blog/5-ways-to-move-and-rearrange-files-and-folders-in-the-scrivener-binder) · [Lumen’s outline](../Lumen/OutlineView.swift)

Try moving “A record in salt” from “Along the seawall” to “The missing tide tables” with a synopsis, a highlighted comment and a citation attached. Can the writer reopen the comment in the new chapter, follow the citation to its excerpt and find the sheet in the right place in an export? The takeaway explaining why the source matters to the original chapter belongs there. Moving a chapter’s last sheet also needs to leave that chapter writable. [The Working Coast outline](outline.png) · [Lumen’s chapter and sheet model](../Lumen/Manuscript.swift) · [Chapter-specific takeaways](../Lumen/Research.swift)

## Look up a passage from Focus

Ulysses offers Open Quickly from the keyboard. Lumen’s sidebar search already matches chapter titles, sheet titles and the first matching passage in each sheet. In Focus the sidebar is hidden. Try exposing those same results through **Find in Manuscript…**, with arrow keys to choose a result and Return to open it. [Ulysses search on Mac](https://help.ulysses.app/en_US/general/how-can-i-search-in-ulysses) · [Lumen’s manuscript search](../Lumen/Workspace.swift) · [Lumen’s Focus design](../DESIGN.md)

While drafting a later chapter, look up “line on the quay” to check the earlier description. A **Back** action should return to the sentence where the lookup began. Try the round trip using only the keyboard and check whether the writer can type their next word immediately. [Sample passage in Lumen](workspace.png)

## Revise one kind of problem at a time

Hemingway lets writers toggle individual highlight categories in Edit mode and hide them while drafting. Lumen’s **Revise Sheet** already identifies long sentences, repeated wording and common adverbs. Selecting a finding takes the writer to its passage. Try a category picker and **Previous** and **Next** within that inspector. A writer could work through just the long sentences and decide which ones deserve the space. [Hemingway’s guide to writing and editing modes](https://hemingwayapp.com/help/docs/quick-start-guide) · [Lumen’s current revision pass](../Lumen/Revision.swift)

The pass currently reads the stored Markdown, including citation markers and block quotations. Run the trial on a sheet containing a block quotation from A. Bell’s *Harbour field notebook* and a long sentence of the writer’s own. Exclude the quotation and citation markup from style checks. After the writer edits one finding, Next should land on the next relevant sentence even if its position has shifted. [Lumen’s source marker format](../Lumen/Research.swift) · [Sample research margin](workspace.png)
