import Foundation
import NaturalLanguage
import SwiftUI

struct Finding: Identifiable {
    enum Kind: String, CaseIterable { case sentence = "Long sentence", repeated = "Repeated wording", adverb = "Adverb" }
    var kind: Kind
    var range: NSRange
    var passage: String
    var reason: String
    var id: String { "\(kind.rawValue)-\(range.location)-\(range.length)" }
}

enum Revision {
    // A small explicit list keeps this English-language pass predictable and available offline.
    static let adverbs: Set<String> = ["actually", "apparently", "basically", "certainly", "clearly", "completely", "definitely", "extremely", "fairly", "frequently", "generally", "literally", "merely", "obviously", "particularly", "probably", "quickly", "quite", "rather", "really", "simply", "slowly", "suddenly", "totally", "usually", "very"]
    private static let word = try! NSRegularExpression(pattern: #"[\p{L}\p{M}]+(?:['’][\p{L}\p{M}]+)*"#)
    private static let blockQuote = try! NSRegularExpression(pattern: #"(?m)^ {0,3}>[^\r\n\u0085\u2028\u2029]*"#)

    static func examine(_ text: String) -> [Finding] {
        // Mask in UTF-16 so every finding still selects the original TextKit range.
        let masked = NSMutableString(string: text)
        let full = NSRange(location: 0, length: masked.length)
        for pattern in [Source.markerPattern, blockQuote] {
            for match in pattern.matches(in: text, range: full) {
                masked.replaceCharacters(in: match.range, with: String(repeating: " ", count: match.range.length))
            }
        }
        let prose = masked as String
        let tokenizer = NLTokenizer(unit: .sentence)
        tokenizer.setLanguage(.english)
        tokenizer.string = prose
        var findings: [Finding] = []
        tokenizer.enumerateTokens(in: prose.startIndex..<prose.endIndex) { sentence, _ in
            guard !Task.isCancelled else { return false }
            let range = NSRange(sentence, in: prose)
            let words = word.matches(in: prose, range: range)
            if words.count >= 32 {
                findings.append(Finding(kind: .sentence, range: range, passage: excerpt(masked, in: range),
                                        reason: "\(words.count) words in one sentence. Look for a place where the thought turns."))
            }
            var previous = "", tokens: [String] = [], phrases: Set<String> = []
            for (i, match) in words.enumerated() {
                let original = masked.substring(with: match.range), token = original.lowercased()
                tokens.append(token)
                if token == previous {
                    findings.append(Finding(kind: .repeated, range: match.range, passage: original,
                                            reason: "The same word appears twice in succession."))
                } else if i >= 2 {
                    let phrase = tokens[(i-2)...i].joined(separator: " ")
                    if !phrases.insert(phrase).inserted {
                        let span = NSUnionRange(words[i-2].range, match.range)
                        findings.append(Finding(kind: .repeated, range: span, passage: excerpt(masked, in: span),
                                                reason: "This three-word phrase already appears in this sentence."))
                    }
                }
                if adverbs.contains(token) {
                    findings.append(Finding(kind: .adverb, range: match.range, passage: original,
                                            reason: "A common adverb. Check whether the verb already conveys this meaning."))
                }
                previous = token
            }
            return true
        }
        return findings
    }

    private static func excerpt(_ prose: NSString, in range: NSRange) -> String {
        prose.substring(with: range).split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    static func adjacent(in findings: [Finding], selection: NSRange, current: String?, forward: Bool) -> Finding? {
        guard !findings.isEmpty else { return nil }
        if let index = findings.firstIndex(where: { $0.id == current && $0.range == selection }) {
            return forward ? findings[(index + 1) % findings.count] : findings[index > 0 ? index - 1 : findings.count - 1]
        }
        // After an edit, use the current caret against freshly calculated ranges.
        if forward { return findings.first { $0.range.location >= NSMaxRange(selection) } ?? findings.first }
        return findings.last { $0.range.location < selection.location } ?? findings.last
    }
}

struct RevisionMargin: View {
    @ObservedObject var model: Workspace
    @State private var findings: [Finding] = []
    @State private var reviewed: String?
    @State private var category: Finding.Kind?
    @State private var current: String?

    private var visibleFindings: [Finding] {
        guard let category else { return findings }
        return findings.filter { $0.kind == category }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                VStack(alignment: .leading, spacing: 4) {
                    Text("Revise").font(.title2.bold())
                    Text(model.sheet?.title ?? "").font(.subheadline).foregroundStyle(.secondary)
                }
                Spacer()
                Button("Return to Writing", systemImage: "sidebar.right") { model.returnToWriting() }.labelStyle(.iconOnly)
            }.padding(16)
            Divider()
            Picker("Show", selection: $category) {
                Text("All findings").tag(Finding.Kind?.none)
                ForEach(Finding.Kind.allCases, id: \.self) { kind in Text(kind.rawValue).tag(Optional(kind)) }
            }.pickerStyle(.menu).padding(.horizontal, 16).padding(.top, 10)
            let visible = visibleFindings
            HStack {
                Button("Previous") { step(visible, forward: false) }
                Button("Next") { step(visible, forward: true) }
            }.controlSize(.small).padding(.horizontal, 16).padding(.vertical, 8)
                .disabled(reviewed != model.text || visible.isEmpty)
            if reviewed != model.text { ProgressView().controlSize(.small).padding() }
            else if visible.isEmpty { Text("No findings in this pass.").foregroundStyle(.secondary).padding() }
            else {
                ScrollViewReader { proxy in
                    List(visible) { finding in
                        Button { select(finding) } label: {
                            VStack(alignment: .leading, spacing: 5) {
                                Text(finding.kind.rawValue).font(.caption.weight(.semibold)).foregroundStyle(.secondary)
                                Text(finding.passage).lineLimit(2)
                                Text(finding.reason).font(.caption).foregroundStyle(.secondary)
                            }.padding(.vertical, 5).frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
                        }.buttonStyle(.plain).accessibilityAddTraits(current == finding.id ? .isSelected : [])
                            .listRowBackground(current == finding.id ? Color.accentColor.opacity(0.12) : Color.clear)
                    }.listStyle(.plain)
                        .onChange(of: current) { _, id in if let id { proxy.scrollTo(id) } }
                }
            }
            Spacer(minLength: 0)
        }
        .onChange(of: category) { _, _ in current = nil }
        .onChange(of: model.selected) { _, _ in current = nil }
        .task(id: model.text) {
            let input = model.text
            current = nil
            do { try await Task.sleep(for: .milliseconds(250)) } catch { return }
            let analysis = Task.detached(priority: .utility) { Revision.examine(input) }
            let result = await withTaskCancellationHandler { await analysis.value } onCancel: { analysis.cancel() }
            guard !Task.isCancelled else { return }
            findings = result; reviewed = input
        }
    }

    private func step(_ visible: [Finding], forward: Bool) {
        let selection = model.editor.view?.selectedRange() ?? model.caret
        if let finding = Revision.adjacent(in: visible, selection: selection, current: current, forward: forward) {
            select(finding)
        }
    }

    private func select(_ finding: Finding) {
        guard reviewed == model.text else { return }
        current = finding.id
        model.editor.select(finding.range)
    }
}
