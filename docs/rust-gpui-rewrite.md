# Lumen desktop rewrite in Rust and GPUI

Rust and GPUI are the focus of desktop development. The [Swift archive](https://github.com/tmunongo/lumen-writer/tree/archive/swift) preserves the previous implementation for reference.

The first decision is whether GPUI can deliver Lumen's writing experience. The first usable release is a local blog editor. A post exercises the whole path from outline to publication in one chapter. It lets us test the shared editor, storage and export design before taking on book research, pagination or video assets.

## Try the prototype

On `rewrite/rust-gpui`, use Rustup and the [GPUI platform prerequisites](https://gpui.rs/docs/installation/). The checkout selects Rust 1.101.0. If macOS is using the standalone command line tools, run `export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer` in the current terminal to use Xcode for this build. GPUI Kit enables runtime shader compilation.

Run `just` in the repository root to list recipes. Use `just dev`, `just dev fixtures/Book` or `just dev --long` to launch. `just check` runs formatting, Clippy, the build, workspace tests and the fixture diff. `just render` captures desktop views and `just test-pdf` exercises the browser-backed printing path.

Both Rust crates inherit the root workspace version. Use `just version` to inspect it, `just bump patch`, `just bump minor` or `just bump major` for the next numeric version, and `just set-version 1.0.0-rc.1` for an exact SemVer. Both commands require Python 3, update and commit only `Cargo.toml` and `Cargo.lock` offline and create the matching local Git tag. [Publishing](../README.md#publish-a-desktop-release) is a separate step. A numeric bump clears prerelease and build suffixes. Run `just test-version` to test versioning in a disposable workspace.

The equivalent Cargo launch commands follow.

| Command | What to try |
| --- | --- |
| `cargo run --locked -p lumen-desktop` | Choose Book, Blog Post or YouTube Script. Enter a name, choose a folder and optionally enter one chapter, point or beat per line. Select **Create Project** and start typing. |
| `cargo run --locked -p lumen-desktop -- --long` | Type near the end of the 25,000-word practice draft, scroll and try a long paste. |
| `cargo run --locked -p lumen-desktop -- fixtures/Book` | Browse the Swift book using Previous and Next. Substitute `fixtures/Post` or `fixtures/Script` to try the other project kinds. |

The wizard creates a new subfolder and opens the first draft. A blank outline gives you one draft. To test navigation, start with two lines, write in each draft, then use **Search project** in the title bar to find a heading or phrase. Press Enter to open the first match or choose one in the sidebar. Close and reopen the named subfolder with **Open Project** to check your edits. Use Cmd on Mac or Ctrl on Windows and Linux with N for new, O for open, P for search and S for save.

In a writable book, choose **+ Chapter** beside **Manuscript**, enter the title and press Enter. Lumen saves the current draft, appends a chapter with an opening sheet and puts the caret there. Escape cancels. If you see **Read only**, open a project created with the desktop wizard.

Set an optional **Word goal** in the wizard or click **Project** or **Draft** under **Word goals** in the sidebar. Save an empty field to clear a target. Project progress includes all drafts and the current unsaved text. Counts use whitespace-separated words, matching Swift. A draft target belongs to the selected sheet, point or beat. The desktop app leaves other Swift goal measures alone.

Open **Research** or press Option–Cmd–R on Mac (Ctrl–Alt–R on Windows and Linux). Under **Notes**, posts and scripts share a private notebook across sections or beats. Use **Add reference** to link text to a source. These references are left out of previews and exports, including shooting copies. Use **Shot notes** in the beat menu for cues that should appear in the shooting copy.

In a book, save private chapter notes, add a source, then use **Insert citation** to place its numbered marker at the caret. If text is selected the citation goes after it. In another chapter, choose the source under **Use existing source** and add a separate takeaway. The source details are shared across chapters. Removing it from one chapter keeps existing citations and other chapters intact. Use **Done** to return to writing. In a narrow window, Research temporarily replaces the chapter list. Previous and Next remain available.

**Storage and sync.** Lumen uses ordinary filesystem operations for every project. A sync client can replicate the [whole folder](../README.md#work-across-devices). New projects use a visible `Lumen.project` file containing the project ID. Older desktop projects use `.lumen-desktop`. Without a matching marker the project opens read-only. Draft edits autosave after 350 ms. The local file lock cannot coordinate separate devices. If the saved text changed on disk, look for `Recovered draft - <id>.md` in the project folder. The affected draft is protected until review. Other drafts remain available.

**Sources** lists all sources in the project, including unused ones. Select a reference to jump to its location.

Select text and choose **Comments → Add comment**, or press Cmd–Shift–M on Mac (Ctrl–Shift–M on Windows and Linux). Use **Jump** to revisit a passage, **Edit** to change the comment or **Resolve** to remove it. Lumen looks for the quotation and uses nearby words to distinguish repeated phrases. If the passage changed or the match is ambiguous, the comment stays in the list with the original quotation. Comments never appear in exports.

**Try an unsaved sample** opens the practice chapter in memory. Select a phrase, apply bold or italic, toggle Show Markdown and Focus, then undo. Check the numbered citation and the amber mark on the second quotation.

Use **Format** to apply Body, Heading, Subheading, Block Quotation or Bulleted List to the current line or selected lines. Select text for Bold or Italic (Cmd/Ctrl+B or Cmd/Ctrl+I). Return continues a list and exits an empty bullet. **Show Markdown** reveals the source.

**Preview** saves pending edits and opens a reading view. In books, switch between **Manuscript** and the current **Chapter**. Citations become numbered footnotes. Posts include drafted sections with published headings. Script previews show the spoken text. **Done** or Escape restores the editing selection. The reader leaves external images unloaded.

### Compile a book

Open **Preview** in a book. **Compile** shows or hides the settings alongside the reading view.

1. In **Contents**, select the chapters to include. The scope changes to **Selection** when chapters are excluded. New chapters are included by default. **Chapter** always shows the current chapter on its own, even when excluded from the manuscript.
2. In **Format**, select **Reading copy**, **Submission** or **Large print**. Submission starts with 12 pt Times New Roman, double spacing, half-inch indents, US Letter, a separate title page and chapter breaks. Adjust these to your recipient’s requirements.
3. Choose chapter titles, numbers, or both. In chapters with multiple sheets, keep sheet titles, use scene breaks, or run the text together. Add an optional byline and contents list for a manuscript. Chapter numbers and citations follow the included text in order.
4. **Save settings for this book** stores the format and chapter selection in `Compile.json` beside the writable project’s manifest. It leaves manuscript text unchanged. Closing Preview discards unsaved settings. Read-only books support temporary changes.
5. **Export** uses the visible selection. Markdown carries the structure. The reading view is continuous. Check the PDF for the final paper size, page count, title page, paragraph indents and printed page breaks.

In **Preview → Export**, copy Markdown or save the displayed book, chapter or post as Markdown or a paginated reading PDF. PDF export uses a locally installed Chrome, Edge or Chromium in a temporary profile. Choose a new filename. Exports leave existing files untouched. For scripts, copy narration, save it as plain text or save a standalone HTML shooting copy that includes shot notes, silent beats and embedded reference images.

### Checks before the next stage

- `./scripts/check` on macOS reopens the Swift samples and compares exports with [the reference files](../fixtures/) before the existing checks. Keep the samples unchanged. Private book notes, takeaways, comments and unpublished blog prompts must stay out of public copy. Only the shooting copy includes images and cues.
- `cargo test --workspace --locked` exercises the wizard, chapter creation, word goals, research, search, autosave, reopening, conflict recovery, preview, exports, GPUI input, presentation changes and read-only navigation. Run `cargo test --locked long_chapter -- --nocapture` for the insertion timing. It excludes drawing and cannot establish end-to-end typing latency.
- `cargo test --locked -p lumen-core paginated_pdf -- --ignored` prints a multi-page fixture using an installed browser.
- `LUMEN_SCREENSHOTS="$PWD/build/desktop" cargo run --locked -p lumen-desktop --example render` uses Metal on macOS or WGPU on Linux. Check `wizard.png`, `compact.png`, `writing.png`, `format.png`, `preview-workspace.png`, `preview-chapter.png`, `compile.png`, `selection.png`, `export.png`, `unset-goals.png`, `dark.png`, `research-writing.png`, `comments.png`, `sources.png`, `research-chapter.png`, `source-form.png`, `chapter.png`, `workspace.png`, `prose.png` and `markdown.png`. Verify the actual glass backdrop separately in a live window.
- [Desktop CI](../.github/workflows/desktop.yml) builds and tests the Rust workspace on macOS, Windows and Linux. Record the actual results and the hands-on Stage 1 trials before deciding to proceed. Keep the Mac replacement decision separate from the editor decision.

## Stage 0 · Capture what works today

- Run [`./scripts/check`](../scripts/check) on a Mac. Record existing failures and the 25,000-word insertion timing. Record a short writing session with the same text, font size and window width for comparison. Separate automated results from the [outstanding hands-on checks](macos.md#verification).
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

## Stage 2b · Test the workspace with new projects

The branch now opens in the project wizard. Test each type with an empty outline and with several named sections. Check that a duplicate name leaves the existing project and the form intact. Write in two sections, search for a phrase from the title bar, reopen the project and compare both drafts. Keep the writing area opaque when the backdrop changes.

**Next parity check.** Add points and beats to existing short projects. Use **…** on the selected draft to rename it or move it up or down. Reopen and verify draft identities and export order. Section removal remains open work. Test keyboard navigation, the native folder chooser, window controls, contrast and sidebar blur on each desktop. Keep structural edits on test projects until the recovery checks below pass.

## Stage 3 · Local saves and recovery

Each installation keeps a device ID and per-project SQLite journal under `Lumen/Revisions` in local application data. The journal identifies drafts by sheet UUID. A rolling entry protects changed text before the Markdown replacement. Lumen records checkpoints at the start of editing, after five minutes of writing, on explicit saves and when leaving a draft. A crash can leave a rolling entry, which is recovered on the next open.

Each shared checkpoint has a JSON record of its parents, device, time and content hash plus a separate text file. History starts when a writable desktop project opens. Swift fixtures stay read-only. File watchers and checks on activation and navigation detect changes. Unknown external edits require review. A sync client may use a conflict-copy filename that Lumen cannot identify. Verify the original file and any provider copies before discarding anything.

On open, Lumen keeps local checkpoints from the last day, then hourly samples for a week, daily samples for a month and weekly samples within a 500 MB per-project text budget. Recent history, the latest local versions, pinned copies and unresolved conflict ancestry can exceed that budget. Only the originating device prunes its superseded shared text after 30 days. Ancestry records remain. No filesystem operation establishes that every device has received a revision.

The manuscript and outline use separate checkpoint streams in the same journal. Structural review compares the folder version and a competing checkpoint, keeps new drafts from both and rechecks the files and revision heads before saving. It can recognize JSON conflict copies whose names start with `Manuscript` or `Outline` followed by a space, dash, underscore or opening parenthesis. Source details, shot notes, goals and the private outline may appear in plaintext checkpoint files. Comments, chapter note files and image contents need their own backups.

### Two-device release check

Use disposable projects on Windows and macOS with Proton Drive, then repeat on two Macs with iCloud Drive. Keep separate backups.

1. Sync a two-chapter book and verify that both devices open the same text. Disconnect one device, edit different chapters and reconnect. Check that both edits survive.
2. Disconnect again, edit the same paragraph on both devices and reconnect. Review both alternatives. Edit the result, quit, reopen, finish resolving and verify both devices converge. Check that a third edit arriving during review survives.
3. Repeat with a missing draft and a partially downloaded project. Confirm that no empty sheet replaces unavailable text. Restore deliberately after sync settles.
4. Rename the same chapter differently offline. Add a different draft on each device, set a deadline on one and change the premise on both. Sync, review both comparisons, then verify order, additions, draft text and deadline on both devices after reopening.
5. Export the result and inspect it for deleted passages. Repeat the conflict trial with a post and script. Check offline access, keyboard navigation, window sizes and long chapters.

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
- Test synced folders on two devices using different providers and operating systems. Reconnect after offline edits to separate drafts, the same draft and chapter order. Check incomplete downloads, conflicting copies and missing files. Preserve both versions before resolving conflicts.
- Ship a separately named preview with its own preferences. Test installation, upgrade and removal on clean machines using signed and notarized macOS builds, a signed Windows installer and a Linux package. Release each platform when its checks pass.

**Release check.** Write and export a complete chapter, reopen it on a second device after sync finishes and verify recovery from a conflicting edit. Keep a separate backup for these trials.
