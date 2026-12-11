import AppKit
import ImageIO
import UniformTypeIdentifiers

enum ProjectKind: String, Codable, CaseIterable {
    case blogPost, youtubeScript, book

    var label: String {
        switch self {
        case .blogPost: "Blog Post"
        case .youtubeScript: "YouTube Script"
        case .book: "Book"
        }
    }

    var addPromptsLabel: String { self == .youtubeScript ? "Add Beats" : "Add Bullets" }
    var previewLabel: String { self == .youtubeScript ? "Rehearse Script" : "Preview Post" }
    var partLabel: String {
        switch self { case .book: "Sheet"; case .blogPost: "Bullet"; case .youtubeScript: "Beat" }
    }
    var editorLabel: String {
        switch self { case .book: "Manuscript text"; case .blogPost: "Article text"; case .youtubeScript: "Narration" }
    }
}

struct ReferenceVisual: Codable, Hashable, Identifiable {
    enum Format: String, Codable { case png, jpeg }
    let id: UUID
    let name: String
    let format: Format

    func location(in files: ProjectFiles) -> URL {
        files.root.appending(path: "Visuals/\(id.uuidString).\(format.rawValue)")
    }

    func bytes(in files: ProjectFiles) throws -> Data {
        guard let bytes = try files.read(location(in: files)) else {
            throw CheckInput("The reference image “\(name)” is missing from this project.")
        }
        return bytes
    }
}

extension Workspace {
    static func promptLines(_ input: String) -> [String] {
        input.split(whereSeparator: \.isNewline).compactMap {
            let line = $0.trimmingCharacters(in: .whitespaces)
            let title = line.replacingOccurrences(of: #"^(?:[-*+•]|\d+[.)])(?:\s+|$)"#,
                                                   with: "", options: .regularExpression)
            return title.isEmpty ? nil : title
        }
    }

    func addPrompts(_ input: String) throws {
        let titles = Self.promptLines(input)
        guard !titles.isEmpty else { throw CheckInput("Enter a point on its own line.") }
        var first: UUID?
        try changeBook { book, files in
            guard book.kind != .book else { throw ManuscriptError.invalid }
            var sheets = book.chapters[0].sheets
            var start = titles.startIndex
            if sheets.count == 1, sheets[0].title.isEmpty, sheets[0].shotNotes == nil,
               sheets[0].visuals?.isEmpty != false, try files.readText(sheets[0]).isEmpty {
                sheets[0].title = titles[start]
                first = sheets[0].id
                start += 1
            }
            for title in titles[start...] {
                let item = Sheet(title: title)
                try files.write(Data(), to: files.sheet(item), replacing: nil)
                sheets.append(item)
                if first == nil { first = item.id }
            }
            book.chapters[0].sheets = sheets
        }
        if let first { select(first) }
    }

    func updatePart(_ id: UUID, change: (inout Sheet, ProjectFiles) throws -> Void) throws {
        try changeBook { book, files in
            guard book.kind != .book, let index = book.chapters[0].sheets.firstIndex(where: { $0.id == id })
            else { throw CheckInput("This point has moved or was removed. Reopen the project to continue.") }
            try change(&book.chapters[0].sheets[index], files)
        }
    }

    func attachVisuals(_ urls: [URL], to id: UUID) throws {
        guard kind == .youtubeScript else { throw ManuscriptError.invalid }
        try updatePart(id) { item, files in
            try FileManager.default.createDirectory(at: files.root.appending(path: "Visuals"), withIntermediateDirectories: true)
            for url in urls {
                let scoped = url.startAccessingSecurityScopedResource()
                defer { if scoped { url.stopAccessingSecurityScopedResource() } }
                let bytes = try Data(contentsOf: url)
                guard let source = CGImageSourceCreateWithData(bytes as CFData, nil),
                      let type = CGImageSourceGetType(source) as String?, CGImageSourceGetCount(source) > 0,
                      type == UTType.png.identifier || type == UTType.jpeg.identifier else {
                    throw CheckInput("Choose a PNG or JPEG reference image.")
                }
                let visual = ReferenceVisual(id: UUID(), name: url.lastPathComponent,
                                             format: type == UTType.png.identifier ? .png : .jpeg)
                try files.write(bytes, to: visual.location(in: files), replacing: nil)
                item.visuals = (item.visuals ?? []) + [visual]
            }
        }
    }

    func shortDraft() throws -> ShortDraft {
        try flush()
        guard let files, let book else { throw ManuscriptError.invalid }
        let (snapshot, _) = try files.load()
        guard snapshot.id == book.id else { throw ManuscriptError.invalid }
        return try ShortDraft(book: snapshot, files: files)
    }

