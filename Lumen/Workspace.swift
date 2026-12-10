import AppKit
import SwiftUI

struct SearchHit: Identifiable {
    var id: UUID
    var title: String
    var snippet: String
    var range: NSRange?
}

@MainActor
final class Workspace: ObservableObject {
    static let windows = NSHashTable<Workspace>.weakObjects()
    let editor = EditorHandle()
    @Published var book: Manuscript? { didSet { indexMovedComments() } }
    @Published var selected: UUID?
    @Published var text = ""
    @Published var editable = false
    @Published var message: String?
    @Published var naming: Naming?
    @Published var focus = false
    @Published var highlightedSource: UUID?
    var returnRange: NSRange?
    @Published var inspector = false
    @Published var revising = false
    @Published var outlining = false
    @Published var outlineNotes: [String: String] = [:]
    @Published var reading = false
    @Published var revisionNotes: [RevisionNote] = [] { didSet { indexMovedComments() } }
    @Published var commentLocations: [UUID: UUID] = [:]
    var commentIndexTask: Task<Void, Never>?
    @Published var editingNote: RevisionNote?
    @Published var commentForm: DraftComment?
    @Published var hasPassageSelection = false
    var readerReturnSelection: NSRange?
    @Published var wordCount = 0
    var countTask: Task<Void, Never>?
    @Published var search = ""
    @Published var hits: [SearchHit] = []
    @Published var searching = false
    @Published var cloudStatus = ""
    var files: ProjectFiles?
    var manifestBytes: Data?
    var baseline = ""
    @Published var dirty = false
    var caret = NSRange(location: 0, length: 0)
    var saveTask: Task<Void, Never>?
    var searchTask: Task<Void, Never>?
    var scope: URL?
    var monitor: ProjectMonitor?
    var refreshTask: Task<Void, Never>?
    var changedFiles: Set<URL> = []
    @Published var noteRevision = 0
    var lastInspector = false
    var chapter: Chapter? { book?.chapters.first { chapter in chapter.sheets.contains { $0.id == selected } } }
    var sheet: Sheet? { chapter?.sheets.first { $0.id == selected } }

    let recoveryRoot: URL
    init(recoveryRoot: URL = ProjectFiles.recoveryFolder) {
        self.recoveryRoot = recoveryRoot
        Self.windows.add(self)
    }
    deinit { monitor?.stop(); scope?.stopAccessingSecurityScopedResource() }

    func attempt(_ work: () throws -> Void) {
        do { try work() } catch { message = error.localizedDescription }
    }

    func chooseProject(new: Bool) {
        let panel: NSSavePanel
        if new {
            panel = NSSavePanel()
            panel.title = "Create Manuscript"
            panel.nameFieldStringValue = "Untitled Manuscript"
            panel.prompt = "Create"
        } else {
            let open = NSOpenPanel()
            open.canChooseDirectories = true
            open.canChooseFiles = false
            open.title = "Open Manuscript Folder"
            panel = open
        }
        guard panel.runModal() == .OK, let url = panel.url else { return }
        attempt { try openProject(url, create: new) }
    }

    func restore(_ bookmark: Data?) {
        let fallback = Self.windows.allObjects.contains(where: { $0 !== self && $0.book != nil }) ? nil : UserDefaults.standard.data(forKey: "lastFolder")
        guard let data = bookmark ?? fallback else { return }
        do {
            var stale = false
            let url = try URL(resolvingBookmarkData: data, options: [.withSecurityScope, .withoutUI], relativeTo: nil, bookmarkDataIsStale: &stale)
            try openProject(url)
        } catch ManuscriptError.busy { }
        catch { message = "Open the manuscript folder again to restore access. " + error.localizedDescription }
    }

    func openProject(_ url: URL, create: Bool = false, recordRecent: Bool = true) throws {
        if files?.root == url { return }
        guard !Self.windows.allObjects.contains(where: { $0 !== self && $0.files?.root.standardizedFileURL == url.standardizedFileURL }) else { throw ManuscriptError.busy }
        try flush()
        rememberPosition()
        let access = url.startAccessingSecurityScopedResource()
        do {
            let disk = ProjectFiles(root: url, recoveryRoot: recoveryRoot)
            if create { try disk.create() }
            let (loaded, bytes) = try disk.load()
            monitor?.stop(); monitor = nil
            refreshTask?.cancel(); changedFiles.removeAll()
            scope?.stopAccessingSecurityScopedResource()
            scope = access ? url : nil
            reading = false; commentLocations = [:]; revisionNotes = []; editingNote = nil; commentForm = nil; readerReturnSelection = nil
            outlining = false; outlineNotes = [:]
            files = disk
            book = loaded
            manifestBytes = bytes
            selected = nil
            search = ""
            message = nil
            let previous = UserDefaults.standard.string(forKey: "sheet-\(loaded.id)")
            let first = loaded.chapters.flatMap(\.sheets).first(where: { $0.id.uuidString == previous }) ?? loaded.chapters[0].sheets[0]
            select(first.id)
            if recordRecent {
                if let bookmark = bookmark() { UserDefaults.standard.set(bookmark, forKey: "lastFolder") }
                NSDocumentController.shared.noteNewRecentDocumentURL(url)
            }
            attempt { revisionNotes = try disk.readRevisionNotes().0 }
            watch()
        } catch {
            if access { url.stopAccessingSecurityScopedResource() }
            throw error
        }
    }

