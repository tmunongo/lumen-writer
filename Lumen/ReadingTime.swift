import Foundation

enum ReadingTime {
    static func renderedProse(_ markdown: String) -> String {
        let text = Source.removingMarkers(from: markdown).replacingOccurrences(of: #"(?m)^ {0,3}(?:#{1,6}|>|[-*+]|\d+[.)])\s+"#,
                                            with: "", options: .regularExpression)
        let options = AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace)
        guard let rendered = try? AttributedString(markdown: text, options: options) else { return text }
        return String(rendered.characters)
    }

    static func wordsPerMinute(for kind: ProjectKind) -> Int { kind == .youtubeScript ? 150 : 250 }

    static func seconds(forWords words: Int, kind: ProjectKind) -> Int {
        Int(ceil(Double(words) * 60 / Double(wordsPerMinute(for: kind))))
    }

    static func clock(_ seconds: Int) -> String {
        "\(seconds / 60):" + String(format: "%02d", seconds % 60)
    }

    // A bare number is minutes. The stored target is always whole seconds.
    static func target(from input: String) -> Int? {
        let text = input.trimmingCharacters(in: .whitespacesAndNewlines)
        let parts = text.split(separator: ":", omittingEmptySubsequences: false)
        guard (1...2).contains(parts.count), parts.allSatisfy({ !$0.isEmpty && $0.allSatisfy(\.isNumber) }),
              let minutes = Int(parts[0]) else { return nil }
        var seconds = 0
        if parts.count == 2 {
            guard parts[1].count == 2, let value = Int(parts[1]), value < 60 else { return nil }
            seconds = value
        }
        guard minutes <= (Int.max - seconds) / 60 else { return nil }
        let total = minutes * 60 + seconds
        return total > 0 ? total : nil
    }
}
