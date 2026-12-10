import Foundation
import PDFKit
#if !LUMEN_CHECK
@testable import Lumen
#endif

struct CheckFailure: Error, CustomStringConvertible {
    let description: String
    init(_ description: String) { self.description = description }
}

enum ManuscriptChecks {
    static func expect(_ value: @autoclosure () throws -> Bool, _ detail: String) throws {
        guard try value() else { throw CheckFailure(detail) }
    }

    @MainActor static func run() throws {
        let root = FileManager.default.temporaryDirectory.appending(path: "Lumen Checks \(UUID())")
        defer { try? FileManager.default.removeItem(at: root) }
        let recovery = FileManager.default.temporaryDirectory.appending(path: "Lumen Recovery Check " + UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: recovery) }
        let model = Workspace(recoveryRoot: recovery)
        try model.openProject(root, create: true, recordRecent: false)
        let disk = ProjectFiles(root: root)
        let original = try disk.load().0.chapters[0].sheets[0]
        model.edit("First passage.\nSecond passage.")
        model.caret = NSRange(location: 15, length: 0)
        try model.split(title: "Second sheet")
        try expect(model.text == "Second passage.", "Split must select the complete second passage")
        try expect(model.chapter?.sheets.first?.id == original.id, "Split must preserve the first sheet identity")
        try model.reorder(model.selected!, by: -1)
        let stored = try disk.load().0
        try expect(try disk.readText(stored.chapters[0].sheets[0]) == "Second passage.", "Reordered sheet text")
        try expect(try disk.readText(stored.chapters[0].sheets[1]) == "First passage.\n", "Original passage preserved")
        var source = Source()
        source.title = "Field Journal"; source.author = "A. Writer"; source.locator = "p. 12"
        source.excerpt = "An exact excerpt."
        try model.keep(source, takeaway: "Why it matters here.")
        let firstChapter = model.chapter!.id
        try model.add(chapter: true, title: "Chapter Two")
        try model.keep(model.sources[0], takeaway: "A different reason.")
        try expect(model.sources.count == 1 && model.sources[0].uses.count == 2, "One source can serve two chapters")
        try expect(model.sources[0].uses.first(where: { $0.chapter == firstChapter })?.takeaway == "Why it matters here.", "Private takeaway preserved")
        try expect(Source.id(at: 4, in: source.marker) == source.id, "Citation returns to exact source")
        model.edit("Evidence " + source.marker + " supports this. " + source.marker + "\n" + String(repeating: "This is a reading paragraph.\n", count: 140))
        try model.flush()
        let compiled = try CompiledManuscript(book: disk.load().0, files: disk, chapterID: nil)
        try expect(compiled.markdown.contains("[^lumen-1]: A. Writer, Field Journal, p. 12"), "Portable footnote definition")
        try expect(!compiled.markdown.contains("different reason") && !compiled.markdown.contains(source.marker), "Research stays private")
        let document = PDFDocument(data: try compiled.pdf(title: "Manuscript"))
        try expect((document?.pageCount ?? 0) > 1 && document?.string?.contains("Source notes") == true, "PDF paginated and notes included")
        try expect(try disk.load().0.chapters.count == 2, "New chapter persisted")
        let activeURL = disk.sheet(model.sheet!)
        let previous = try disk.read(activeURL)
        try disk.write(Data("Remote draft".utf8), to: activeURL, replacing: previous)
        model.edit("Offline local draft")
        do { try model.flush(); throw CheckFailure("Concurrent save must report conflict") }
        catch ManuscriptError.changed { }
        let recovered = recovery.appending(path: root.lastPathComponent)
        let copies = try FileManager.default.contentsOfDirectory(at: recovered, includingPropertiesForKeys: nil)
        try expect(try copies.contains { try Data(contentsOf: $0) == Data("Offline local draft".utf8) }, "Local conflict version retained")
        try expect(try disk.read(activeURL) == Data("Remote draft".utf8), "Concurrent text never overwritten")
        try model.refresh()
        try expect(model.text == "Remote draft" && model.editable, "Reload current disk version")
        let newDisk = ProjectFiles(root: root, recoveryRoot: recovery)
        let (originalBook, oldManifest) = try newDisk.load()
        var theirs = originalBook; theirs.chapters.reverse()
        try newDisk.save(theirs, replacing: oldManifest)
        var ours = originalBook; ours.title = "Local title"
        do { try newDisk.save(ours, replacing: oldManifest); throw CheckFailure("Concurrent structure must report conflict") }
        catch ManuscriptError.changed { }
        try model.refresh()
        try expect(model.book?.chapters.first?.id == theirs.chapters.first?.id, "Concurrent chapter order survives")

    }
}
