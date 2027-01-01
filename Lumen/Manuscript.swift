import Foundation

struct Sheet: Codable, Identifiable, Hashable {
    var id = UUID()
    var icon: LibraryIcon?
    var writingGoal: WritingGoal?
    var title: String
    var file = UUID()
    var fileLabel: String?
    var publishHeading: Bool?
    var shotNotes: String?
    var visuals: [ReferenceVisual]?

    init(title: String, fileLabel: String? = nil) {
        self.title = title
        self.fileLabel = fileLabel ?? title
    }

    var filename: String {
        guard let fileLabel else { return file.uuidString + ".md" }
        // Limit UTF-8 bytes as well as characters so Finder accepts multibyte titles.
        let words = fileLabel.components(separatedBy: CharacterSet.alphanumerics.inverted).filter { !$0.isEmpty }
        var name = ""
        for character in words.joined(separator: " ") {
            guard name.utf8.count + String(character).utf8.count <= 96 else { break }
            name.append(character)
        }
        return (name.isEmpty ? "Sheet" : name) + " - " + file.uuidString + ".md"
    }
}

struct Chapter: Codable, Identifiable, Hashable {
    var id = UUID()
    var title: String
    var sheets: [Sheet]
}

struct Manuscript: Codable, Equatable {
    var version = 1
    var id = UUID()
    var icon: LibraryIcon?
    var writingGoal: WritingGoal?
    var title: String
    var chapters: [Chapter]
    var sources: [Source]?
    var projectKind: ProjectKind?
    var kind: ProjectKind { projectKind ?? .book }

    mutating func updateSheet(_ id: UUID, _ change: (inout Sheet) throws -> Void) throws {
        for chapter in chapters.indices {
            if let index = chapters[chapter].sheets.firstIndex(where: { $0.id == id }) {
                try change(&chapters[chapter].sheets[index])
                return
            }
        }
        throw CheckInput("This sheet is no longer in the project.")
    }
}

enum ManuscriptError: LocalizedError {
    case changed, unavailable, invalid, exists, busy

    var errorDescription: String? {
        switch self {
        case .changed: return "This file changed elsewhere. Lumen kept your version in local recovery."
        case .unavailable: return "This file is waiting for iCloud to download it. Reconnect or choose Keep Downloaded in Finder."
        case .invalid: return "This folder contains an unsupported or incomplete Lumen manuscript."
        case .exists: return "Choose a new folder name for this manuscript."
        case .busy: return "This manuscript is already open in another Lumen window."
        }
    }
}

struct ProjectFiles {
    let root: URL
    var recoveryRoot = Self.recoveryFolder
    var manifest: URL { root.appending(path: "Manuscript.json") }
    func sheet(_ item: Sheet) -> URL { root.appending(path: "Sheets/\(item.filename)") }
    func note(_ chapter: UUID) -> URL { root.appending(path: "Notes/\(chapter.uuidString).md") }

    private func requestDownloadIfNeeded(_ url: URL) throws {
        let status = try? url.resourceValues(forKeys: [.ubiquitousItemDownloadingStatusKey])
        if status?.ubiquitousItemDownloadingStatus == .notDownloaded {
            try FileManager.default.startDownloadingUbiquitousItem(at: url)
            throw ManuscriptError.unavailable
        }
    }

    func read(_ url: URL) throws -> Data? {
        try requestDownloadIfNeeded(url)
        return try coordinated(url, writing: false) { location in
            try requestDownloadIfNeeded(location)
            do { return try Data(contentsOf: location) }
            catch let error as NSError where error.domain == NSCocoaErrorDomain && error.code == NSFileReadNoSuchFileError { return nil }
        }
    }

