import SwiftUI
import ImageIO
import UniformTypeIdentifiers

struct ShortExportItems: View {
    @ObservedObject var model: Workspace

    var body: some View {
        if model.kind == .blogPost {
            Button("Copy Article as Markdown") { model.copyShortDraft() }
            Button("Article as Markdown…") { model.exportShort(.article) }
        } else {
            Button("Copy Narration") { model.copyShortDraft() }
            Button("Narration as Text…") { model.exportShort(.narration) }
            Button("Shooting Copy as HTML…") { model.exportShort(.shootingCopy) }
        }
    }
}

struct ShotMargin: View {
    @ObservedObject var model: Workspace
    let sheet: Sheet

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                HStack {
                    Text("Shot notes").font(.headline)
                    Spacer()
                    Button("Edit…") { model.naming = .shots(sheet.id, sheet.shotNotes ?? "") }
                }
                if let notes = sheet.shotNotes { Text(notes).textSelection(.enabled) }
                Divider()
                HStack {
                    Text("Reference visuals").font(.headline)
                    Spacer()
                    Button("Attach…") {
                        let panel = NSOpenPanel()
                        panel.allowedContentTypes = [.png, .jpeg]
                        panel.allowsMultipleSelection = true
                        guard panel.runModal() == .OK else { return }
                        model.attempt { try model.attachVisuals(panel.urls, to: sheet.id) }
                    }
                }
                if let files = model.files {
                    ForEach(sheet.visuals ?? []) { visual in
                        VisualThumbnail(visual: visual, files: files)
                            .contextMenu {
                                Button("Remove from Beat") {
                                    model.attempt { try model.updatePart(sheet.id) { part, _ in part.visuals?.removeAll { $0.id == visual.id } } }
                                }
                            }
                    }
                }
            }.padding(16).frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

private struct VisualThumbnail: View {
    let visual: ReferenceVisual
    let files: ProjectFiles
    @State private var image: NSImage?
    @State private var error: String?
    @State private var retry = 0

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            if let image {
                Image(nsImage: image).resizable().scaledToFit().frame(maxHeight: 220).accessibilityLabel(visual.name)
            } else if let error {
                Text(error).font(.caption)
                Button("Retry") { retry += 1 }
            } else { ProgressView().controlSize(.small) }
            Text(visual.name).font(.caption).foregroundStyle(.secondary)
        }
        .task(id: retry) {
            let result = await Task.detached(priority: .utility) { [files, visual] in
                try Self.thumbnail(bytes: visual.bytes(in: files))
            }.result
            guard !Task.isCancelled else { return }
            switch result {
            case .success(let thumbnail): image = NSImage(cgImage: thumbnail, size: .zero); error = nil
            case .failure(let failure): error = failure.localizedDescription
            }
        }
    }

    private nonisolated static func thumbnail(bytes: Data) throws -> CGImage {
        let options: [CFString: Any] = [kCGImageSourceCreateThumbnailFromImageAlways: true,
                                        kCGImageSourceCreateThumbnailWithTransform: true,
                                        kCGImageSourceThumbnailMaxPixelSize: 650]
        guard let source = CGImageSourceCreateWithData(bytes as CFData, nil),
              let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) else {
            throw CheckInput("The reference image could not be opened.")
        }
        return image
    }
}

