import Foundation
import PDFKit
#if !LUMEN_CHECK
@testable import Lumen
#endif

enum OutlineChecks {
    @MainActor static func run() throws {
        let temp = FileManager.default.temporaryDirectory.appending(path: "Lumen Outline \(UUID())")
        try FileManager.default.createDirectory(at: temp, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: temp) }
        let root = temp.appending(path: "Working Coast")
        let workspace = Workspace(recoveryRoot: temp.appending(path: "Recovery"))
        try workspace.openProject(root, create: true, recordRecent: false)
        let disk = ProjectFiles(root: root)
        let initial = try disk.load().0
        let chapter = initial.chapters[0], sheet = chapter.sheets[0]
        let promise = "Private premise about tides."
        workspace.edit("A tide gauge stands at the quay.")
        workspace.caret = NSRange(location: 4, length: 5)
        workspace.openOutline()
        try ManuscriptChecks.expect(workspace.outlining && workspace.outlineNotes.isEmpty && !FileManager.default.fileExists(atPath: disk.outlineFile.path), "An existing manuscript opens without creating planning data")
        try ManuscriptChecks.expect(try disk.readText(sheet) == workspace.text, "Opening the outline saves pending prose")
        try workspace.saveSynopsis(promise, for: .manuscript, replacing: "", project: initial.id)
        try workspace.saveSynopsis("Introduce the harbour.", for: .chapter(chapter.id), replacing: "", project: initial.id)
        try workspace.saveSynopsis("Describe the gauge.", for: .sheet(sheet.id), replacing: "", project: initial.id)

        try workspace.add(chapter: true, title: "Harbour records", selectNew: false)
        let second = try disk.load().0.chapters[1]
        try workspace.add(chapter: false, title: "A year of observations", to: second.id, selectNew: false)
        let planned = try disk.load().0.chapters[1].sheets[1]
        try ManuscriptChecks.expect(workspace.selected == sheet.id && workspace.caret == NSRange(location: 4, length: 5), "Planning another chapter preserves the draft selection")
        try workspace.saveSynopsis("Compare spring tides.", for: .sheet(planned.id), replacing: "", project: initial.id)
        try workspace.rename(planned.id, title: "Spring tides")
        try workspace.reorder(planned.id, by: -1)
        try workspace.reorder(second.id, by: -1)
        try ManuscriptChecks.expect(!workspace.drop(planned.id, onto: chapter.id), "A sheet cannot displace a chapter")
        try ManuscriptChecks.expect(workspace.drop(chapter.id, onto: second.id) && workspace.drop(second.id, onto: chapter.id), "The outline and sidebar share drag reordering")
        let book = try disk.load().0
        try ManuscriptChecks.expect(book.chapters[0].id == second.id && book.chapters[0].sheets[0].id == planned.id && workspace.synopsis(for: .sheet(planned.id)) == "Compare spring tides.", "Renaming and rearranging retain the same outline entries")
        let reading = try ReadingCopy(book: book, read: disk.readText)
        let compiled = try CompiledManuscript(book: book, files: disk, chapterID: nil)
        let pdf = PDFDocument(data: try compiled.pdf(title: book.title))?.string ?? ""
        for content in [reading.string, compiled.markdown, pdf] {
            guard let first = content.range(of: "Harbour records"), let last = content.range(of: chapter.title) else { throw CheckFailure("Missing outline chapters in the manuscript") }
            try ManuscriptChecks.expect(first.lowerBound < last.lowerBound && !content.contains(promise) && !content.contains("Compare spring tides."), "Read-through and exports follow outline order and omit private plans")
        }
        let (local, bytes) = try disk.readOutline()
        var remote = local
        remote[OutlineTarget.sheet(sheet.id).key] = "Another Mac edited this."
        try disk.write(JSONEncoder().encode(remote), to: disk.outlineFile, replacing: bytes)
        try workspace.saveSynopsis("Plan changed here.", for: .chapter(chapter.id), replacing: "Introduce the harbour.", project: initial.id)
        do {
            try workspace.saveSynopsis("Stale edit", for: .sheet(sheet.id), replacing: "Describe the gauge.", project: initial.id)
            throw CheckFailure("Concurrent edits to the same synopsis must be detected")
        } catch is CheckInput { }
        try ManuscriptChecks.expect(workspace.synopsis(for: .sheet(sheet.id)) == "Another Mac edited this.", "An independent edit merges and a competing edit preserves the saved text")
        let (beforeRefresh, previousBytes) = try disk.readOutline()
        var synced = beforeRefresh
        synced[OutlineTarget.sheet(planned.id).key] = "A newly synced plan."
        try disk.write(JSONEncoder().encode(synced), to: disk.outlineFile, replacing: previousBytes)
        try workspace.refresh([disk.outlineFile])
        try ManuscriptChecks.expect(workspace.synopsis(for: .sheet(planned.id)) == "A newly synced plan.", "An open outline reflects edits delivered by the project monitor")
        workspace.openDraftFromOutline(planned.id)
        try ManuscriptChecks.expect(!workspace.outlining && workspace.selected == planned.id && workspace.text.isEmpty, "A planned sheet opens directly for drafting")
        try workspace.openProject(temp.appending(path: "Other"), create: true, recordRecent: false)
        try workspace.openProject(root, recordRecent: false)
        workspace.openOutline()
        try ManuscriptChecks.expect(workspace.synopsis(for: .manuscript) == promise && workspace.synopsis(for: .chapter(chapter.id)) == "Plan changed here.", "Premise and chapter synopsis survive reopening")
        try workspace.saveSynopsis("", for: .manuscript, replacing: promise, project: initial.id)
        try ManuscriptChecks.expect(try disk.readOutline().notes[OutlineTarget.manuscript.key] == nil, "Removing the premise clears only that entry")

