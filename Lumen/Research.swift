import AppKit
import Foundation

struct ChapterUse: Codable, Equatable {
    var chapter: UUID
    var takeaway: String
}

struct Source: Codable, Identifiable, Equatable {
    var id = UUID()
    var title = ""
    var author = ""
    var locator = ""
    var url = ""
    var excerpt = ""
    var uses: [ChapterUse] = []

    var marker: String { "[^src-\(id.uuidString)]" }
    func marker(number: Int) -> String { "[^" + String(number) + "-src-" + id.uuidString + "]" }
    var attribution: String {
        [author, title, locator, url].map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
            .filter { !$0.isEmpty }.joined(separator: ", ")
    }
    var webURL: URL? {
        guard let link = URL(string: url), ["http", "https"].contains(link.scheme?.lowercased() ?? ""), link.host != nil else { return nil }
        return link
    }

    static let markerPattern = try! NSRegularExpression(pattern: #"\[\^(?:([1-9][0-9]*)-)?src-([0-9a-fA-F-]{36})\]"#)
    static func removingMarkers(from text: String) -> String {
        guard text.contains("[^") else { return text }
        return markerPattern.stringByReplacingMatches(in: text, range: NSRange(text.startIndex..., in: text), withTemplate: "")
    }

    static func id(at offset: Int, in text: String) -> UUID? {
        let string = text as NSString
        guard offset <= string.length else { return nil }
        let range = string.lineRange(for: NSRange(location: offset, length: 0))
        for m in markerPattern.matches(in: text, range: range) where m.range.location <= offset && offset <= NSMaxRange(m.range) {
            return UUID(uuidString: string.substring(with: m.range(at: 2)))
        }
        return nil
    }
}

extension Workspace {
    var sources: [Source] { book?.sources ?? [] }
    var chapterSources: [Source] { sources.filter { source in source.uses.contains { $0.chapter == chapter?.id } } }

    func keep(_ source: Source, takeaway: String, original: Source? = nil) throws {
        guard let chapter else { return }
        var source = source
        if !source.url.isEmpty && source.webURL == nil { throw CheckInput("Enter an http or https URL, or leave it empty for a printed source.") }
        guard !source.title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
              !source.excerpt.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || !takeaway.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        else { throw CheckInput("Give the source a title and an excerpt or takeaway.") }
        if let i = source.uses.firstIndex(where: { $0.chapter == chapter.id }) { source.uses[i].takeaway = takeaway }
        else { source.uses.append(ChapterUse(chapter: chapter.id, takeaway: takeaway)) }
        if let original, let latest = sources.first(where: { $0.id == original.id }), latest != original {
            if let files { try files.recover(JSONEncoder().encode(source), named: "source-" + source.id.uuidString + ".json") }
            throw CheckInput("This source changed while you were editing. Your version is in Open Recovery Folder. Reopen the source to see the latest edit.")
        }
        try changeBook { book, _ in
            var sources = book.sources ?? []
            if let i = sources.firstIndex(where: { $0.id == source.id }) { sources[i] = source }
            else { sources.append(source) }
            book.sources = sources
        }
        highlightedSource = source.id
    }

    func detachSource(_ id: UUID) throws {
        guard let chapter else { return }
        try changeBook { book, _ in
            guard let index = book.sources?.firstIndex(where: { $0.id == id }) else { return }
            book.sources?[index].uses.removeAll { $0.chapter == chapter.id }
        }
        if highlightedSource == id { highlightedSource = nil }
    }

    func revealSource(_ id: UUID) {
        guard sources.contains(where: { $0.id == id }) else { message = "This source record could not be found."; return }
        returnRange = editor.view?.selectedRange() ?? caret
        if focus { toggleFocus() }
        revising = false
        highlightedSource = id
        inspector = true
    }

    func returnToWriting() {
        inspector = false
        if let range = returnRange { editor.select(range) } else { editor.focus() }
        returnRange = nil
    }

    func chapterNote() throws -> (String, Data?) {
        guard let files, let chapter else { return ("", nil) }
        let bytes = try files.read(files.note(chapter.id))
        guard let bytes else { return ("", nil) }
        guard let string = String(data: bytes, encoding: .utf8) else { throw ManuscriptError.invalid }
        return (string, bytes)
    }
}

struct CheckInput: LocalizedError {
    let reason: String
    init(_ reason: String) { self.reason = reason }
    var errorDescription: String? { reason }
}
