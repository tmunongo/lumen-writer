import AppKit
import SwiftUI

struct ReadingView: View {
    @ObservedObject var model: Workspace
    @Environment(\.dismiss) private var dismiss
    @State private var copy: ReadingCopy?
    @State private var failure: String?
    @State private var notice: String?
    @State private var attempt = 0
    @State private var selection = NSRange(location: 0, length: 0)
    @State private var composing: PassageAnchor?
    @State private var comment = ""
    private enum Pane { case notes, sources }
    @State private var pane: Pane?
    @State private var source: Source?
    @State private var selectedNote: UUID?
    @StateObject private var reader = EditorHandle()
    @FocusState private var typingNote: Bool

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 14) {
                Label("Read-through", systemImage: "book.pages")
                    .font(.headline)
                Spacer()
                if let copy, let book = model.book {
                    Menu("Chapters") {
                        ForEach(book.chapters) { chapter in
                            Button(chapter.title) {
                                if let start = copy.chapterStarts[chapter.id] { reader.select(NSRange(location: start, length: 0)) }
                            }
                        }
                    }.fixedSize().disabled(composing != nil)
                    Toggle("Sources", isOn: paneBinding(.sources)).toggleStyle(.button)
                        .help("Review cited and uncited sources by chapter")
                    Toggle("Notes (\(model.revisionNotes.count))", isOn: paneBinding(.notes)).toggleStyle(.button)
                        .help("Show revision notes")
                }
                Button("Done") { dismiss() }.disabled(composing != nil)
                    .keyboardShortcut(.cancelAction)
            }.padding(.horizontal, 18).padding(.vertical, 12)
            Divider()
            if let copy {
                HStack(spacing: 0) {
                    ReadingPaper(copy: copy, notes: model.revisionNotes, handle: reader, didSelect: { selection = $0 }, showNote: { id in
                        selectedNote = id; pane = .notes
                    }) { id in
                        if let item = model.sources.first(where: { $0.id == id }) { source = item }
                        else { notice = "This excerpt is missing from the manuscript." }
                    }
                    if let pane {
                        Divider()
                        Group {
                            if pane == .notes { notesPane }
                            else {
                                ReadingSources(chapters: copy.citations, select: reader.select, show: { source = $0 }) { id, chapter in
                                    do { try model.draftWithSource(id, chapterID: chapter) } catch { notice = error.localizedDescription }
                                }.disabled(composing != nil)
                            }
                        }.frame(width: 230)
                    }
                }
                Divider()
                if let anchor = composing {
                    VStack(alignment: .leading, spacing: 8) {
                        Text(anchor.displayQuote).lineLimit(2).font(.callout).foregroundStyle(.secondary)
                        TextField("What needs to change?", text: $comment, axis: .vertical)
                            .lineLimit(1...4).focused($typingNote).accessibilityLabel("Revision note")
                        HStack {
                            Spacer()
                            Button("Cancel") { composing = nil; reader.focus() }
                            Button("Save Note") {
                                do {
                                    guard let chapter = copy.sections.first(where: { $0.sheet.id == anchor.sheetID })?.chapter else { return }
                                    try model.markPassage(anchor, comment: comment, chapter: chapter.title)
                                    composing = nil; pane = .notes; reader.focus()
                                } catch { notice = error.localizedDescription }
                            }.keyboardShortcut(.return, modifiers: .command)
                            .disabled(comment.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                        }
                    }.padding(14)
                } else {
                    HStack {
                        Text("Select a passage to leave a revision note.").font(.callout).foregroundStyle(.secondary)
                        Spacer()
                        Button("Mark Passage…") {
                            composing = copy.anchor(for: selection)
                            comment = ""
                            typingNote = true
                        }.keyboardShortcut("m", modifiers: [.command, .shift])
                        .disabled(copy.anchor(for: selection) == nil)
                    }.padding(.horizontal, 18).padding(.vertical, 10)
                }
            } else if let failure {
                ContentUnavailableView {
                    Label("Couldn’t open the read-through", systemImage: "book.closed")
                } description: { Text(failure) } actions: { Button("Try Again") { attempt += 1 } }
            } else {
                ProgressView("Preparing manuscript…").frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .frame(minWidth: 600, minHeight: 360)
        .background(Color(nsColor: .windowBackgroundColor))
        .interactiveDismissDisabled(composing != nil)
        .task(id: attempt) { await load() }
        .alert("Read-through", isPresented: Binding(get: { notice != nil }, set: { if !$0 { notice = nil } })) {
            Button("OK") { notice = nil }
        } message: { Text(notice ?? "") }
        .sheet(item: $source) { excerpt in
            VStack(alignment: .leading, spacing: 14) {
                Text(excerpt.title).font(.title2.bold())
                if !excerpt.excerpt.isEmpty { Text(excerpt.excerpt).font(.system(.body, design: .serif)).textSelection(.enabled) }
                Text(excerpt.attribution).foregroundStyle(.secondary).textSelection(.enabled)
                HStack {
                    if let url = excerpt.webURL { Link("Open Original", destination: url) }
                    Spacer()
                    Button("Done") { source = nil }.keyboardShortcut(.defaultAction)
                }
            }.padding(24).frame(width: 400)
        }
    }

    private func paneBinding(_ choice: Pane) -> Binding<Bool> {
        Binding(get: { pane == choice }, set: { pane = $0 ? choice : nil })
    }

    private var notesPane: some View {
        ScrollViewReader { proxy in
            ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                Text("Revision notes").font(.headline)
                if model.revisionNotes.isEmpty { Text("No open notes.").foregroundStyle(.secondary) }
                ForEach(model.revisionNotes) { note in
                    VStack(alignment: .leading, spacing: 6) {
                        let chapter = model.book?.chapters.first { $0.sheets.contains { $0.id == note.anchor.sheetID } }
                        Text(chapter?.title ?? note.originalChapter).font(.caption.weight(.medium)).foregroundStyle(.secondary)
                        Text(note.anchor.displayQuote).font(.system(.callout, design: .serif)).lineLimit(3).textSelection(.enabled)
                        Text(note.comment).textSelection(.enabled)
                        HStack {
                            Button("Revise in Draft") { do { try model.jumpToNote(note) } catch { notice = error.localizedDescription } }
                            Menu {
                                Button("Mark Resolved") { do { try model.resolveNote(note.id) } catch { notice = error.localizedDescription } }
                            } label: { Image(systemName: "ellipsis.circle") }.menuStyle(.borderlessButton).fixedSize().accessibilityLabel("Revision note actions")
                        }.controlSize(.small).disabled(composing != nil)
                    }
                    .padding(.leading, 7)
                    .overlay(alignment: .leading) {
                        if selectedNote == note.id { Capsule().fill(.tint).frame(width: 2) }
                    }
                    .id(note.id)
                    Divider()
                }
            }.padding(14).frame(maxWidth: .infinity, alignment: .leading)
            }
            .onChange(of: selectedNote, initial: true) { _, id in
                if let id { proxy.scrollTo(id, anchor: .center) }
            }
        }.background(Color(nsColor: .windowBackgroundColor))
    }

    private func load() async {
        guard let files = model.files, let project = model.book?.id else { return }
        failure = nil
        let worker = Task.detached(priority: .userInitiated) {
            let (book, _) = try files.load()
            guard book.id == project else { throw ManuscriptError.invalid }
            return try (ReadingCopy(book: book, read: files.readText), files.readRevisionNotes().0)
        }
        do {
            let (snapshot, notes) = try await withTaskCancellationHandler { try await worker.value } onCancel: { worker.cancel() }
            guard !Task.isCancelled, model.book?.id == project else { return }
            copy = snapshot; model.revisionNotes = notes
        } catch { if !Task.isCancelled { failure = error.localizedDescription } }
    }
}

