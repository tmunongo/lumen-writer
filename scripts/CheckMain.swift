import Foundation

@main
struct CheckMain {
    @MainActor static func main() {
        do {
            try checkDesktopFixtures()
            try ManuscriptChecks.run()
            try OutlineChecks.run()
            try ShortFormChecks.run()
            try NativeEditorChecks.run()
            try ReadThroughChecks.run()
            print("Manuscript checks passed")
        } catch {
            FileHandle.standardError.write(Data("Check failed: \(error)\n".utf8))
            exit(EXIT_FAILURE)
        }
    }

    private static func checkDesktopFixtures() throws {
        let root = URL(filePath: FileManager.default.currentDirectoryPath).appending(path: "fixtures")
        func compare(_ value: String, _ name: String) throws {
            let expected = try String(contentsOf: root.appending(path: name), encoding: .utf8)
            try ManuscriptChecks.expect(value == expected, "Swift export changed for \(name)")
        }
        let files = ProjectFiles(root: root.appending(path: "Book"))
        let book = try files.load().0
        let notes = try files.readRevisionNotes().0
        try ManuscriptChecks.expect(notes.first?.anchor.repeatedAtCapture == true, "Missing repeated passage")
        try ManuscriptChecks.expect(try files.readOutline().notes["premise"] != nil, "Missing premise")
        try compare(CompiledManuscript(book: book, files: files, chapterID: nil).markdown, "Book.md")
        let post = ProjectFiles(root: root.appending(path: "Post"))
        try compare(ShortDraft(book: post.load().0, files: post).article, "Post.md")
        let script = ProjectFiles(root: root.appending(path: "Script"))
        let draft = try ShortDraft(book: script.load().0, files: script)
        try compare(draft.narration, "Script.txt")
        try compare(draft.shootingCopy(files: script), "Script.html")
    }
}