    func bookmark() -> Data? {
        try? files?.root.bookmarkData(options: .withSecurityScope, includingResourceValuesForKeys: nil, relativeTo: nil)
    }

    func rememberPosition() {
        guard let selected, let book else { return }
        UserDefaults.standard.set(selected.uuidString, forKey: "sheet-\(book.id)")
        UserDefaults.standard.set(caret.location, forKey: "caret-\(selected)")
    }

    func select(_ id: UUID) {
        guard let files, let target = book?.chapters.flatMap(\.sheets).first(where: { $0.id == id }) else { return }
        do { try flush() } catch { message = error.localizedDescription; return }
        rememberPosition()
        if selected != id { editingNote = nil; hasPassageSelection = false; commentForm = nil }
        selected = id
        caret = NSRange(location: UserDefaults.standard.integer(forKey: "caret-\(id)"), length: 0)
        do {
            text = try files.readText(target)
            baseline = text
            editable = true
        } catch {
            text = ""
            baseline = ""
            editable = false
            message = error.localizedDescription
        }
        if monitor != nil { queueRefresh(files.sheet(target)) }
        didSelect()
        updateTransferStatus()
    }

    func countWords() {
        countTask?.cancel()
        let input = text
        countTask = Task { [weak self] in
            do { try await Task.sleep(for: .milliseconds(250)) } catch { return }
            let count = await Task.detached(priority: .utility) { input.split(whereSeparator: \.isWhitespace).count }.value
            if !Task.isCancelled { self?.wordCount = count }
        }
    }

    func showInspector(revision: Bool) {
        let wasOpen = inspector && revising == revision
        if focus { toggleFocus() }
        if revision { returnRange = nil }
        revising = revision
        inspector = !wasOpen
    }

    func edit(_ value: String) {
        guard editable else { return }
        text = value
        countWords()
        dirty = value != baseline
        saveTask?.cancel()
        saveTask = Task { [weak self] in
            do { try await Task.sleep(for: .milliseconds(350)) } catch { return }
            self?.attempt { try self?.flush() }
        }
    }

    func flush() throws {
        guard dirty, let files, let sheet else { return }
        do {
            try files.write(Data(text.utf8), to: files.sheet(sheet), replacing: Data(baseline.utf8))
            baseline = text
            dirty = false
        } catch {
            // A conflict already stored the local text before returning.
            if case ManuscriptError.changed = error {
                dirty = false
                editable = false
            } else {
                try files.recover(Data(text.utf8), named: files.sheet(sheet).lastPathComponent)
            }
            throw error
        }
    }

    func changeBook(_ edit: (inout Manuscript, ProjectFiles) throws -> Void) throws {
        try flush()
        guard var next = book, let files else { return }
        try edit(&next, files)
        manifestBytes = try files.save(next, replacing: manifestBytes)
        book = next
    }

    func add(chapter newChapter: Bool, title: String, to parent: UUID? = nil, selectNew: Bool = true) throws {
        let item = Sheet(title: newChapter ? "Opening" : title, fileLabel: title)
        let destination = parent ?? chapter?.id
        try changeBook { book, disk in
            if newChapter {
                book.chapters.append(Chapter(title: title, sheets: [item]))
            } else {
                guard let index = book.chapters.firstIndex(where: { $0.id == destination }) else {
                    throw CheckInput("The destination chapter is no longer in this manuscript.")
                }
                book.chapters[index].sheets.append(item)
            }
            try disk.write(Data(), to: disk.sheet(item), replacing: nil)
        }
        if selectNew { select(item.id) }
    }

    func rename(_ id: UUID, title: String) throws {
        try changeBook { book, _ in
            for c in book.chapters.indices {
                if book.chapters[c].id == id { book.chapters[c].title = title; return }
                if let s = book.chapters[c].sheets.firstIndex(where: { $0.id == id }) { book.chapters[c].sheets[s].title = title; return }
            }
        }
    }