private let revisionMark = NSAttributedString.Key("LumenRevisionMark")

private final class PaperTextView: NSTextView {
    var showNote: ((UUID) -> Void)?
    var marks: [(NSRange, UUID)] = [] { didSet { scheduleMarkers() } }
    private var buttons: [UUID: NSButton] = [:]
    private var clipObserver: NSObjectProtocol?
    private var scheduled = false

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        if let clipObserver { NotificationCenter.default.removeObserver(clipObserver) }
        if let clip = enclosingScrollView?.contentView, window != nil {
            clip.postsBoundsChangedNotifications = true
            clipObserver = NotificationCenter.default.addObserver(forName: NSView.boundsDidChangeNotification, object: clip, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.scheduleMarkers() }
            }
        }
        scheduleMarkers()
    }

    deinit { if let clipObserver { NotificationCenter.default.removeObserver(clipObserver) } }
    override func layout() { super.layout(); scheduleMarkers() }

    private func scheduleMarkers() {
        guard !scheduled else { return }
        scheduled = true
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            self.scheduled = false
            self.placeMarkers()
        }
    }

    private func placeMarkers() {
        guard let window else { return }
        var visibleIDs = Set<UUID>()
        var lastY: CGFloat?
        var viewportOffsets: Range<Int>?
        if let layout = textLayoutManager, let content = layout.textContentManager,
           let viewport = layout.textViewportLayoutController.viewportRange {
            let lower = content.offset(from: content.documentRange.location, to: viewport.location)
            let upper = content.offset(from: content.documentRange.location, to: viewport.endLocation)
            if lower >= 0, upper > lower { viewportOffsets = lower..<upper }
        }
        for (range, id) in marks {
            if let viewportOffsets, !viewportOffsets.contains(range.location) { continue }
            let rect = firstRect(forCharacterRange: NSRange(location: range.location, length: 1), actualRange: nil)
            let line = convert(window.convertFromScreen(rect), from: nil)
            guard !line.isEmpty, visibleRect.intersects(line), lastY.map({ abs($0 - line.midY) > 12 }) ?? true else { continue }
            lastY = line.midY
            visibleIDs.insert(id)
            let button: NSButton
            if let existing = buttons[id] { button = existing }
            else {
                button = NSButton(image: NSImage(systemSymbolName: "note.text", accessibilityDescription: nil)!, target: self, action: #selector(openMarginNote(_:)))
                button.identifier = NSUserInterfaceItemIdentifier(id.uuidString)
                button.isBordered = false
                button.contentTintColor = .systemOrange
                button.toolTip = "Show revision note"
                button.setAccessibilityLabel("Show revision note")
                addSubview(button, positioned: .above, relativeTo: nil)
                buttons[id] = button
            }
            let frame = NSRect(x: textContainerOrigin.x - 23, y: line.midY - 9, width: 18, height: 18)
            if !NSEqualRects(button.frame, frame) { button.frame = frame }
        }
        for id in Set(buttons.keys).subtracting(visibleIDs) { buttons.removeValue(forKey: id)?.removeFromSuperview() }
    }

    @objc private func openMarginNote(_ sender: NSButton) {
        if let value = sender.identifier?.rawValue, let id = UUID(uuidString: value) { showNote?(id) }
    }

    override func mouseDown(with event: NSEvent) {
        let point = convert(event.locationInWindow, from: nil)
        super.mouseDown(with: event)
        guard event.clickCount == 1, selectedRange().length == 0, let storage = textStorage else { return }
        let index = characterIndexForInsertion(at: point)
        guard index < storage.length, storage.attribute(.link, at: index, effectiveRange: nil) == nil,
              let id = storage.attribute(revisionMark, at: index, effectiveRange: nil) as? String,
              let note = UUID(uuidString: id) else { return }
        showNote?(note)
    }

    override func setFrameSize(_ next: NSSize) {
        super.setFrameSize(next)
        let inset = NSSize(width: max(28, (next.width - 565) / 2), height: 30)
        if textContainerInset != inset { textContainerInset = inset }
    }
}

