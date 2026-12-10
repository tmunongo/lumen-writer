import Foundation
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
        let model = Workspace()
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
        try model.add(chapter: true, title: "Chapter Two")
        try expect(try disk.load().0.chapters.count == 2, "New chapter persisted")
    }
}
