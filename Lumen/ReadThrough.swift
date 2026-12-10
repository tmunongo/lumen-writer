import Foundation

struct ReadingSection {
    let chapter: Chapter
    let sheet: Sheet
    let text: String
    let bodyRange: NSRange
}

struct ReadingCopy {
    let id = UUID()
    let title: String
    let string: String
    let sections: [ReadingSection]
    let headings: [(range: NSRange, level: Int)]
    let chapterStarts: [UUID: Int]
    let citations: [ChapterCitations]

    init(book: Manuscript, read: (Sheet) throws -> String) throws {
        let output = NSMutableString(capacity: 4096)
        var sections: [ReadingSection] = [], headings: [(NSRange, Int)] = []
        var starts: [UUID: Int] = [:]
        func heading(_ name: String, level: Int) {
            let start = output.length
            output.append(name)
            headings.append((NSRange(location: start, length: output.length - start), level))
            output.append("\n\n")
        }
        heading(book.title, level: 0)
        for chapter in book.chapters {
            starts[chapter.id] = output.length
            heading(chapter.title, level: 1)
            for sheet in chapter.sheets {
                try Task.checkCancellation()
                if chapter.sheets.count > 1 { heading(sheet.title, level: 2) }
                let text = try read(sheet)
                let start = output.length
                output.append(text)
                sections.append(ReadingSection(chapter: chapter, sheet: sheet, text: text,
                                               bodyRange: NSRange(location: start, length: output.length - start)))
                output.append("\n\n")
            }
        }
        title = book.title
        string = output as String
        self.sections = sections
        self.headings = headings
        chapterStarts = starts
        citations = ChapterCitations.index(book: book, sections: sections)
    }

    func anchor(for selection: NSRange) -> PassageAnchor? {
        guard selection.length > 0, selection.location != NSNotFound,
              let part = sections.first(where: { NSIntersectionRange($0.bodyRange, selection) == selection }) else { return nil }
        return PassageAnchor(sheetID: part.sheet.id, backingID: part.sheet.file, text: part.text,
                             range: NSRange(location: selection.location - part.bodyRange.location, length: selection.length))
    }
}

struct PassageAnchor: Codable, Equatable {
    let sheetID: UUID
    let backingID: UUID?
    let quote: String
    let repeatedAtCapture: Bool?
    let before: String
    let after: String

    init?(sheetID: UUID, backingID: UUID? = nil, text: String, range: NSRange) {
        guard let span = Range(range, in: text), !span.isEmpty else { return nil }
        let quote = String(text[span])
        guard !quote.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return nil }
        self.sheetID = sheetID
        self.backingID = backingID
        self.quote = quote
        repeatedAtCapture = text[..<span.lowerBound].range(of: quote, options: .literal) != nil
            || text[span.upperBound...].range(of: quote, options: .literal) != nil
        before = String(text[..<span.lowerBound].suffix(48))
        after = String(text[span.upperBound...].prefix(48))
    }

    struct Match {
        let sheetID: UUID
        let range: NSRange
        let evidence: Int
    }

    func matches(in text: String, sheet: UUID) -> [Match] {
        guard !quote.isEmpty else { return [] }
        var ranges = Self.occurrences(of: quote, in: text)
        if text.contains(where: { "*_#>".contains($0) }) || quote.contains(where: { "*_#>".contains($0) }) {
            let visible = PassageText(text)
            for match in Self.occurrences(of: visibleQuote, in: visible.string) {
                let range = visible.sourceRange(for: match)
                if !ranges.contains(where: { NSIntersectionRange($0, range).length > 0 }) { ranges.append(range) }
            }
        }
        return ranges.compactMap { match in
            guard let span = Range(match, in: text) else { return nil }
            let left = zip(before.reversed(), text[..<span.lowerBound].reversed()).prefix(while: { $0 == $1 }).count
            let right = zip(after, text[span.upperBound...]).prefix(while: { $0 == $1 }).count
            return Match(sheetID: sheet, range: match, evidence: left + right)
        }
    }

    private var visibleQuote: String {
        let context = PassageText(before + quote + after)
        let start = context.visibleOffset(before.utf16.count)
        let end = context.visibleOffset(before.utf16.count + quote.utf16.count)
        return (context.string as NSString).substring(with: NSRange(location: start, length: end - start))
    }

    private static func occurrences(of quote: String, in text: String) -> [NSRange] {
        guard !quote.isEmpty else { return [] }
        let raw = text as NSString
        var start = 0, results: [NSRange] = []
        while start < raw.length {
            let match = raw.range(of: quote, options: .literal, range: NSRange(location: start, length: raw.length - start))
            guard match.location != NSNotFound, match.length > 0 else { break }
            results.append(match)
            start = NSMaxRange(match)
        }
        return results
    }

    // Identical passages with indistinguishable surroundings need the author's judgment.
    func best(_ matches: [Match]) -> Match? {
        guard let best = matches.max(by: { $0.evidence < $1.evidence }),
              matches.filter({ $0.evidence == best.evidence }).count == 1 else { return nil }
        return best
    }

    func locate(in sheets: [Sheet], read: (Sheet) throws -> String) throws -> Match? {
        let original = sheets.first { $0.id == sheetID }
        if let original, original.file == backingID {
            let candidates = matches(in: try read(original), sheet: original.id)
            if !candidates.isEmpty {
                guard let found = best(candidates) else { return nil }
                if repeatedAtCapture == true && found.evidence < min(6, before.count + after.count) { return nil }
                return found
            }
        }
        // A split changes the backing file. Either half can now contain the same quotation.
        var candidates: [Match] = []
        for sheet in sheets where sheet.id != sheetID || original?.file != backingID {
            candidates += matches(in: try read(sheet), sheet: sheet.id)
        }
        guard let found = best(candidates) else { return nil }
        let needed = min(4, before.count + after.count)
        return found.evidence >= needed ? found : nil
    }

    var displayQuote: String {
        let value = visibleQuote as NSString
        let rendered = NSMutableString(string: value as String)
        for match in Source.markerPattern.matches(in: value as String, range: NSRange(location: 0, length: value.length)).reversed() {
            let number = match.range(at: 1)
            rendered.replaceCharacters(in: match.range, with: number.location == NSNotFound ? "[source]" : "[\(value.substring(with: number))]")
        }
        return rendered as String
    }
}

