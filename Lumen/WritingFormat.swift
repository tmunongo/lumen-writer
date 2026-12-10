import Foundation

enum WritingFormat: String, CaseIterable {
    case body = "Body", heading = "Heading", subheading = "Subheading", quote = "Block Quotation", bullet = "Bulleted List"
    case bold = "Bold", italic = "Italic"

    var isInline: Bool { self == .bold || self == .italic }
    var marker: String {
        switch self {
        case .body: ""
        case .heading: "# "
        case .subheading: "## "
        case .quote: "> "
        case .bullet: "- "
        case .bold: "**"
        case .italic: "_"
        }
    }

    private static let blockPrefix = try! NSRegularExpression(pattern: #"^(?:#{1,6}|>|[-*+]) "#)
    static let boldPattern = try! NSRegularExpression(pattern: #"(\*\*)([^\n]+?)(\*\*)"#)
    static let italicPatterns = [
        try! NSRegularExpression(pattern: #"(?<!\*)(\*)([^*\n]+?)(\*)(?!\*)"#),
        try! NSRegularExpression(pattern: #"(?<![\p{L}\p{N}_])(_)([^_\n]+?)(_)(?![\p{L}\p{N}_])"#)
    ]

    func runs(in text: String, range: NSRange) -> [NSTextCheckingResult] {
        let patterns = self == .bold ? [Self.boldPattern] : Self.italicPatterns
        return patterns.flatMap { $0.matches(in: text, range: range) }.sorted { $0.range.location < $1.range.location }
    }

    // All document, selection and replacement offsets use TextKit's UTF-16 coordinates.
    struct Edit {
        let range: NSRange
        let replacement: String
        let selection: NSRange
    }

    func edit(_ string: String, selection: NSRange) -> Edit? {
        let raw = string as NSString
        guard selection.location != NSNotFound, NSMaxRange(selection) <= raw.length else { return nil }
        let lines = raw.lineRange(for: selection)
        let input = raw.substring(with: lines) as NSString
        let local = NSRange(location: selection.location - lines.location, length: selection.length)
        var start = 0, pieces: [(NSRange, NSRange)] = []
        repeat {
            var end = 0, contentsEnd = 0
            input.getLineStart(nil, end: &end, contentsEnd: &contentsEnd, for: NSRange(location: start, length: 0))
            let line = NSRange(location: start, length: contentsEnd - start)
            let from = max(start, min(NSMaxRange(line), local.location))
            let to = max(from, min(NSMaxRange(line), NSMaxRange(local)))
            pieces.append((line, NSRange(location: from - start, length: to - from)))
            start = end
        } while start < input.length

        let removeStyle = isInline && pieces.allSatisfy { line, selected in
            let content = input.substring(with: line) as NSString
            let trimmed = content.substring(with: selected).trimmingCharacters(in: .whitespaces)
            if trimmed.isEmpty { return true }
            let span = content.range(of: trimmed, options: .literal, range: selected)
            return runs(in: content as String, range: NSRange(location: 0, length: content.length)).contains {
                NSIntersectionRange($0.range, span) == span
            }
        }
        var edits: [(range: NSRange, edit: Edit)] = []
        for (line, selected) in pieces {
            let content = input.substring(with: line) as NSString
            if isInline {
                if let edit = inlineEdit(content, selected, removing: removeStyle) { edits.append((line, edit)) }
            } else {
                let full = NSRange(location: 0, length: content.length)
                let prefix = Self.blockPrefix.firstMatch(in: content as String, range: full)?.range.length ?? 0
                let result = marker + content.substring(from: prefix)
                func mapped(_ point: Int) -> Int { marker.utf16.count + max(0, point - prefix) }
                let mappedSelection = NSRange(location: mapped(selected.location), length: mapped(NSMaxRange(selected)) - mapped(selected.location))
                edits.append((line, Edit(range: full, replacement: result, selection: mappedSelection)))
            }
        }
        guard let first = edits.first, let last = edits.last else { return nil }
        let output = NSMutableString(string: input as String)
        for (line, edit) in edits.reversed() { output.replaceCharacters(in: line, with: edit.replacement) }
        let deltaBeforeLast = edits.dropLast().reduce(0) { $0 + $1.edit.replacement.utf16.count - $1.range.length }
        let lower = first.range.location + first.edit.selection.location
        let upper = deltaBeforeLast + last.range.location + NSMaxRange(last.edit.selection)
        return Edit(range: lines, replacement: output as String,
                    selection: NSRange(location: lines.location + lower, length: upper - lower))
    }

    private func inlineEdit(_ line: NSString, _ selection: NSRange, removing: Bool) -> Edit? {
        let full = NSRange(location: 0, length: line.length)
        var lower = selection.location, upper = NSMaxRange(selection)
        while lower < upper && line.substring(with: NSRange(location: lower, length: 1)).isWhitespaceOnly { lower += 1 }
        while upper > lower && line.substring(with: NSRange(location: upper - 1, length: 1)).isWhitespaceOnly { upper -= 1 }
        guard lower < upper else { return nil }
        let selected = NSRange(location: lower, length: upper - lower)
        let hits = runs(in: line as String, range: full).filter { NSIntersectionRange($0.range, selected).length > 0 }
        let region = hits.reduce(selected) { NSUnionRange($0, $1.range) }
        let delimiters = hits.flatMap { [$0.range(at: 1), $0.range(at: 3)] }.sorted { $0.location < $1.location }
        let plain = NSMutableString(string: line.substring(with: region))
        for mark in delimiters.reversed() {
            plain.deleteCharacters(in: NSRange(location: mark.location - region.location, length: mark.length))
        }
        func offset(_ point: Int) -> Int {
            point - region.location - delimiters.reduce(0) { $0 + min($1.length, max(0, point - $1.location)) }
        }
        let a = offset(lower), b = offset(upper)
        guard a < b else { return nil }
        let delimiter = hits.first.map { line.substring(with: $0.range(at: 1)) } ?? marker
        func wrapped(_ part: String) -> String {
            let body = part.trimmingCharacters(in: .whitespaces)
            guard !body.isEmpty, let range = part.range(of: body) else { return part }
            return part[..<range.lowerBound] + delimiter + body + delimiter + part[range.upperBound...]
        }
        let replacement: String, selectedStart: Int
        if removing {
            let before = wrapped(plain.substring(to: a))
            replacement = before + plain.substring(with: NSRange(location: a, length: b - a)) + wrapped(plain.substring(from: b))
            selectedStart = before.utf16.count
        } else {
            // CommonMark allows asterisks for emphasis inside a word.
            func touchesWord(at index: Int) -> Bool {
                guard index >= 0, index < line.length else { return false }
                return line.rangeOfCharacter(from: .alphanumerics, options: [], range: NSRange(location: index, length: 1)).location != NSNotFound
            }
            let intraword = self == .italic && delimiter == "_" && (touchesWord(at: region.location - 1) || touchesWord(at: NSMaxRange(region)))
            let mark = intraword ? "*" : delimiter
            replacement = mark + (plain as String) + mark
            selectedStart = mark.utf16.count + a
        }
        return Edit(range: full, replacement: line.replacingCharacters(in: region, with: replacement),
                    selection: NSRange(location: region.location + selectedStart, length: b - a))
    }
}

private extension String {
    var isWhitespaceOnly: Bool { !isEmpty && trimmingCharacters(in: .whitespaces).isEmpty }
}
