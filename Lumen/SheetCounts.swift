import Foundation

enum GoalUnit: String, CaseIterable, CodingKey {
    case words, characters, paragraphs

    func label(for count: Int?) -> String {
        count == 1 ? String(rawValue.dropLast()) : rawValue
    }

    var hint: String? {
        switch self {
        case .paragraphs: "A blank line starts a new paragraph."
        default: nil
        }
    }
}

struct SheetCounts {
    let words: Int
    let characters: Int
    let paragraphs: Int

    static let zero = Self(words: 0, characters: 0, paragraphs: 0)

    static func + (lhs: Self, rhs: Self) -> Self {
        Self(words: lhs.words + rhs.words, characters: lhs.characters + rhs.characters,
             paragraphs: lhs.paragraphs + rhs.paragraphs)
    }

    subscript(unit: GoalUnit) -> Int {
        switch unit {
        case .words: words
        case .characters: characters
        case .paragraphs: paragraphs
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
        var inParagraph = false
        visible.enumerateLines { line, _ in
            let hasText = line.contains { !$0.isWhitespace }
            if hasText && !inParagraph { blocks += 1 }
            inParagraph = hasText
        }
        paragraphs = blocks
    }
}