struct ShortPreview: View {
    @ObservedObject var model: Workspace
    @State private var draft: ShortDraft?
    @State private var error: String?
    @State private var shooting = false

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                if model.kind == .youtubeScript {
                    Picker("Script copy", selection: $shooting) {
                        Text("Narration").tag(false)
                        Text("Shooting copy").tag(true)
                    }.pickerStyle(.segmented).labelsHidden().fixedSize()
                    if let draft {
                        let seconds = draft.spokenSeconds
                        let duration = if let goal = model.book?.writingGoal, goal.unit == .readingTime {
                            goal.progress(seconds)
                        } else {
                            ReadingTime.clock(seconds)
                        }
                        Text("≈ \(duration)").monospacedDigit()
                            .help("Estimated narration time at \(ReadingTime.wordsPerMinute(for: .youtubeScript)) words per minute")
                    }
                } else { Text("Post preview").font(.headline) }
                Spacer()
                Menu("Export") { ShortExportItems(model: model) }.fixedSize().disabled(draft == nil)
                Button("Done") { model.reading = false }.keyboardShortcut(.cancelAction)
            }.padding(14)
            Divider()
            if let draft {
                ScrollView {
                    VStack(alignment: .leading, spacing: 18) {
                        if model.kind == .blogPost || shooting { Text(draft.title).font(.largeTitle.bold()) }
                        let parts = shooting ? draft.parts : draft.draftedParts
                        if parts.isEmpty { Text(model.kind == .blogPost ? "Draft a paragraph to preview your post." : "Write narration in a beat to rehearse it.").foregroundStyle(.secondary) }
                        ForEach(parts) { part in
                            VStack(alignment: .leading, spacing: 8) {
                                if shooting || (model.kind == .blogPost && part.sheet.publishHeading == true) {
                                    Text(part.sheet.title).font(.title2.bold())
                                }
                                HStack(alignment: .top, spacing: 24) {
                                    if model.kind == .blogPost {
                                        ArticleText(markdown: part.body) { model.editPreviewPart(part, paragraph: $0) }
                                    }
                                    else { Text(part.body).frame(maxWidth: .infinity, alignment: .leading) }
                                    if shooting {
                                        VStack(alignment: .leading, spacing: 8) {
                                            if let notes = part.sheet.shotNotes { Text(notes) }
                                            if let files = model.files {
                                                ForEach(part.sheet.visuals ?? []) { visual in VisualThumbnail(visual: visual, files: files) }
                                            }
                                        }.frame(maxWidth: .infinity, alignment: .leading)
                                    }
                                }.textSelection(.enabled)
                                Button("Edit in Draft") { model.editPreviewPart(part) }.buttonStyle(.link).controlSize(.small)
                            }
                        }
                    }.font(.system(size: 17)).frame(maxWidth: 760, alignment: .leading).padding(28)
                        .frame(maxWidth: .infinity, alignment: .center)
                }.background(Color(nsColor: .textBackgroundColor))
            } else if let error { ContentUnavailableView("Couldn’t open preview", systemImage: "doc", description: Text(error)) }
            else { ProgressView() }
        }
        .task { do { draft = try model.shortDraft() } catch { self.error = error.localizedDescription } }
        .alert("Preview", isPresented: Binding(get: { model.message != nil }, set: { if !$0 { model.message = nil } })) {
            Button("OK") { model.message = nil }
        } message: { Text(model.message ?? "") }
    }
}

private struct ArticleText: View {
    let lines: [(body: String, range: NSRange)]
    let edit: (NSRange) -> Void

    init(markdown: String, edit: @escaping (NSRange) -> Void) {
        let source = markdown as NSString
        var lines: [(String, NSRange)] = []
        var start = 0
        while start < source.length {
            var end = 0, contentsEnd = 0
            source.getLineStart(nil, end: &end, contentsEnd: &contentsEnd, for: NSRange(location: start, length: 0))
            let range = NSRange(location: start, length: contentsEnd - start)
            lines.append((source.substring(with: range), range))
            start = end
        }
        self.lines = lines
        self.edit = edit
    }
    var body: some View {
        VStack(alignment: .leading, spacing: 3) {
            ForEach(lines, id: \.range.location) { line, range in
                let hashes = line.prefix(while: { $0 == "#" }).count
                let heading = (1...6).contains(hashes) && line.dropFirst(hashes).first == " "
                let bullet = ["- ", "* ", "+ "].contains(String(line.prefix(2)))
                let quote = line.hasPrefix("> ")
                let body = heading ? String(line.dropFirst(hashes + 1)) : bullet ? "• " + line.dropFirst(2) : quote ? String(line.dropFirst(2)) : line
                let rendered = try? AttributedString(markdown: body, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace))
                Text(rendered ?? AttributedString(body))
                    .font(heading ? (hashes == 1 ? .title.bold() : .title2.bold()) : nil)
                    .padding(.leading, quote ? 16 : 0)
                    .contextMenu { Button("Edit This Paragraph") { edit(range) } }
            }
        }.frame(maxWidth: .infinity, alignment: .leading)
    }
}
