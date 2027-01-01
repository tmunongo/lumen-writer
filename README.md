# Lumen

Lumen is a local-first writing app for books, blog posts and YouTube scripts. Start with an outline, write one section at a time, then preview and export the whole piece. Drafts live in your project folder as Markdown files.

Lumen is built with Rust and GPUI for macOS, Windows and Linux. The last Swift-only version is preserved on [archive/swift](https://github.com/tmunongo/lumen-writer/tree/archive/swift).

![Lumen desktop showing a book draft, chapter list, word goals and a cited source in the research panel](docs/desktop.png)

## Try the desktop preview

Check [GitHub Releases](https://github.com/tmunongo/lumen-writer/releases) for a build matching your operating system and processor. If none is available, [build from source](#build-from-source). The preview builds lack publisher signatures and notarization, so your operating system may warn you or block the app.

- **Windows** — Run the downloaded `.exe`.
- **macOS** — Unzip the download, move `Lumen.app` to Applications and open it.
- **Linux x86_64** — In the download directory, run `chmod +x lumen-desktop-Linux-x86_64.AppImage` and then `./lumen-desktop-Linux-x86_64.AppImage`. If FUSE is unavailable, try adding `--appimage-extract-and-run`.

Choose **Try an unsaved sample** to explore the editor. To save your work, pick a project type, name the project and choose a folder. Enter one chapter, point or beat per line, or leave the outline blank for a single draft. Select **Create Project** to start writing.

### Reuse a project outline

In **New Project**, set the type, outline and optional word goal. If a project is open, **Use current project outline** fills these in for you. Under **My Templates**, enter a template name and choose **Save as template**.

Select a saved template to fill in a new project. You can edit the outline and goal before creating it. Each new draft starts empty. Templates stay on this device and contain only the template name, type, outline and project word goal. Deleting a template leaves existing projects intact.

## Work across devices

Choose any writable folder, including one managed by a sync app such as [iCloud Drive](https://support.apple.com/en-euro/guide/mac-help/mchl1a02d711/27/mac/27) or [Proton Drive](https://proton.me/support/proton-drive-macos-on-demand-sync). Lumen saves files locally. Your sync app transfers them between devices.

1. Keep the entire project folder available offline. Include `Lumen.project` or, for older desktop projects, the hidden `.lumen-desktop` file.
2. Close the project on one device and let both devices finish syncing before opening it on the other. **Saved locally** only confirms the local save.
3. Keep a separate backup. If versions diverge, open **Review changes**. A failed save may also leave a `Recovered draft - <id>.md` copy in the project folder. Check your sync app for additional conflict copies.

Swift projects open read-only. Older desktop builds may also open new projects read-only. Use the current build on each device.

### Automatic backups

Opening a writable project creates a ZIP of the project folder, including private notes, comments, images and shared revisions. Lumen keeps the latest seven successful archives per project under `Lumen/Backups/<project ID>` in the local application data directory. On macOS this is under `~/Library/Application Support`. A symlink or special file stops the backup and Lumen shows a warning.

To restore, extract the ZIP into a new folder and open it in Lumen. Keep another copy on a separate device. Local branches and writing statistics live in the device journal outside the ZIP.

## Review and restore a draft

Choose **… → Version History** on a chapter, post section or script beat, or press **Shift+Cmd+H** on Mac and **Shift+Ctrl+H** elsewhere. Select an earlier version to compare it with the current draft. **Restore selected** makes the selected text current and records a new revision.

![Version History showing two passages side by side with an editable result below](docs/version-history.png)

If two devices changed a draft, look for **Review** in the sidebar. Lumen protects the affected draft while you continue writing elsewhere. Wait for any pending downloads before resolving missing files.

1. Choose **Review changes**. **Previous** and **Next** (Shift+F7 and F7) move both panes between changed passages.
2. **Use passage** takes the wording from either pane. Edit **Result** directly to combine the two. **Back to writing** saves the unfinished comparison on this device.
3. **Save resolution** publishes the result to the draft. **Keep both** keeps the current draft and saves the alternative as a separate `Recovered draft - <id>.md` file in the project folder. If the file changes again, reopen history to review the new version.

### Review changes to project structure

If devices disagree about chapter order, titles, goals or outline entries, select **Review structure**. Compare the proposed results side by side. Both keep added drafts. Lumen combines independent field changes when a shared earlier version is available. Choose which side to use for overlapping edits, or select **Review later** and continue drafting. Review manuscript and outline conflicts separately. Let pending downloads finish before deciding.

**Sharing a project also shares earlier text.** Lumen places plaintext checkpoints in `Revisions/`, including passages you later delete. Share an export when someone only needs the finished writing. Checkpoints also contain project metadata, source details and outline notes. Back up the whole folder to protect notes, comments and images.

### Try another version

Choose **… → Local branches → New branch** on a draft. Give the alternative a name and edit it normally. Switch back to **Main** from the same menu. Switching puts the selected text into the active Markdown file, so it changes the text used in exports and sync. Branches cover one draft’s text. Notes, structure and goals remain shared. Use **Version History** to compare earlier wording and bring passages back.

## Organize and revise

- Drag a row to another position in the sidebar. In a book, dragging within a chapter reorders sheets. Dragging across chapters moves the entire chapter. Use **Move sheet to** to transfer one sheet. Choose **… → Status** to assign a color and label. **Cut** is a label only. Use **Compile** to exclude chapters.
- Choose **Typewriter** in the editor toolbar to center the active line. It also works in Focus.
- Select **Session** under **Word goals** to set a target and see the last seven recorded writing days. Sessions start when you open a project. Counts track net words added or removed through normal drafting on this device.
- Choose **… → Find and replace** or press **Shift+Cmd+F** on Mac or **Shift+Ctrl+F** elsewhere. Select a result to jump to the first match, or choose **Preview** to check counts before **Replace all**. Searches are case-sensitive and include Markdown syntax in active draft bodies. Regular expressions support capture groups such as `$1`. An empty replacement deletes matches. Lumen checks for conflicts first and saves one draft at a time. If a save fails, check Version History for drafts already changed.

## Write and export

Use the **…** menu on the selected chapter, section or beat to rename it or move it up or down. For blog posts, choose **Publish as subheading** to include a section title in the article. For scripts, choose **Shot notes** to add cues to the shooting copy.

Choose **Import Markdown** from the same menu to append a UTF-8 Markdown file as a new chapter, section or beat. For books, place the caret between passages and choose **Split sheet at caret**. Name the new sheet, then use **Move sheet to** to place it at the end of another chapter. Each chapter needs at least one sheet. The menu also lets you edit the manuscript premise and private chapter and sheet synopses.

For posts, **Edit headline** changes the published title and leaves the folder name alone. For scripts, **Attach reference image** copies a PNG or JPEG into the project. The HTML shooting copy embeds it. Detaching removes it from the beat and keeps the file in the project folder.

Use **Search project** to jump between drafts, **Format** to style a passage and **Focus** to hide distractions. Select a project or draft word goal to set a target and optional deadline in YYYY-MM-DD format. Clear the date to remove the deadline or clear both fields to remove the goal. Open **Preview** to review the text before exporting.

In **Preview**, choose **Read through** to read every draft in order, including chapters excluded from compilation. **Open draft** returns to the editor. Select **Prose checks** to find repeated words and phrases, common English adverbs and sentences of 32 words or more. Select a finding to work on the passage. Reading estimates use 250 words per minute for books and posts and 150 for narration.

Select a passage in the editor and choose **Highlight** or **Comment** in the footer or right-click menu. You can use both on the same selection. Resolving the comment keeps any separate highlight. Use **Research → Comments** to revisit or remove either.

Open **Research** to keep notes, comment on selected text, or find every use of a source. Books have chapter notes and publish citations. Posts and scripts share notes across the project and keep references out of exports. Comments stay private in every format. Anyone with the project folder can read this material.

| Project | Writing workflow | Export |
| --- | --- | --- |
| Book | Keep private chapter notes, cite sources and use **Compile** to choose chapters, page layout and typography. | Markdown, paginated PDF, Word (.docx) or EPUB |
| Blog post | Draft each outline point separately and preview the finished sections in order. | Markdown, paginated PDF, Word (.docx) or EPUB |
| YouTube script | Write narration beat by beat and preview the spoken lines. | Plain text narration or a standalone HTML shooting copy with any existing notes and images |

Word and EPUB export run locally without a converter. Word maps headings, paragraphs, quotations and lists to paragraph styles. Links and source notes appear as text. Convert tables and raw HTML before Word export. Neither format embeds inline images. EPUB uses English language metadata and builds navigation from level one and two headings.

PDF export requires a local installation of Chrome, Edge or Chromium. See the [desktop guide](docs/rust-gpui-rewrite.md#try-the-prototype) for shortcuts, sample projects, compile settings and known limitations.

## Build from source

Install [Rustup](https://rustup.rs/) and the [GPUI platform prerequisites](https://gpui.rs/docs/installation/). The checkout pins Rust in [rust-toolchain.toml](rust-toolchain.toml). On macOS, select the full Xcode developer directory if your shell uses the standalone command line tools.

```sh
cargo run --locked -p lumen-desktop
```

With [just](https://just.systems/) installed, run `just` to list the available recipes.

| Command | Purpose |
| --- | --- |
| `just dev` | Launch the project wizard. |
| `just dev fixtures/Book` | Browse a read-only sample. Try `fixtures/Post` or `fixtures/Script` too. |
| `just dev --long` | Open a 25,000-word practice draft. |
| `just check` | Check formatting, run Clippy, build, test and check for changes to fixtures. |
| `just test-pdf` | Run the browser-backed PDF test. |
| `just release` | Build the optimized executable in `target/release/`. |
| `just package` | Build and package the app for the current computer in `target/release/`. |

On macOS, open `target/release/Lumen.app` or share its ZIP. On Windows, use Git Bash to package the standalone EXE. On Linux x86_64, packaging uses `curl` to download a checksum-verified copy of linuxdeploy and produces an AppImage. Linux still needs working graphics drivers.

## Check changes before committing

Run `just hooks` once per clone to set this repository’s Git hooks directory to `.githooks`. If you already use custom Git hooks, integrate `.githooks/pre-commit` into your existing hook instead. The hook checks staged whitespace and runs script syntax checks, Rust formatting and Clippy on a temporary copy of the staged project for code and tooling changes. It requires Python 3 and leaves unstaged edits alone. Run `just fmt` to format Rust, review the changes and stage them again.

Run `just check` for the full Rust checks and tests. Run `just test-version` after the build to exercise the release recipes offline in a disposable Git repository. Use `just test-pdf` with a local Chromium browser.

## Publish a desktop release

[Desktop CI](.github/workflows/desktop.yml) runs `just check` on all three operating systems, tests versioning on Linux and renders a PDF on macOS. A separate job checks scripts and workflows, scans commit history with Gitleaks and audits Cargo.lock against RustSec. To try a branch build, open [Actions](https://github.com/tmunongo/lumen-writer/actions/workflows/desktop.yml), select the push run and download your platform under **Artifacts**. Unzip the artifact to get the package. Pull requests run checks only.

Only a pushed tag matching `v` plus the [workspace version](Cargo.toml) can publish a GitHub Release. A tag such as `v0.2.0-rc.1` produces a prerelease.

1. Commit the changes you want to ship. Check the current version with `just version`.
2. Run `just bump patch` (or `minor` or `major`). For an exact version use `just set-version 0.2.0-rc.1`. Both commands require Python 3, update and commit only `Cargo.toml` and `Cargo.lock`, then create a matching local Git tag. They stop if either file has pending edits or the local tag already exists.
3. Run `just check`. When ready to publish, push the branch and tag together from the release commit in Bash or Zsh.

```sh
git push --atomic origin HEAD "refs/tags/v$(just version)"
```

After all three builds and the security and tooling checks pass, CI publishes the Windows EXE, zipped macOS app and Linux AppImage with generated release notes. Each filename includes its operating system and CPU architecture.