private struct ReadingPaper: NSViewRepresentable {
    let copy: ReadingCopy
    let notes: [RevisionNote]
    let handle: EditorHandle
    let didSelect: (NSRange) -> Void
    let showNote: (UUID) -> Void
    let showSource: (UUID) -> Void

    func makeCoordinator() -> Coordinator { Coordinator(self) }
    func makeNSView(context: Context) -> NSScrollView {
        let scroll = NSScrollView()
        scroll.hasVerticalScroller = true; scroll.autohidesScrollers = true
        let paper = PaperTextView(usingTextLayoutManager: true)
        paper.identifier = NSUserInterfaceItemIdentifier("read-through-paper")
        paper.setAccessibilityLabel("Manuscript read-through")
        paper.isEditable = false; paper.isSelectable = true; paper.usesFindBar = true
        paper.isVerticallyResizable = true; paper.isHorizontallyResizable = false
        paper.maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        paper.autoresizingMask = [.width]; paper.textContainer?.widthTracksTextView = true
        paper.backgroundColor = .textBackgroundColor
        paper.linkTextAttributes = [.foregroundColor: NSColor.linkColor]
        paper.showNote = showNote
        paper.delegate = context.coordinator
        scroll.documentView = paper; handle.view = paper
        return scroll
    }