        workspace.select(sheet.id)
        var source = Source()
        source.title = "Harbour notebook"
        source.excerpt = "The gauge stood at the quay."
        try workspace.keep(source, takeaway: "Introduce the gauge here.")
        workspace.edit("A tide gauge " + source.marker)
        let passage = NSRange(location: 2, length: 4)
        let anchor = try ReadThroughChecks.require(PassageAnchor(sheetID: sheet.id, backingID: sheet.file,
            text: workspace.text, range: passage), "Missing passage anchor")
        let comment = try workspace.markPassage(anchor, comment: "Check the date.", chapter: chapter.title)
        try workspace.moveSheet(sheet.id, from: chapter.id, to: second.id)
        let moved = try disk.load().0
        let opening = try ReadThroughChecks.require(moved.chapters.first(where: { $0.id == chapter.id })?.sheets.first, "Missing opening sheet")
        try ManuscriptChecks.expect(opening.id != sheet.id && (try disk.readText(opening)).isEmpty, "Moving the last sheet leaves a writable chapter")
        try ManuscriptChecks.expect(workspace.chapter?.id == second.id && workspace.chapter?.sheets.last == sheet, "The active sheet and its backing file move together")
        try workspace.jumpToNote(comment)
        try ManuscriptChecks.expect(workspace.selected == sheet.id && workspace.caret == passage && workspace.synopsis(for: .sheet(sheet.id)) == "Another Mac edited this.", "The comment and synopsis follow the moved prose")
        workspace.revealSource(source.id)
        try ManuscriptChecks.expect(workspace.highlightedSource == source.id && workspace.sources.first?.uses.map(\.chapter) == [chapter.id], "The citation opens and the takeaway stays in its original chapter")
        let destinationDraft = try CompiledManuscript(book: moved, files: disk, chapterID: second.id)
        let originDraft = try CompiledManuscript(book: moved, files: disk, chapterID: chapter.id)
        try ManuscriptChecks.expect(destinationDraft.markdown.contains(source.title) && !originDraft.markdown.contains(source.title), "Only the destination chapter exports the moved citation")
    }
}
