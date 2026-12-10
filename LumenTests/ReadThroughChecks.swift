import AppKit
import SwiftUI
#if !LUMEN_CHECK
@testable import Lumen
#endif

enum ReadThroughChecks {
    @MainActor static func run() throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "Coastal Almanac \(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let model = Workspace()
        try model.openProject(folder, create: true, recordRecent: false)
        let files = try require(model.files, "Missing test project")
        let first = try require(model.sheet, "Missing first sheet")
        var source = Source()
        source.title = "Harbour log"; source.excerpt = "High tide at dawn."
        try model.keep(source, takeaway: "Compare the two observations.")
        let quote = "The tide changes."
        let prose = "🌊\nAt sunrise: \(quote)\nAt dusk: \(quote) Slowly this time. " + source.marker(number: 1) + "\nLater: " + source.marker
        model.edit(prose)
        let pending = (prose as NSString).range(of: quote, options: .backwards)
        try model.add(chapter: true, title: "The outer harbour")
        try model.keep(model.sources[0], takeaway: "Check whether the tide explains the delay.")
        model.edit("Across the channel the ferries waited.")
        model.openReadThrough()
        let book = try files.load().0
        let copy = try ReadingCopy(book: book, read: files.readText)
        try ManuscriptChecks.expect(copy.sections.map(\.sheet.id) == book.chapters.flatMap(\.sheets).map(\.id), "Read-through follows manuscript order")
        try ManuscriptChecks.expect(copy.string.contains("the ferries waited"), "Opening read-through flushes unsaved prose")
        let cited = try require(copy.citations.first?.entries.first, "Missing chapter sources")
        try ManuscriptChecks.expect(cited.places.count == 2, "Citations include current and older marker formats")
        try ManuscriptChecks.expect((copy.string as NSString).substring(with: cited.places[0].range) == source.marker(number: 1), "Evidence jumps to exact manuscript marker")
        try ManuscriptChecks.expect(copy.citations[1].entries.first?.places.isEmpty == true, "A source cited elsewhere is still uncited here")
        try model.draftWithSource(source.id, chapterID: book.chapters[1].id)
        try ManuscriptChecks.expect(model.chapter?.id == book.chapters[1].id && model.highlightedSource == source.id && model.inspector, "Unused source opens in the right chapter")
        model.openReadThrough()
        let body = copy.sections[0].bodyRange
        let range = NSRange(location: body.location + pending.location, length: pending.length)
        let anchor = try require(copy.anchor(for: range), "Unable to anchor selected sentence")
        try ManuscriptChecks.expect(anchor.quote == quote && anchor.sheetID == first.id, "Rendered selection maps to UTF-8 draft using UTF-16 offsets")
        try ManuscriptChecks.expect(copy.anchor(for: NSRange(location: body.location - 1, length: 3)) == nil, "Headings cannot be attached to an unrelated sheet")
        try model.markPassage(anchor, comment: "Explain the difference at dusk.", chapter: book.chapters[0].title)
        let note = try require(files.readRevisionNotes().0.first, "Private note was not persisted")
        let export = try CompiledManuscript(book: book, files: files, chapterID: nil)
        try ManuscriptChecks.expect(!export.markdown.contains(note.comment) && !export.readingText.contains(note.comment), "Revision notes stay out of both exports")
        model.select(first.id)
        model.edit("Earlier observations.\n" + prose)
        try model.flush()
        try model.jumpToNote(note)
        try ManuscriptChecks.expect(model.caret == (model.text as NSString).range(of: quote, options: .backwards), "Context distinguishes repeated sentences after insertions")
        let recolored = model.text.replacingOccurrences(of: "At dusk: The tide changes.", with: "At dusk: The **tide** changes.")
        model.edit(recolored)
        try model.jumpToNote(note)
        try ManuscriptChecks.expect((model.text as NSString).substring(with: model.caret) == "The **tide** changes.", "Formatting inside a commented passage keeps it attached to the same occurrence")
        model.edit("Earlier observations.\n" + prose)
        let cut = (model.text as NSString).range(of: "At dusk:").location
        model.caret = NSRange(location: cut, length: 0)
        try model.split(title: "Dusk")
        // The first sheet still contains the same words, but the note belongs to the second.
        try model.jumpToNote(note)
        try ManuscriptChecks.expect(model.sheet?.title == "Dusk" && model.sheetComments == [note], "Splitting a sheet preserves the actual annotated occurrence")
        model.edit("New wording replaces the marked passage.")
        try model.flush()
        try ManuscriptChecks.expect(files.readRevisionNotes().0 == [note], "Editing prose preserves the saved note and quote")
        do {
            try model.jumpToNote(note)
            throw CheckFailure("An unrelated occurrence must not receive a deleted passage’s note")
        } catch is CheckInput { }
        model.editComment(note)
        let stale = try require(model.commentForm, "Missing editor for the unlocated comment")
        _ = try files.updateRevisionNotes { $0[0].comment = "Updated on the other Mac." }
        try model.refresh([files.revisionFile])
        try ManuscriptChecks.expect(model.revisionNotes.first?.comment == "Updated on the other Mac.", "Draft receives external comments while read-through is closed")
        do {
            try model.saveComment(stale, text: "An older edit")
            throw CheckFailure("A stale comment edit overwrote a newer one")
        } catch is CheckInput { }
        try ManuscriptChecks.expect(try files.readRevisionNotes().0.first?.comment == "Updated on the other Mac." && model.commentForm != nil, "An edit conflict keeps both the saved comment and open composer")
        model.commentForm = nil
        try model.resolveNote(note.id)
        try ManuscriptChecks.expect(files.readRevisionNotes().0.isEmpty, "Resolving a note persists")

        let identical = String(repeating: "a", count: 50) + quote + String(repeating: "b", count: 50)
        let ambiguous = try require(PassageAnchor(sheetID: first.id, text: identical, range: (identical as NSString).range(of: quote)), "Missing sample anchor")
        try ManuscriptChecks.expect(ambiguous.best(ambiguous.matches(in: identical + identical, sheet: first.id)) == nil, "Ambiguous repeats never pick a sentence at random")
    }

    static func require<T>(_ value: T?, _ message: String) throws -> T {
        guard let value else { throw CheckFailure(message) }
        return value
    }
}
