import Foundation
import NaturalLanguage
import SwiftUI

struct Finding: Identifiable {
    enum Kind: String { case sentence = "Long sentence", repeated = "Repeated wording", adverb = "Adverb" }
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

    static func examine(_ text: String) -> [Finding] {
        let string = text as NSString
        let tokenizer = NLTokenizer(unit: .sentence)
        tokenizer.setLanguage(.english)
        tokenizer.string = text
        var findings: [Finding] = []
        tokenizer.enumerateTokens(in: text.startIndex..<text.endIndex) { sentence, _ in
            guard !Task.isCancelled else { return false }
            let range = NSRange(sentence, in: text)
            let words = word.matches(in: text, range: range)
            if words.count >= 32 {
                findings.append(Finding(kind: .sentence, range: range, passage: string.substring(with: range),
                                        reason: "\(words.count) words in one sentence. Look for a place where the thought turns."))
            }
            var previous = "", tokens: [String] = [], phrases: Set<String> = []
            for (i, match) in words.enumerated() {
                let original = string.substring(with: match.range), token = original.lowercased()
                tokens.append(token)
                if token == previous {
                    findings.append(Finding(kind: .repeated, range: match.range, passage: original,
                                            reason: "The same word appears twice in succession."))
                } else if i >= 2 {
                    let phrase = tokens[(i-2)...i].joined(separator: " ")
                    if !phrases.insert(phrase).inserted {
                        let span = NSUnionRange(words[i-2].range, match.range)
                        findings.append(Finding(kind: .repeated, range: span, passage: string.substring(with: span),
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
}

struct RevisionMargin: View {
    @ObservedObject var model: Workspace
    @State private var findings: [Finding] = []
    @State private var reviewed: String?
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
            if reviewed != model.text { ProgressView().controlSize(.small).padding() }
            else if findings.isEmpty { Text("No issues found in this pass.").foregroundStyle(.secondary).padding() }
            else {
                List(findings) { finding in
                    Button {
                        if reviewed == model.text { model.editor.select(finding.range) }
                    } label: {
                        VStack(alignment: .leading, spacing: 5) {
                            Text(finding.kind.rawValue).font(.caption.weight(.semibold)).foregroundStyle(.secondary)
                            Text(finding.passage).lineLimit(2)
                            Text(finding.reason).font(.caption).foregroundStyle(.secondary)
                        }.padding(.vertical, 5).frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
                    }.buttonStyle(.plain)
                }.listStyle(.plain)
            }
            Spacer(minLength: 0)
        }
        .task(id: model.text) {
            let input = model.text
            do { try await Task.sleep(for: .milliseconds(250)) } catch { return }
            let analysis = Task.detached(priority: .utility) { Revision.examine(input) }
            let result = await withTaskCancellationHandler { await analysis.value } onCancel: { analysis.cancel() }
            guard !Task.isCancelled else { return }
            findings = result; reviewed = input
        }
    }
}