struct RevisionNote: Identifiable, Codable, Equatable {
    var id = UUID()
    let anchor: PassageAnchor
    var comment: String
    let originalChapter: String
}

extension ProjectFiles {
    var revisionFile: URL { root.appending(path: "Revision Notes.json") }

    func readRevisionNotes() throws -> ([RevisionNote], Data?) {
        guard let bytes = try read(revisionFile) else { return ([], nil) }
        return (try JSONDecoder().decode([RevisionNote].self, from: bytes), bytes)
    }

    func updateRevisionNotes(_ update: (inout [RevisionNote]) throws -> Void) throws -> [RevisionNote] {
        var (notes, previous) = try readRevisionNotes()
        try update(&notes)
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        try write(encoder.encode(notes), to: revisionFile, replacing: previous)
        return notes
    }
}

extension Workspace {
    func openReadThrough() {
        guard book != nil, !outlining else { return }
        attempt {
            try flush()
            rememberPosition()
            reading = true
            queueRefresh(nil)
        }
    }

    @discardableResult
    func markPassage(_ anchor: PassageAnchor, comment: String, chapter: String) throws -> RevisionNote {
        let trimmed = comment.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let files, !trimmed.isEmpty else { throw CheckInput("Add a revision note before saving.") }
        let note = RevisionNote(anchor: anchor, comment: trimmed, originalChapter: chapter)
        revisionNotes = try files.updateRevisionNotes { $0.append(note) }
        return note
    }

    func resolveNote(_ id: UUID) throws {
        guard let files else { return }
        revisionNotes = try files.updateRevisionNotes { $0.removeAll { $0.id == id } }
        if editingNote?.id == id { editingNote = nil }
    }

    func jumpToNote(_ note: RevisionNote) throws {
        try flush()
        try refresh()
        guard let files, let book else { throw ManuscriptError.invalid }
        let anchor = note.anchor
        let sheets = book.chapters.flatMap(\.sheets)
        guard let target = try anchor.locate(in: sheets, read: files.readText) else {
            throw CheckInput("The passage has changed or appears more than once. The original quotation and your note are preserved.")
        }
        select(target.sheetID)
        guard selected == target.sheetID, editable,
              anchor.matches(in: text, sheet: target.sheetID).contains(where: { $0.range == target.range }) else {
            throw CheckInput("This passage changed during the read-through. Open the note again.")
        }
        if focus { toggleFocus() }
        if sheet?.file != anchor.backingID { commentLocations[note.id] = target.sheetID }
        editingNote = note
        caret = target.range
        if reading {
            readerReturnSelection = target.range
            reading = false
        } else {
            DispatchQueue.main.async { [weak self] in
                guard self?.selected == target.sheetID else { return }
                self?.editor.select(target.range)
            }
        }
    }

    func draftWithSource(_ id: UUID, chapterID: UUID) throws {
        try flush()
        guard let chapter = book?.chapters.first(where: { $0.id == chapterID }),
              let target = chapter.sheets.first(where: { $0.id == selected }) ?? chapter.sheets.first,
              sources.contains(where: { $0.id == id }) else { throw CheckInput("This source or chapter changed. Reopen the read-through.") }
        select(target.id)
        guard selected == target.id, editable else { throw ManuscriptError.unavailable }
        if focus { toggleFocus() }
        revising = false
        highlightedSource = id
        inspector = true
        reading = false
    }

    func finishReadThrough() {
        if let range = readerReturnSelection {
            editor.select(range)
            readerReturnSelection = nil
        } else { editor.focus() }
    }
}
