import Foundation

enum OutlineTarget: Equatable {
    case manuscript, chapter(UUID), sheet(UUID)

    var key: String {
        switch self {
        case .manuscript: "premise"
        case .chapter(let id): "chapter-" + id.uuidString
        case .sheet(let id): "sheet-" + id.uuidString
        }
    }

    func title(in book: Manuscript) -> String? {
        switch self {
        case .manuscript: book.title
        case .chapter(let id): book.chapters.first { $0.id == id }?.title
        case .sheet(let id): book.chapters.lazy.compactMap { $0.sheets.first { $0.id == id } }.first?.title
        }
    }
}

extension ProjectFiles {
    var outlineFile: URL { root.appending(path: "Outline.json") }

    func readOutline() throws -> (notes: [String: String], bytes: Data?) {
        guard let bytes = try read(outlineFile) else { return ([:], nil) }
        return (try JSONDecoder().decode([String: String].self, from: bytes), bytes)
    }
}

extension Workspace {
    func moveSheet(_ id: UUID, from origin: UUID, to destination: UUID) throws {
        try changeBook { book, disk in
            guard origin != destination,
                  let from = book.chapters.firstIndex(where: { $0.id == origin }),
                  let to = book.chapters.firstIndex(where: { $0.id == destination }),
                  let index = book.chapters[from].sheets.firstIndex(where: { $0.id == id })
            else { throw CheckInput("This sheet or chapter has moved. Reopen the outline to choose its destination.") }
            let sheet = book.chapters[from].sheets.remove(at: index)
            if book.chapters[from].sheets.isEmpty {
                let opening = Sheet(title: "Opening", fileLabel: book.chapters[from].title)
                try disk.write(Data(), to: disk.sheet(opening), replacing: nil)
                book.chapters[from].sheets.append(opening)
            }
            book.chapters[to].sheets.append(sheet)
        }
    }

    func openOutline() {
        guard book != nil, let files, !reading, commentForm == nil, naming == nil else { return }
        attempt {
            try flush()
            outlineNotes = try files.readOutline().notes
            outlining = true
        }
    }

    func synopsis(for target: OutlineTarget) -> String { outlineNotes[target.key] ?? "" }

    func saveSynopsis(_ value: String, for target: OutlineTarget, replacing original: String, project: UUID) throws {
        guard let files, book?.id == project else { throw ManuscriptError.invalid }
        let latest = try files.load().0
        guard latest.id == project, target.title(in: latest) != nil else {
            throw CheckInput("This outline item was removed. Copy your text before closing.")
        }
        let (saved, bytes) = try files.readOutline()
        var notes = saved
        let text = value.trimmingCharacters(in: .whitespacesAndNewlines)
        let current = notes[target.key] ?? ""
        guard current == original || current == text else {
            outlineNotes = saved
            throw CheckInput("This synopsis changed elsewhere. Copy your edit before reopening the latest version.")
        }
        if current != text {
            notes[target.key] = text.isEmpty ? nil : text
            let encoder = JSONEncoder()
            encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
            try files.write(encoder.encode(notes), to: files.outlineFile, replacing: bytes)
        }
        outlineNotes = notes
    }

    func openDraftFromOutline(_ id: UUID) {
        if selected != id { select(id) }
        if selected == id { outlining = false }
    }
}
