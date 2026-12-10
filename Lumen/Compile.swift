import AppKit
import CoreText
import UniformTypeIdentifiers

struct CompiledManuscript {
    let markdown: String
    let readingText: String

    init(book: Manuscript, files: ProjectFiles, chapterID: UUID?) throws {
        let chapters = book.chapters.filter { chapterID == nil || $0.id == chapterID }
        guard !chapters.isEmpty else { throw ManuscriptError.invalid }
        var markdownBlocks: [String] = [], readingBlocks: [String] = []
        var cited: [Source] = []
        func append(_ block: String) { markdownBlocks.append(block); readingBlocks.append(block) }
        if chapterID == nil { append("# " + book.title) }
        for chapter in chapters {
            append((chapterID == nil ? "## " : "# ") + chapter.title)
            for sheet in chapter.sheets {
                if chapter.sheets.count > 1 { append((chapterID == nil ? "### " : "## ") + sheet.title) }
                let raw = try files.readText(sheet) as NSString
                var start = 0, markdown = "", reading = ""
                for match in Source.markerPattern.matches(in: raw as String, range: NSRange(location: 0, length: raw.length)) {
                    let prefix = raw.substring(with: NSRange(location: start, length: match.range.location - start))
                    markdown += prefix; reading += prefix
                    guard let id = UUID(uuidString: raw.substring(with: match.range(at: 1))),
                          let source = book.sources?.first(where: { $0.id == id }) else {
                        throw CheckInput("A source note in “\(sheet.title)” has no matching source. Restore the source or remove the note before exporting.")
                    }
                    if !cited.contains(where: { $0.id == id }) { cited.append(source) }
                    let number = cited.firstIndex(where: { $0.id == id })! + 1
                    markdown += "[^lumen-\(number)]"; reading += "[\(number)]"
                    start = NSMaxRange(match.range)
                }
                markdownBlocks.append(markdown + raw.substring(from: start))
                readingBlocks.append(reading + raw.substring(from: start))
            }
        }
        if !cited.isEmpty {
            readingBlocks.append("## Source notes")
            for (i, source) in cited.enumerated() {
                let attribution = source.attribution.components(separatedBy: .newlines).joined(separator: " ")
                markdownBlocks.append("[^lumen-\(i + 1)]: " + attribution)
                readingBlocks.append("[\(i + 1)] " + attribution)
            }
        }
        markdown = markdownBlocks.joined(separator: "\n\n") + "\n"
        readingText = readingBlocks.joined(separator: "\n\n") + "\n"
    }

    func pdf(title: String) throws -> Data {
        let body = NSMutableAttributedString(string: "")
        var code = false
        for line in readingText.components(separatedBy: "\n") {
            if line.hasPrefix("~~~") || line.hasPrefix("\u{60}\u{60}\u{60}") { code.toggle(); continue }
            let trimmed = line.drop(while: { $0 == "#" })
            let depth = line.count - trimmed.count
            let heading = !code && (1...6).contains(depth) && trimmed.first == " "
            let quote = !code && line.hasPrefix("> ")
            let bullet = !code && (line.hasPrefix("- ") || line.hasPrefix("* "))
            let text = heading ? String(trimmed.dropFirst()) : quote ? String(line.dropFirst(2)) : bullet ? "• " + line.dropFirst(2) : line
            let size: CGFloat = heading ? (depth == 1 ? 24 : depth == 2 ? 19 : 15) : 12
            let font = code ? NSFont.monospacedSystemFont(ofSize: size - 1, weight: .regular) : NSFont(name: heading ? "Georgia-Bold" : "Georgia", size: size) ?? NSFont.systemFont(ofSize: size)
            let style = NSMutableParagraphStyle()
            style.lineSpacing = 3
            style.paragraphSpacing = heading ? 5 : 1
            if quote { style.headIndent = 16; style.firstLineHeadIndent = 16 }
            let attributes: [NSAttributedString.Key: Any] = [.font: font, .paragraphStyle: style, .foregroundColor: NSColor.black]
            if text.isEmpty { body.append(NSAttributedString(string: "\n", attributes: [.font: NSFont.systemFont(ofSize: 5)])); continue }
            if !code, let rendered = try? AttributedString(markdown: text, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace)) {
                for run in rendered.runs {
                    var attrs = attributes
                    var traits: NSFontTraitMask = []
                    if run.inlinePresentationIntent?.contains(.stronglyEmphasized) == true { traits.insert(.boldFontMask) }
                    if run.inlinePresentationIntent?.contains(.emphasized) == true { traits.insert(.italicFontMask) }
                    if !traits.isEmpty { attrs[.font] = NSFontManager.shared.convert(font, toHaveTrait: traits) }
                    if let link = run.link { attrs[.link] = link; attrs[.underlineStyle] = 1 }
                    body.append(NSAttributedString(string: String(rendered[run.range].characters), attributes: attrs))
                }
            } else { body.append(NSAttributedString(string: text, attributes: attributes)) }
            body.append(NSAttributedString(string: "\n", attributes: attributes))
        }

        let output = NSMutableData()
        var page = CGRect(x: 0, y: 0, width: 595, height: 842)
        guard let consumer = CGDataConsumer(data: output), let context = CGContext(consumer: consumer, mediaBox: &page, [kCGPDFContextTitle: title] as CFDictionary) else { throw CheckInput("The PDF could not be created.") }
        let framesetter = CTFramesetterCreateWithAttributedString(body)
        let path = CGPath(rect: page.insetBy(dx: 65, dy: 68), transform: nil)
        var position = 0, number = 1
        while position < body.length {
            let frame = CTFramesetterCreateFrame(framesetter, CFRange(location: position, length: 0), path, nil)
            let used = CTFrameGetVisibleStringRange(frame).length
            guard used > 0 else { throw CheckInput("The PDF could not fit part of the manuscript on a page.") }
            context.beginPDFPage(nil)
            context.textMatrix = .identity
            CTFrameDraw(frame, context)
            let footer = NSAttributedString(string: String(number), attributes: [.font: NSFont.systemFont(ofSize: 10), .foregroundColor: NSColor.darkGray])
            context.textPosition = CGPoint(x: page.midX, y: 32)
            CTLineDraw(CTLineCreateWithAttributedString(footer), context)
            context.endPDFPage()
            position += used; number += 1
        }
        context.closePDF()
        return output as Data
    }
}

extension Workspace {
    func export(pdf: Bool, wholeBook: Bool) {
        guard let book, let files, let chapter else { return }
        let name = wholeBook ? book.title : chapter.title
        let panel = NSSavePanel()
        panel.allowedContentTypes = [pdf ? .pdf : UTType(filenameExtension: "md")!]
        panel.nameFieldStringValue = name.replacingOccurrences(of: "/", with: "-") + (pdf ? ".pdf" : ".md")
        guard panel.runModal() == .OK, let url = panel.url else { return }
        attempt {
            try flush()
            // Export the latest coordinated version, including changes from other windows or Macs.
            let snapshot = try files.load().0
            let compiled = try CompiledManuscript(book: snapshot, files: files, chapterID: wholeBook ? nil : chapter.id)
            let bytes = pdf ? try compiled.pdf(title: name) : Data(compiled.markdown.utf8)
            try bytes.write(to: url, options: .atomic)
        }
    }
}
