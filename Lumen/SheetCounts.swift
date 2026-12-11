import Foundation
import NaturalLanguage

enum GoalUnit: String, CaseIterable, CodingKey {
    case words, characters, paragraphs, sentences, lines, pages

    func label(for count: Int?) -> String {
        count == 1 ? String(rawValue.dropLast()) : rawValue
    }

    var hint: String? {
        switch self {
        case .paragraphs: "A blank line starts a new paragraph."
        case .lines: "Counts lines separated by a return, including blank lines."
        case .pages: "Estimated at \(SheetCounts.wordsPerPage) words per page. A partial page counts as one."
        default: nil
        }
    }
}

struct SheetCounts {
    static let wordsPerPage = 250
    let words: Int
    let characters: Int
    let paragraphs: Int
    let sentences: Int
    let lines: Int

    static let zero = Self(words: 0, characters: 0, paragraphs: 0, sentences: 0, lines: 0)

    static func + (lhs: Self, rhs: Self) -> Self {
        Self(words: lhs.words + rhs.words, characters: lhs.characters + rhs.characters,
             paragraphs: lhs.paragraphs + rhs.paragraphs, sentences: lhs.sentences + rhs.sentences,
             lines: lhs.lines + rhs.lines)
    }

    subscript(unit: GoalUnit) -> Int {
        switch unit {
        case .words: words
        case .characters: characters
        case .paragraphs: paragraphs
        case .sentences: sentences
        case .lines: lines
        case .pages: words == 0 ? 0 : 1 + (words - 1) / Self.wordsPerPage
        }
    }
}

extension SheetCounts {
    init(_ text: String) {
        words = text.split(whereSeparator: \.isWhitespace).count
        let prose = text.utf8.contains(where: { "#>*_".utf8.contains($0) }) ? PassageText(text).string : text
        let visible = prose.contains("[^") ? Source.markerPattern.stringByReplacingMatches(
            in: prose, range: NSRange(prose.startIndex..., in: prose), withTemplate: "") : prose
        characters = visible.count

        var blocks = 0
        var lineCount = 0
        var inParagraph = false
        visible.enumerateLines { line, _ in
            lineCount += 1
            let hasText = line.contains { !$0.isWhitespace }
            if hasText && !inParagraph { blocks += 1 }
            inParagraph = hasText
        }
        paragraphs = blocks
        lines = lineCount

        let tokenizer = NLTokenizer(unit: .sentence)
        tokenizer.string = visible
        var sentenceCount = 0
        tokenizer.enumerateTokens(in: visible.startIndex..<visible.endIndex) { range, _ in
            if visible[range].contains(where: { !$0.isWhitespace }) { sentenceCount += 1 }
            return true
        }
        sentences = sentenceCount
    }
}