    func updateNSView(_ scroll: NSScrollView, context: Context) {
        let state = context.coordinator
        state.parent = self
        guard let paper = scroll.documentView as? PaperTextView, let storage = paper.textStorage else { return }
        let newCopy = state.document != copy.id
        guard newCopy || state.notes != notes else { return }
        state.document = copy.id; state.notes = notes
        state.updating = true
        defer { state.updating = false }
        storage.beginEditing()
        if newCopy {
            let paragraph = NSMutableParagraphStyle()
            paragraph.lineSpacing = 4
            let face = NSFont(name: "Georgia", size: 17) ?? NSFont.systemFont(ofSize: 17)
            storage.setAttributedString(NSAttributedString(string: copy.string, attributes: [
                .font: face,
                .paragraphStyle: paragraph, .foregroundColor: NSColor.labelColor
            ]))
            for part in copy.sections where part.bodyRange.length > 0 {
                MarkdownStyle.apply(to: storage, range: part.bodyRange, selection: NSRange(location: NSNotFound, length: 0), size: 17, readingFace: face)
            }
            for heading in copy.headings {
                if heading.level == 0 {
                    storage.addAttributes([.font: NSFont.systemFont(ofSize: 13, weight: .medium),
                                           .foregroundColor: NSColor.secondaryLabelColor], range: heading.range)
                } else {
                    let size: CGFloat = heading.level == 1 ? 30 : 18
                    let name = heading.level == 1 ? "Georgia-Bold" : "Georgia-Italic"
                    storage.addAttribute(.font, value: NSFont(name: name, size: size) ?? NSFont.boldSystemFont(ofSize: size), range: heading.range)
                }
            }
        }
        let whole = NSRange(location: 0, length: storage.length)
        storage.removeAttribute(.backgroundColor, range: whole)
        storage.removeAttribute(revisionMark, range: whole)
        storage.removeAttribute(.toolTip, range: whole)
        var marks: [(NSRange, UUID)] = []
        let sections = Dictionary(uniqueKeysWithValues: copy.sections.map { ($0.sheet.id, $0) })
        let sheets = copy.sections.map(\.sheet)
        for note in notes {
            if let match = try? note.anchor.locate(in: sheets, read: { sections[$0.id]?.text ?? "" }),
               let part = sections[match.sheetID] {
                let range = NSRange(location: part.bodyRange.location + match.range.location, length: match.range.length)
                storage.addAttributes([.backgroundColor: NSColor.systemYellow.withAlphaComponent(0.24),
                                       .toolTip: note.comment, revisionMark: note.id.uuidString], range: range)
                marks.append((range, note.id))
            }
        }
        storage.endEditing()
        paper.marks = marks.sorted { $0.0.location < $1.0.location }
        paper.needsDisplay = true
        if newCopy {
            paper.setSelectedRange(NSRange(location: 0, length: 0))
            DispatchQueue.main.async { [weak paper] in
                guard let paper else { return }
                paper.window?.makeFirstResponder(paper)
                paper.scrollToBeginningOfDocument(nil)
            }
        }
    }

    final class Coordinator: NSObject, NSTextViewDelegate {
        var parent: ReadingPaper
        var document: UUID?
        var notes: [RevisionNote] = []
        var updating = false
        init(_ parent: ReadingPaper) { self.parent = parent }
        func textViewDidChangeSelection(_ notification: Notification) {
            guard !updating, let paper = notification.object as? NSTextView else { return }
            parent.didSelect(paper.selectedRange())
        }
        func textView(_ textView: NSTextView, clickedOnLink link: Any, at charIndex: Int) -> Bool {
            guard let url = link as? URL, url.scheme == "lumen-source", let id = UUID(uuidString: url.lastPathComponent) else { return false }
            parent.showSource(id)
            return true
        }
    }
}