    func split(title: String) throws {
        guard editable, let sheet, let chapter else { return }
        let value = text as NSString
        let offset = min(caret.location, value.length)
        let left = value.substring(to: offset), right = value.substring(from: offset)
        let tail = Sheet(title: title)
        try changeBook { book, disk in
            guard let c = book.chapters.firstIndex(where: { $0.id == chapter.id }),
                  let s = book.chapters[c].sheets.firstIndex(where: { $0.id == sheet.id }),
                  try disk.readText(sheet) == self.baseline else { throw ManuscriptError.invalid }
            // Publish both new backing files together by replacing the manifest last.
            var head = sheet
            head.file = UUID()
            try disk.write(Data(left.utf8), to: disk.sheet(head), replacing: nil)
            try disk.write(Data(right.utf8), to: disk.sheet(tail), replacing: nil)
            book.chapters[c].sheets[s] = head
            book.chapters[c].sheets.insert(tail, at: s + 1)
        }
        select(tail.id)
    }

    func reorder(_ id: UUID, by offset: Int) throws {
        try changeBook { book, _ in
            if let i = book.chapters.firstIndex(where: { $0.id == id }) {
                let j = i + offset
                if book.chapters.indices.contains(j) { book.chapters.swapAt(i, j) }
                return
            }
            for c in book.chapters.indices {
                if let i = book.chapters[c].sheets.firstIndex(where: { $0.id == id }) {
                    let j = i + offset
                    if book.chapters[c].sheets.indices.contains(j) { book.chapters[c].sheets.swapAt(i, j) }
                    return
                }
            }
        }
    }

    func drop(_ source: UUID, onto target: UUID) -> Bool {
        guard source != target, let book else { return false }
        func delta(_ ids: [UUID]) -> Int? {
            guard let a = ids.firstIndex(of: source), let b = ids.firstIndex(of: target) else { return nil }
            return b - a
        }
        let isChapter = delta(book.chapters.map(\.id)) != nil
        guard isChapter || book.chapters.contains(where: { delta($0.sheets.map(\.id)) != nil }) else { return false }
        do {
            try changeBook { book, _ in
                if isChapter, let a = book.chapters.firstIndex(where: { $0.id == source }), let b = book.chapters.firstIndex(where: { $0.id == target }) {
                    let move = book.chapters.remove(at: a)
                    book.chapters.insert(move, at: b)
                } else {
                    for c in book.chapters.indices {
                        var sheets = book.chapters[c].sheets
                        if let a = sheets.firstIndex(where: { $0.id == source }), let b = sheets.firstIndex(where: { $0.id == target }) {
                            let move = sheets.remove(at: a); sheets.insert(move, at: b)
                            book.chapters[c].sheets = sheets
                            return
                        }
                    }
                }
            }
            return true
        } catch {
            message = error.localizedDescription
            return false
        }
    }

    func importDrafts() {
        let open = NSOpenPanel()
        open.allowsMultipleSelection = true
        open.allowedContentTypes = [.plainText, .init(filenameExtension: "md")!]
        guard open.runModal() == .OK else { return }
        attempt { try importDrafts(from: open.urls) }
    }

    func importDrafts(from urls: [URL]) throws {
        guard let chapter else { return }
        let drafts: [(Sheet, Data)] = try urls.map { url in
            let access = url.startAccessingSecurityScopedResource()
            defer { if access { url.stopAccessingSecurityScopedResource() } }
            let text = try String(contentsOf: url, encoding: .utf8)
            return (Sheet(title: url.deletingPathExtension().lastPathComponent), Data(text.utf8))
        }
        try changeBook { book, files in
            guard let c = book.chapters.firstIndex(where: { $0.id == chapter.id }) else { return }
            for (sheet, bytes) in drafts {
                try files.write(bytes, to: files.sheet(sheet), replacing: nil)
                book.chapters[c].sheets.append(sheet)
            }
        }
        if let first = drafts.first { select(first.0.id) }
    }

    func runSearch() {
        searchTask?.cancel()
        guard let files, let book, !search.isEmpty else { hits = []; searching = false; return }
        let needle = search, active = selected, currentText = text
        searching = true
        searchTask = Task {
            do { try await Task.sleep(for: .milliseconds(180)) } catch { return }
            let results = await Task.detached(priority: .userInitiated) {
                var results: [SearchHit] = []
                for chapter in book.chapters {
                    for item in chapter.sheets {
                        let content = item.id == active ? currentText : (try? files.readText(item)) ?? ""
                        let match = (content as NSString).range(of: needle, options: [.caseInsensitive, .diacriticInsensitive])
                        let title = chapter.title + " › " + item.title
                        if match.location != NSNotFound || title.localizedCaseInsensitiveContains(needle) {
                            let snippet = match.location == NSNotFound ? "" : (content as NSString).substring(with: (content as NSString).lineRange(for: match))
                            results.append(SearchHit(id: item.id, title: title, snippet: snippet, range: match.location == NSNotFound ? nil : match))
                        }
                    }
                }
                return results
            }.value
            guard !Task.isCancelled else { return }
            hits = results
            searching = false
        }
    }

    func toggleFocus() {
        if focus { focus = false; inspector = lastInspector }
        else { lastInspector = inspector; inspector = false; focus = true }
        editor.focus()
    }

    func didSelect() { highlightedSource = nil; returnRange = nil; countWords() }
}