    func editPreviewPart(_ part: ShortDraft.Part, paragraph: NSRange? = nil) {
        select(part.id)
        guard selected == part.id, editable else { return }
        if let paragraph, text == part.body { readerReturnSelection = paragraph }
        reading = false
    }
}

struct ShortDraft {
    struct Part: Identifiable {
        let sheet: Sheet
        let body: String
        var id: UUID { sheet.id }
    }
    let title: String
    let kind: ProjectKind
    let parts: [Part]

    init(book: Manuscript, files: ProjectFiles) throws {
        guard book.kind != .book, let chapter = book.chapters.first else { throw ManuscriptError.invalid }
        title = book.title
        kind = book.kind
        parts = try chapter.sheets.map { sheet in
            let raw = try files.readText(sheet)
            return Part(sheet: sheet, body: book.kind == .youtubeScript ? Self.spoken(raw) : raw)
        }
    }

    private static func spoken(_ raw: String) -> String {
        let text = raw.replacingOccurrences(of: #"(?m)^ {0,3}(?:#{1,6}|>|[-*+]|\d+[.)])\s+"#,
                                            with: "", options: .regularExpression)
        let options = AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace)
        guard let rendered = try? AttributedString(markdown: text, options: options) else { return text }
        return String(rendered.characters)
    }

    var draftedParts: [Part] { parts.filter { !$0.body.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty } }

    var article: String {
        var blocks = ["# " + title]
        for part in draftedParts {
            if part.sheet.publishHeading == true { blocks.append("## " + part.sheet.title) }
            blocks.append(part.body)
        }
        return blocks.joined(separator: "\n\n") + "\n"
    }

    var narration: String { draftedParts.map(\.body).joined(separator: "\n\n") }
    var spokenSeconds: Int { Int(ceil(Double(narration.split(whereSeparator: \.isWhitespace).count) * 60 / 150)) }

    func shootingCopy(files: ProjectFiles) throws -> String {
        func html(_ text: String) -> String {
            text.replacingOccurrences(of: "&", with: "&amp;").replacingOccurrences(of: "<", with: "&lt;")
                .replacingOccurrences(of: ">", with: "&gt;").replacingOccurrences(of: "\"", with: "&quot;")
        }
        var rows = ""
        for part in parts {
            var cues = "<p>\(html(part.sheet.shotNotes ?? ""))</p>"
            for visual in part.sheet.visuals ?? [] {
                let encoded = try visual.bytes(in: files).base64EncodedString()
                cues += "<figure><img src=\"data:image/\(visual.format.rawValue);base64,\(encoded)\" alt=\"\(html(visual.name))\"><figcaption>\(html(visual.name))</figcaption></figure>"
            }
            rows += "<section><h2>\(html(part.sheet.title))</h2><div><p>\(html(part.body))</p><aside>\(cues)</aside></div></section>"
        }
        return """
        <!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
        <title>\(html(title))</title><style>
        body{font:17px/1.5 system-ui;margin:2rem auto;max-width:60rem;padding:0 1rem}section{border-top:1px solid #aaa;break-inside:avoid}
        section div{display:grid;grid-template-columns:1fr 1fr;gap:2rem}p{white-space:pre-wrap;overflow-wrap:anywhere}
        figure{margin:1rem 0}img{max-width:100%;max-height:22rem}figcaption{font-size:.85em}
        </style><h1>\(html(title))</h1>\(rows)</html>
        """
    }
}

enum ShortExport: String {
    case article = "md", narration = "txt", shootingCopy = "html"
}

extension Workspace {
    func exportShort(_ format: ShortExport) {
        guard let book, let files else { return }
        let panel = NSSavePanel()
        panel.allowedContentTypes = [UTType(filenameExtension: format.rawValue)!]
        let suffix = format == .shootingCopy ? " - Shooting Copy" : format == .narration ? " - Narration" : ""
        panel.nameFieldStringValue = book.title.replacingOccurrences(of: "/", with: "-") + suffix + "." + format.rawValue
        guard panel.runModal() == .OK, let url = panel.url else { return }
        attempt {
            let draft = try shortDraft()
            let content: String = switch format {
            case .article: draft.article
            case .narration: draft.narration
            case .shootingCopy: try draft.shootingCopy(files: files)
            }
            try content.write(to: url, atomically: true, encoding: .utf8)
        }
    }

    func copyShortDraft() {
        attempt {
            let draft = try shortDraft()
            let copy = kind == .blogPost ? draft.article : draft.narration
            NSPasteboard.general.clearContents()
            NSPasteboard.general.setString(copy, forType: .string)
        }
    }
}
