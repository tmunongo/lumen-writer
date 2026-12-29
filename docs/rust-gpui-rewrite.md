# Lumen desktop rewrite in Rust and GPUI

**Proposal.** Keep the Swift app available on macOS while we test whether one Rust app can serve macOS, Windows and Linux. Keep the same local project folders so writers can go back to Swift without converting a manuscript.

The first decision is whether GPUI can deliver Lumen's writing experience. The first usable release is a local blog editor. A post exercises the whole path from outline to publication in one chapter. It lets us test the shared editor, storage and export design before taking on book research, pagination or video assets.

## Try the prototype

On `rewrite/rust-gpui`, use Rustup and the [GPUI platform prerequisites](https://gpui.rs/docs/installation/). The checkout selects Rust 1.101.0. If macOS is using the standalone command line tools, run `export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer` in the current terminal to use Xcode for this build. GPUI Kit enables runtime shader compilation.

Run these from the repository root, one at a time.

| Command | What to try |
| --- | --- |
| `cargo run --locked -p lumen-desktop` | Edit the practice chapter. Select a phrase, apply bold or italic, toggle Show Markdown and Focus, then undo. Check the numbered citation and the amber mark on the second quotation. |
| `cargo run --locked -p lumen-desktop -- --long` | Type near the end of the 25,000-word practice draft, scroll and try a long paste. |
| `cargo run --locked -p lumen-desktop -- fixtures/Book` | Browse the Swift book using Previous and Next. Substitute `fixtures/Post` or `fixtures/Script` to try the other project kinds. |

**Practice drafts live in memory and are discarded on exit.** Passing a folder opens a read-only snapshot of its sheets. The prototype checks for referenced images and reads the notes, outline and comments. It does not display a research or shot inspector. Comment marks currently require an exact, unique match of the quotation and its context. Formatting commands operate on a selection within a single paragraph.

### Checks before the next stage

- `./scripts/check` on macOS reopens the Swift samples and compares exports with [the reference files](../fixtures/) before the existing checks. Keep the samples unchanged. Private book notes, takeaways, comments and unpublished blog prompts must stay out of public copy. Only the shooting copy includes images and cues.
- `cargo test --workspace --locked` exercises Rust project loading, blog Markdown output, GPUI input, presentation changes and read-only navigation. Run `cargo test --locked long_chapter -- --nocapture` for the insertion timing. It excludes drawing and cannot establish end-to-end typing latency.
- `LUMEN_SCREENSHOTS="$PWD/build/desktop" cargo run --locked -p lumen-desktop --example render` renders the practice chapter using Metal on macOS or WGPU on Linux. Check `prose.png` and `markdown.png`. This requires a compatible GPU.
- [Desktop CI](../.github/workflows/desktop.yml) builds and tests the Rust workspace on macOS, Windows and Linux. Record the actual results and the hands-on Stage 1 trials before deciding to proceed. Keep the Mac replacement decision separate from the editor decision.

## Stage 0 · Capture what works today

- Run [`./scripts/check`](../scripts/check) on a Mac. Record existing failures and the 25,000-word insertion timing. Record a short writing session with the same text, font size and window width for comparison. Separate automated results from the [outstanding hands-on checks](../README.md#verification).
- Use the [Swift checks](../LumenTests/) to create three small, synthetic project folders with expected exports. Include a legacy book with shared research, a repeated quotation and a comment, a partially drafted post, and a script with images and a silent beat. Include goals, icons, non-ASCII filenames and both forms of source marker.
- Save these as read-only fixtures. Run every editing trial on a fresh copy. Keep Swift changes focused on fixes and update fixtures if behavior changes.

**Done when** Swift reopens each fixture, the expected public and private text is documented, and the same trials can be repeated on another machine.

## Stage 1 · Decide whether to use GPUI

Budget one working week for a decision, with no commitment to the full port. Build one window with a single in-memory sheet. Start with [GPUI Kit's multiline control](https://gpui-kit.com/component/textarea/). Test whether it can display styled prose, hide Markdown punctuation and show a numbered citation while keeping selection and undo correct. This is the first experiment because [Lumen's editor](../Lumen/WritingTextView.swift) already does all three.

Use a compatible pair of `gpui` and `gpui_platform` releases and commit `Cargo.lock`. GPUI [supports the three desktop targets](https://gpui.rs/) and [can introduce breaking changes before 1.0](https://gpui.rs/docs/reference/versioning/). Run Rust builds and tests in CI on all three from the first change. Run these trials on actual desktops.

| Trial | Passing result |
| --- | --- |
| Type and revise | Compose Japanese or Chinese text, cancel composition, paste, select across wrapping lines and undo formatting. No dropped or doubled text, broken emoji or misplaced caret. |
| Change presentation | Toggle Show Markdown and Focus around bold text, a citation and a comment highlight. The same words remain selected and typing continues in place. |
| Use assistive technology | Navigate, read, select and replace a sentence with VoiceOver, Narrator and Orca on their respective platforms. Check Mac dictation. Verify [accessible text and selection](https://gpui.rs/docs/app/accessibility/) as well as controls. |
| Edit a long chapter | Repeat the [native insertion trial](../LumenTests/NativeEditorChecks.swift) and type and scroll through 25,000 words. Compare insertion time on the same Mac. Record input-to-paint latency separately on each desktop and investigate visible stalls. |

**Decision.** Proceed if these trials pass and the editor implementation is maintainable. If the control falls short, document the missing behavior and estimate a custom editor before committing. If basic editing or accessibility remains unreliable, pause the UI rewrite. Swift remains usable and the fixtures still serve a later Rust port.

## Stage 2 · Open existing projects safely

Keep Rust alongside Swift in this repository. Start with two crates. `lumen-core` owns project files, text operations and exports and can run its tests without a window. `lumen-desktop` owns GPUI views, input, focus and OS integration. Keep a single Markdown source for each draft. Map visible selections to UTF-8 byte ranges there and convert UTF-16 offsets at the editor interface. Test combining marks, emoji, repeated phrases and CRLF.

Implement read-only open first. Follow [Manuscript.swift](../Lumen/Manuscript.swift) for version 1 books with an optional project kind, version 2 single-chapter posts and scripts, unique IDs and filename rules. Preserve separate sheet and backing-file IDs, UUID casing, legacy filenames and stored file labels. Read `Notes/`, `Outline.json`, `Revision Notes.json` and `Visuals/` when present.

**Done when** all three desktops can browse the same fixtures without changing a byte. Unsupported versions, duplicate IDs, missing files and malformed data produce actionable errors. An unavailable draft must never open as an editable blank sheet.

## Stage 3 · Trust local saves and recovery

Port the save behavior in [Workspace.swift](../Lumen/Workspace.swift) and [ProjectFiles](../Lumen/Manuscript.swift). Begin with local copies only.

- Serialize saves per project. Start with the existing 350 ms autosave delay. Flush on sheet change, window deactivation, close and quit. Prevent duplicate writable opens. Keep the draft available if saving and recovery both fail.
- Compare the original bytes under write coordination before atomic replacement. Detect external edits and folder moves. On conflict keep the disk version, save the local alternative in recovery, explain where it went and offer reload. Watcher notifications alone cannot protect a save.
- Write new backing files before publishing the manifest. For a split, retain the original file and the first sheet's identity. Preserve unrelated metadata when editing a manifest. Refuse writes that would discard unsupported data.

**Done when** failure tests cover interrupted splits, stale sheet and chapter order, full disk and permission loss. Exchange copies between Swift and Rust in both directions for all project kinds. Verify contents, IDs, order, comments and assets on a case-sensitive filesystem too.

## Stage 4 · Finish a blog post end to end

Build the shared workspace following [Lumen's design](../DESIGN.md). Include the adjustable writing column, light and dark appearance, Focus, formatting and lists, find and return, private comments, counts, goals and caret restoration. Keep undo isolated across sheets. Compare sentence counts with Apple's tokenizer and check reading time against rendered prose.

Let writers create a post, paste bullets, draft out of order, reorder paragraphs, promote subheadings and edit the headline. From preview they should be able to jump back to a paragraph or copy or save Markdown.

**First private alpha.** Write and publish a post on each OS using [the post trial](writing-workflow-opportunities.md#blog-post). Reopen at the last sentence. Compare exported Markdown with [ShortFormChecks](../LumenTests/ShortFormChecks.swift). Prompts, unfinished bullets and comments stay private.

## Stage 5 · Complete the other two workflows

Each row is a separately testable delivery. Start with scripts because they reuse the post structure. Book work can begin independently after Stage 4.

| Delivery | Acceptance trial |
| --- | --- |
| YouTube scripts | Move a beat with shot notes and PNG/JPEG references. Rehearse, then export spoken text and standalone HTML. Only spoken text affects duration. The shooting copy embeds images, escapes cues and retains silent beats. |
| Book structure | Create chapters, import Markdown, split, rename, drag and move sheets. Edit the premise and synopses. [Move a chapter's last sheet](../LumenTests/OutlineChecks.swift) and verify its metadata travels and the original chapter remains writable. |
| Research and revision | Reuse a source with separate chapter takeaways. Follow a citation and return. In [read-through](../LumenTests/ReadThroughChecks.swift), review cited and uncited sources, comment, split or reformat the passage and return to it. Flag ambiguous matches. Navigate revision findings while skipping quotations and source markers. |
| Book exports | Compile one chapter and the whole manuscript to Markdown and paginated PDF. Verify order, attribution, links, page breaks and missing-source errors. Search both outputs for private fixture text. Compare PDF content and layout without requiring identical PDF bytes. |

**Done when** the [three writing trials](writing-workflow-opportunities.md) pass across desktops and Swift can still reopen every edited project.

## Stage 6 · Release by platform

- Finish platform menus, shortcuts, file pickers, recent projects, multiple windows and icon import. Preserve Mac symbol names with portable fallback artwork. Check keyboard navigation, scaling, accessibility and sustained writing on installed builds. Test Linux under Wayland and X11.
- Keep iCloud writing disabled until a Mac adapter reproduces [file coordination, download state and conflict archival](../Lumen/ProjectMonitor.swift). Test two Macs offline and reconnect with separate sheets, competing edits and conflicting chapter orders. Test cloud-only files offline. Archive every alternative before resolving conflicts. Cross-platform sync is a separate product decision.
- Ship a separately named preview with its own preferences. Test installation, upgrade and removal on clean machines using signed and notarized macOS builds, a signed Windows installer and a Linux package. Release each platform when its checks pass.

**Mac replacement decision.** Keep Swift available until a complete chapter has been written and exported in Rust, the recovery and iCloud trials pass, and the latest Rust-edited copy reopens in Swift. To roll back, close Rust, back up the whole project and any recovery copies, then open the project in Swift. Never run both editors against the same working folder.
