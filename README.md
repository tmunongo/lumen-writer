# Lumen

Lumen is a local-first writing app for books, blog posts and YouTube scripts. Start with an outline, write one section at a time, then preview and export the whole piece. Drafts live in your project folder as Markdown files.

Lumen is built with Rust and GPUI for macOS, Windows and Linux. The last Swift-only version is preserved on [archive/swift](https://github.com/tmunongo/lumen-writer/tree/archive/swift).

![Lumen desktop showing a book draft, chapter list, word goals and a cited source in the research panel](docs/desktop.png)

## Try the desktop preview

Check [GitHub Releases](https://github.com/tmunongo/lumen-writer/releases) for a build matching your operating system and processor. If none is available, [build from source](#build-from-source). The preview builds lack publisher signatures and notarization, so your operating system may warn you or block the app.

- **Windows** — Run the downloaded `.exe`.
- **macOS** — Unzip the download, move `Lumen.app` to Applications and open it.
- **Linux x86_64** — In the download directory, run `chmod +x lumen-desktop-Linux-x86_64.AppImage` and then `./lumen-desktop-Linux-x86_64.AppImage`. If FUSE is unavailable, try adding `--appimage-extract-and-run`.

Choose **Try an unsaved sample** to explore the editor. To save your work, pick a project type, name the project and choose a local folder. Enter one chapter, point or beat per line, or leave the outline blank for a single draft. Select **Create Project** to start writing.

**Use local test projects.** The preview autosaves projects created in its wizard. Existing Swift projects open read-only. Keep a backup of the whole folder and avoid editing the same folder in both apps. The preview lacks iCloud coordination. If a draft changes on disk, look for `Recovered draft - <id>.md` in the project folder before reopening.

## Write and export

Use the **…** menu on the selected chapter, section or beat to rename it or move it up or down. For blog posts, choose **Publish as subheading** to include a section title in the article. For scripts, choose **Shot notes** to add cues to the shooting copy.

Use **Search project** to jump between drafts, **Format** to style a passage and **Focus** to hide distractions. Set separate word goals for the project and the current draft. Open **Preview** to review the text before exporting.

| Project | Writing workflow | Export |
| --- | --- | --- |
| Book | Keep private chapter notes, cite sources and use **Compile** to choose chapters, page layout and typography. | Markdown or paginated PDF |
| Blog post | Draft each outline point separately and preview the finished sections in order. | Markdown or paginated PDF |
| YouTube script | Write narration beat by beat and preview the spoken lines. | Plain text narration or a standalone HTML shooting copy with any existing notes and images |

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

## Publish a desktop release

[Desktop CI](.github/workflows/desktop.yml) builds and tests pushes and pull requests on all three operating systems. To try a branch build, open [Actions](https://github.com/tmunongo/lumen-writer/actions/workflows/desktop.yml), select the push run and download your platform under **Artifacts**. Unzip the artifact to get the package. Pull requests run checks only.

Only a pushed tag matching `v` plus the [workspace version](Cargo.toml) can publish a GitHub Release. A tag such as `v0.2.0-rc.1` produces a prerelease.

1. Check the version with `just version`. To change it, use `just bump patch` or `just set-version 0.2.0-rc.1` and commit both `Cargo.toml` and `Cargo.lock`. The version recipes require Python 3.
2. Run `just check` on the commit you want to release.
3. From that commit, create and push the tag in Bash or Zsh.

```sh
tag="v$(just version)"
git tag "$tag"
git push origin "refs/tags/$tag"
```

After all three builds pass, CI publishes the Windows EXE, zipped macOS app and Linux AppImage with generated release notes. Each filename includes its operating system and CPU architecture.
