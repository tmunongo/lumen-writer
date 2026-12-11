import Foundation
import NaturalLanguage

enum GoalUnit: String, CaseIterable, CodingKey {
    case words, characters, paragraphs, sentences, lines, pages, readingTime

    func label(for count: Int?) -> String {
        if self == .readingTime { return "reading time" }
        return count == 1 ? String(rawValue.dropLast()) : rawValue
    }

    func title(for kind: ProjectKind) -> String {
        if self == .readingTime { return kind == .youtubeScript ? "Narration time" : "Reading time" }
        return rawValue.capitalized
    }

    func format(_ amount: Int) -> String {
        self == .readingTime ? ReadingTime.clock(amount) : amount.formatted()
    }

    func hint(for kind: ProjectKind) -> String? {
        switch self {
        case .paragraphs: "A blank line starts a new paragraph."
        case .lines: "Counts lines separated by a return, including blank lines."
        case .pages: "Estimated at \(SheetCounts.wordsPerPage) words per page. A partial page counts as one."
        case .readingTime: "Use minutes or m:ss. Estimated at \(ReadingTime.wordsPerMinute(for: kind)) words per minute."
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
    let readingWords: Int

    static let zero = Self(words: 0, characters: 0, paragraphs: 0, sentences: 0, lines: 0, readingWords: 0)

    static func + (lhs: Self, rhs: Self) -> Self {
        Self(words: lhs.words + rhs.words, characters: lhs.characters + rhs.characters,
             paragraphs: lhs.paragraphs + rhs.paragraphs, sentences: lhs.sentences + rhs.sentences,
             lines: lhs.lines + rhs.lines, readingWords: lhs.readingWords + rhs.readingWords)
    }

    subscript(unit: GoalUnit, kind: ProjectKind = .book) -> Int {
        switch unit {
        case .words: words
        case .characters: characters
        case .paragraphs: paragraphs
        case .sentences: sentences
        case .lines: lines
        case .pages: words == 0 ? 0 : 1 + (words - 1) / Self.wordsPerPage
        case .readingTime: ReadingTime.seconds(forWords: readingWords, kind: kind)
        }
    }
}

extension SheetCounts {
    init(_ text: String) {
        words = text.split(whereSeparator: \.isWhitespace).count
        let prose = text.utf8.contains(where: { "#>*_".utf8.contains($0) }) ? PassageText(text).string : text
        let visible = Source.removingMarkers(from: prose)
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
        let readable = ReadingTime.renderedProse(text)
        readingWords = readable.split(whereSeparator: \.isWhitespace).count
        tokenizer.string = readable
        var sentenceCount = 0
        tokenizer.enumerateTokens(in: readable.startIndex..<readable.endIndex) { range, _ in
            if readable[range].contains(where: { !$0.isWhitespace }) { sentenceCount += 1 }
            return true
        }
        sentences = sentenceCount
    }
}
