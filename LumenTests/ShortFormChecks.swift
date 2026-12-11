import Foundation
#if !LUMEN_CHECK
@testable import Lumen
#endif

enum ShortFormChecks {
    @MainActor static func run() throws {
        let root = FileManager.default.temporaryDirectory.appending(path: "Lumen formats \(UUID())")
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let model = Workspace(recoveryRoot: root.appending(path: "Recovery"))
        let blog = root.appending(path: "Tide marks")
        let script = root.appending(path: "Reading the quay")
        try model.openProject(blog, create: true, kind: .blogPost, recordRecent: false)
        try model.addPrompts("- opening thought\r\n\r\n• The notebook\n3. unfinished")
        let bullets = model.book!.chapters[0].sheets
        try ManuscriptChecks.expect(bullets.map(\.title) == ["opening thought", "The notebook", "unfinished"], "Paste one outline item per line")
        model.select(bullets[1].id)
        let articleBody = "Read the [source](https://example.org/note).\n\n- An authored list"
        model.edit(articleBody)
        try model.updatePart(bullets[1].id) { part, _ in part.publishHeading = true }
        model.select(bullets[0].id)
        model.edit("Then follow the line.")
        try ManuscriptChecks.expect(model.drop(bullets[1].id, onto: bullets[0].id), "Reorder by the outline point")
        let article = "# Tide marks\n\n## The notebook\n\n\(articleBody)\n\nThen follow the line.\n"
        try ManuscriptChecks.expect(try model.shortDraft().article == article, "Publish only drafted body and promoted headings, in preview order")
        let blogCaret = NSRange(location: 4, length: 0)
        model.caret = blogCaret

        try model.openProject(script, create: true, kind: .youtubeScript, recordRecent: false)
        try model.addPrompts("* Wide shot\n- Reveal\n- Silent shot")
        let beats = model.book!.chapters[0].sheets
        model.edit("At the **quay**.")
        model.select(beats[1].id)
        model.edit("Look [here](https://example.org/photo).")
        let note = "Hold <close> & cut to the notebook."
        let duration = try model.shortDraft().spokenSeconds
        try model.updatePart(beats[1].id) { part, _ in part.shotNotes = note }
        let input = root.appending(path: "Reference & detail.png")
        let png = Data(base64Encoded: "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGPQL24GAAH6ASZzXw1cAAAAAElFTkSuQmCC")!
        try png.write(to: input)
        try model.attachVisuals([input], to: beats[1].id)
        try FileManager.default.removeItem(at: input)
        try model.updatePart(beats[2].id) { part, _ in part.shotNotes = "Hold in silence." }
        try model.reorder(beats[1].id, by: -1)
        try ManuscriptChecks.expect(try model.shortDraft().spokenSeconds == duration && duration == 2, "Only rendered narration contributes to duration")
        model.edit("Look at the **ring**.")
        model.caret = NSRange(location: 3, length: 0)
        try model.openProject(blog, recordRecent: false)
        try ManuscriptChecks.expect(model.kind == .blogPost && model.selected == bullets[0].id && model.caret == blogCaret, "Restore blog workflow and drafting position")
        try ManuscriptChecks.expect(try model.shortDraft().article == article, "Reopen blog with outline prompts private")
        try model.openProject(script, recordRecent: false)
        let draft = try model.shortDraft()
        try ManuscriptChecks.expect(model.kind == .youtubeScript && model.sheet?.id == beats[1].id && model.sheet?.shotNotes == note, "Restore the edited beat with its original cues")
        try ManuscriptChecks.expect(draft.narration == "Look at the ring.\n\nAt the quay.", "Rehearsal copy contains spoken lines in playback order")
        let html = try draft.shootingCopy(files: model.files!)
        try ManuscriptChecks.expect(html.contains(png.base64EncodedString()) && html.contains("Reference &amp; detail.png"), "Portable shooting copy contains the actual project-owned image")
        let cue = try ReadThroughChecks.require(html.range(of: "Hold &lt;close&gt; &amp; cut"), "Missing escaped shot note")
        let wideShot = try ReadThroughChecks.require(html.range(of: "Wide shot"), "Missing second beat")
        try ManuscriptChecks.expect(cue.lowerBound < wideShot.lowerBound && html.contains("Hold in silence."), "Shooting copy preserves cue ownership and silent beats")

        let legacy = root.appending(path: "Manuscript")
        try model.openProject(legacy, create: true, recordRecent: false)
        let manifest = try Data(contentsOf: model.files!.manifest)
        try ManuscriptChecks.expect(String(decoding: manifest, as: UTF8.self).contains("projectKind") == false && model.kind == .book, "Books keep the legacy manifest format")
        try model.openProject(script, recordRecent: false)
        try model.openProject(legacy, recordRecent: false)
        try ManuscriptChecks.expect(model.kind == .book && model.chapter?.title == "Chapter One", "Open an untyped manuscript directly as a book")
    }
}
