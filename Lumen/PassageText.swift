import Foundation

// Map a visible quotation back to its original UTF-16 range after an emphasis or heading change.
struct PassageText {
    private static let block = try! NSRegularExpression(pattern: #"(?m)^(?:#{1,6}|>) "#)
    let string: String
    private let gaps: [(source: NSRange, offset: Int)]

    init(_ source: String) {
        let raw = source as NSString
        let full = NSRange(location: 0, length: raw.length)
        var markers = Self.block.matches(in: source, range: full).map(\.range)
        for format in [WritingFormat.bold, .italic] {
            for run in format.runs(in: source, range: full) { markers += [run.range(at: 1), run.range(at: 3)] }
        }
        var gaps: [(NSRange, Int)] = []
        var start = 0
        let output = NSMutableString(capacity: raw.length)
        for mark in markers.sorted(by: { $0.location < $1.location }) where mark.location >= start {
            output.append(raw.substring(with: NSRange(location: start, length: mark.location - start)))
            gaps.append((mark, output.length))
            start = NSMaxRange(mark)
        }
        output.append(raw.substring(from: start))
        string = output as String
        self.gaps = gaps
    }

    func visibleOffset(_ source: Int) -> Int {
        source - gaps.reduce(0) { $0 + min($1.source.length, max(0, source - $1.source.location)) }
    }

    func sourceRange(for visible: NSRange) -> NSRange {
        let start = visible.location + gaps.reduce(0) { $0 + ($1.offset <= visible.location ? $1.source.length : 0) }
        let end = NSMaxRange(visible) + gaps.reduce(0) { $0 + ($1.offset < NSMaxRange(visible) ? $1.source.length : 0) }
        return NSRange(location: start, length: end - start)
    }
}
