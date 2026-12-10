import SwiftUI

struct ChapterCitations: Identifiable {
    struct Place: Identifiable {
        var id: Int { range.location }
        let sheet: String
        let context: String
        let range: NSRange
    }

    struct Entry: Identifiable {
        let id: UUID
        let source: Source?
        let places: [Place]
    }

    let id: UUID
    let title: String
    let entries: [Entry]

    static func index(book: Manuscript, sections: [ReadingSection]) -> [ChapterCitations] {
        let byChapter = Dictionary(grouping: sections, by: { $0.chapter.id })
        let sources = book.sources ?? []
        let byID = Dictionary(sources.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        return book.chapters.map { chapter in
            var references: [UUID: [Place]] = [:]
            var order = sources.filter { $0.uses.contains(where: { $0.chapter == chapter.id }) }.map(\.id)
            var known = Set(order)
            for part in byChapter[chapter.id] ?? [] {
                let raw = part.text as NSString
                for match in Source.markerPattern.matches(in: part.text, range: NSRange(location: 0, length: raw.length)) {
                    guard let id = UUID(uuidString: raw.substring(with: match.range(at: 2))),
                          let span = Range(match.range, in: part.text) else { continue }
                    if known.insert(id).inserted { order.append(id) }
                    let left = part.text[..<span.lowerBound].suffix(65)
                    let tail = part.text[span.upperBound...].prefix(40)
                    let number = match.range(at: 1)
                    let label = number.location == NSNotFound ? "[source]" : "[" + raw.substring(with: number) + "]"
                    let context = (String(left) + label + tail).components(separatedBy: .whitespacesAndNewlines)
                        .filter { !$0.isEmpty }.joined(separator: " ")
                    let compact = Source.markerPattern.stringByReplacingMatches(in: context, range: NSRange(location: 0, length: context.utf16.count), withTemplate: "")
                    let place = Place(sheet: part.sheet.title, context: compact,
                                      range: NSRange(location: part.bodyRange.location + match.range.location, length: match.range.length))
                    references[id, default: []].append(place)
                }
            }
            return ChapterCitations(id: chapter.id, title: chapter.title,
                                   entries: order.map { id in Entry(id: id, source: byID[id], places: references[id] ?? []) })
        }
    }
}

struct ReadingSources: View {
    let chapters: [ChapterCitations]
    let select: (NSRange) -> Void
    let show: (Source) -> Void
    let write: (UUID, UUID) -> Void
    @State private var uncited = false

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                Text("Chapter sources").font(.headline)
                Picker("Citation status", selection: $uncited) {
                    Text("Cited").tag(false)
                    Text("Uncited").tag(true)
                }.pickerStyle(.segmented).labelsHidden()
                if chapters.allSatisfy({ entries($0).isEmpty }) {
                    Text(uncited ? "No uncited sources in this manuscript." : "No source notes in the prose yet.")
                        .font(.callout).foregroundStyle(.secondary)
                }
                ForEach(chapters) { chapter in
                    let visible = entries(chapter)
                    if !visible.isEmpty {
                        Text(chapter.title).font(.subheadline.weight(.semibold))
                        ForEach(visible) { item in
                            VStack(alignment: .leading, spacing: 6) {
                                if let source = item.source {
                                    Button(source.title) { show(source) }
                                        .buttonStyle(.link).multilineTextAlignment(.leading)
                                    if uncited, let use = source.uses.first(where: { $0.chapter == chapter.id }) {
                                        Text(use.takeaway.isEmpty ? source.excerpt : use.takeaway).lineLimit(3).font(.callout)
                                        Button("Open in Chapter") { write(source.id, chapter.id) }.controlSize(.small)
                                    }
                                } else { Text("Missing source record").foregroundStyle(.secondary) }
                                ForEach(item.places) { place in
                                    Button { select(place.range) } label: {
                                        VStack(alignment: .leading, spacing: 2) {
                                            Text(place.sheet).font(.caption.weight(.medium))
                                            Text(place.context).font(.caption).foregroundStyle(.secondary).lineLimit(2)
                                        }.frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
                                    }.buttonStyle(.plain).help("Show this citation in the manuscript")
                                }
                            }
                            Divider()
                        }
                    }
                }
            }.padding(14).frame(maxWidth: .infinity, alignment: .leading)
        }.background(Color(nsColor: .windowBackgroundColor))
    }

    private func entries(_ chapter: ChapterCitations) -> [ChapterCitations.Entry] {
        chapter.entries.filter { $0.places.isEmpty == uncited }
    }
}