    func write(_ bytes: Data, to url: URL, replacing expected: Data?) throws {
        try requestDownloadIfNeeded(url)
        try coordinated(url, writing: true) { location in
            // Serialize comparison and replacement with the Rust desktop writer.
            let marker = open(root.appending(path: ".lumen-desktop").path, O_RDWR | O_NOFOLLOW | O_CLOEXEC)
            guard marker >= 0 || errno == ENOENT else { throw ManuscriptError.busy }
            defer { if marker >= 0 { close(marker) } }
            if marker >= 0 && flock(marker, LOCK_EX | LOCK_NB) != 0 { throw ManuscriptError.busy }
            try requestDownloadIfNeeded(location)
            let old: Data?
            do { old = try Data(contentsOf: location) }
            catch let error as NSError where error.domain == NSCocoaErrorDomain && error.code == NSFileReadNoSuchFileError { old = nil }
            if old == bytes { return }
            guard old == expected else {
                try recover(bytes, named: location.lastPathComponent)
                throw ManuscriptError.changed
            }
            try bytes.write(to: location, options: .atomic)
        }
    }

    private func coordinated<T>(_ url: URL, writing: Bool, action: (URL) throws -> T) throws -> T {
        var failure: NSError?
        var result: Result<T, Error>?
        let coordinator = NSFileCoordinator()
        let access: (URL) -> Void = { location in result = Result { try action(location) } }
        if writing { coordinator.coordinate(writingItemAt: url, options: [], error: &failure, byAccessor: access) }
        else { coordinator.coordinate(readingItemAt: url, options: [], error: &failure, byAccessor: access) }
        if let failure { throw failure }
        guard let result else { throw ManuscriptError.unavailable }
        return try result.get()
    }

    static var recoveryFolder: URL { URL.applicationSupportDirectory.appending(path: "Lumen/Recovery") }

    @discardableResult
    func recover(_ bytes: Data, named: String) throws -> URL {
        let folder = recoveryRoot.appending(path: root.lastPathComponent)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let location = folder.appending(path: "\(UUID().uuidString)-\(named)")
        try bytes.write(to: location, options: .atomic)
        return location
    }

    func load() throws -> (Manuscript, Data) {
        guard let bytes = try read(manifest) else { throw ManuscriptError.invalid }
        let book = try JSONDecoder().decode(Manuscript.self, from: bytes)
        let sheets = book.chapters.flatMap(\.sheets)
        let validFormat = book.kind == .book ? book.version == 1 : book.version == 2 && book.chapters.count == 1
        guard validFormat, !book.chapters.isEmpty, book.chapters.allSatisfy({ !$0.sheets.isEmpty }),
              Set(book.chapters.map(\.id)).count == book.chapters.count,
              Set(sheets.map(\.id)).count == sheets.count, Set(sheets.map(\.file)).count == sheets.count
        else { throw ManuscriptError.invalid }
        return (book, bytes)
    }

    @discardableResult
    func save(_ book: Manuscript, replacing previous: Data?) throws -> Data {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes]
        let bytes = try encoder.encode(book)
        try write(bytes, to: manifest, replacing: previous)
        return bytes
    }

    func create(kind: ProjectKind = .book) throws {
        guard !FileManager.default.fileExists(atPath: root.path) else { throw ManuscriptError.exists }
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: false)
        for name in ["Sheets", "Notes"] {
            try FileManager.default.createDirectory(at: root.appending(path: name), withIntermediateDirectories: false)
        }
        let title = root.lastPathComponent
        let container = kind == .book ? "Chapter One" : title
        let first = Sheet(title: kind == .book ? "Opening" : "", fileLabel: container)
        let chapter = Chapter(title: container, sheets: [first])
        try write(Data(), to: sheet(first), replacing: nil)
        try save(Manuscript(version: kind == .book ? 1 : 2, title: title, chapters: [chapter],
                            projectKind: kind == .book ? nil : kind), replacing: nil)
    }

    func readText(_ item: Sheet) throws -> String {
        guard let data = try read(sheet(item)), let text = String(data: data, encoding: .utf8) else { throw ManuscriptError.invalid }
        return text
    }
}
