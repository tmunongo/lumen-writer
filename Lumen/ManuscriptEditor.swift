import AppKit
import SwiftUI

@MainActor
final class EditorHandle: ObservableObject {
    weak var view: NSTextView?

    func focus() { view?.window?.makeFirstResponder(view) }

    func select(_ range: NSRange) {
        guard let view, NSMaxRange(range) <= (view.string as NSString).length else { return }
        focus()
        view.setSelectedRange(range)
        view.scrollRangeToVisible(range)
    }

    func insert(_ value: String) {
        guard let view else { return }
        focus()
        view.insertText(value, replacementRange: view.selectedRange())
    }
}

private final class WritingTextView: NSTextView {
    var columnWidth: CGFloat = 650 { didSet { updateInsets() } }

    var addComment: (() -> Void)?
    var commentAtClick: (() -> Void)?
    var findComment: ((Int) -> RevisionNote?)?
    var showComment: ((RevisionNote) -> Void)?

    override func menu(for event: NSEvent) -> NSMenu? {
        guard let menu = super.menu(for: event) else { return nil }
        let index = characterIndexForInsertion(at: convert(event.locationInWindow, from: nil))
        let item = NSMenuItem(title: "Add Comment…", action: #selector(composeComment), keyEquivalent: "")
        item.target = self
        if selectedRange().length > 0 && isEditable { menu.insertItem(item, at: 0) }
        if let note = findComment?(index) {
            commentAtClick = { [weak self] in self?.showComment?(note) }
            let show = NSMenuItem(title: "Show Comment", action: #selector(openComment), keyEquivalent: "")
            show.target = self
            menu.insertItem(show, at: 0)
        }
        return menu
    }

    @objc private func composeComment() { addComment?() }
    @objc private func openComment() { commentAtClick?() }

    override func writeSelection(to board: NSPasteboard, type: NSPasteboard.PasteboardType) -> Bool {
        guard type == .string else { return super.writeSelection(to: board, type: type) }
        let ranges = selectedRanges.map(\.rangeValue).filter { $0.length > 0 }
        guard !ranges.isEmpty else { return false }
        let raw = string as NSString
        return board.setString(ranges.map { raw.substring(with: $0) }.joined(separator: "\n"), forType: .string)
    }

    override func setFrameSize(_ newSize: NSSize) {
        super.setFrameSize(newSize)
        updateInsets()
    }

    private func updateInsets() {
        let inset = NSSize(width: max(24, (bounds.width - columnWidth) / 2), height: 38)
        if textContainerInset != inset { textContainerInset = inset }
    }
}

struct ManuscriptEditor: NSViewRepresentable {
    let identity: String
    let text: String
    let position: NSRange
    let size: CGFloat
    let columns: Double
    let editable: Bool
    let handle: EditorHandle
    let sheet: Sheet
    let comments: [RevisionNote]
    let addComment: () -> Void
    let showComment: (RevisionNote) -> Void
    let openSource: (UUID) -> Void
    let change: (String) -> Void
    let selection: (NSRange) -> Void

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeNSView(context: Context) -> NSScrollView {
        let scroll = NSScrollView()
        scroll.hasVerticalScroller = true
        scroll.autohidesScrollers = true
        scroll.drawsBackground = false
        let editor = WritingTextView(usingTextLayoutManager: true)
        editor.identifier = NSUserInterfaceItemIdentifier("manuscript")
        editor.setAccessibilityLabel("Manuscript text")
        editor.isRichText = false
        editor.isAutomaticTextReplacementEnabled = true
        editor.allowsUndo = true
        editor.usesFindBar = true
        editor.linkTextAttributes = [.foregroundColor: NSColor.linkColor]
        editor.drawsBackground = false
        editor.isVerticallyResizable = true
        editor.isHorizontallyResizable = false
        editor.maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        editor.autoresizingMask = [.width]
        editor.textContainer?.widthTracksTextView = true
        context.coordinator.view = editor
        editor.delegate = context.coordinator
        editor.findComment = { [weak coordinator = context.coordinator] index in
            coordinator?.marks.first { NSLocationInRange(index, $0.range) }?.note
        }
        scroll.documentView = editor
        handle.view = editor
        return scroll
    }

    func updateNSView(_ scroll: NSScrollView, context: Context) {
        guard let editor = scroll.documentView as? WritingTextView else { return }
        let coordinator = context.coordinator
        let newNotes = coordinator.parent.comments != comments
        coordinator.parent = self
        editor.addComment = addComment
        editor.showComment = showComment
        coordinator.updating = true
        defer { coordinator.updating = false }
        editor.isEditable = editable
        editor.columnWidth = CGFloat(columns) * size * 0.51
        let newDocument = coordinator.document != identity
        let newSize = coordinator.size != size
        coordinator.size = size
        if newDocument || (!editor.hasMarkedText() && editor.string != text) {
            let oldSelection = newDocument ? position : editor.selectedRange()
            editor.breakUndoCoalescing()
            editor.string = text
            editor.undoManager?.removeAllActions(withTarget: editor)
            // Each document has independent undo history, including after an external reload.
            coordinator.undo.removeAllActions()
            coordinator.document = identity
            let length = (text as NSString).length
            let start = min(oldSelection.location, length)
            let range = NSRange(location: start, length: min(oldSelection.length, length - start))
            editor.setSelectedRange(range)
            coordinator.updateMarks(in: editor)
            coordinator.styleAll(editor)
            editor.scrollRangeToVisible(range)
            if newDocument {
                DispatchQueue.main.async { [weak editor] in
                    guard let editor else { return }
                    editor.window?.makeFirstResponder(editor)
                }
            }
        } else if newNotes {
            coordinator.updateMarks(in: editor)
            coordinator.styleAll(editor)
        } else if newSize { coordinator.styleAll(editor) }
    }

    final class Coordinator: NSObject, NSTextViewDelegate {
        var parent: ManuscriptEditor
        var document = ""
        var size: CGFloat = 18
        var updating = false
        var pendingEdit: NSRange?
        var marks: [(note: RevisionNote, range: NSRange)] = []
        private var markupTask: Task<Void, Never>?

        func updateMarks(in editor: NSTextView) {
            markupTask?.cancel()
            let sheet = parent.sheet
            marks = parent.comments.compactMap { note in
                guard note.anchor.backingID == sheet.file,
                      let match = try? note.anchor.locate(in: [sheet], read: { _ in editor.string }) else { return nil }
                return (note, match.range)
            }
        }

        private func scheduleMarks(in editor: NSTextView) {
            guard !parent.comments.isEmpty else { return }
            markupTask?.cancel()
            markupTask = Task { @MainActor [weak self, weak editor] in
                do { try await Task.sleep(for: .milliseconds(220)) } catch { return }
                guard let self, let editor, !editor.hasMarkedText() else { return }
                let previous = marks.map(\.range)
                updateMarks(in: editor)
                restyle(editor, ranges: previous + marks.map(\.range))
            }
        }
        let undo = UndoManager()

        weak var view: NSTextView?
        init(_ parent: ManuscriptEditor) {
            self.parent = parent
            super.init()
            for name in [Notification.Name.NSUndoManagerDidUndoChange, Notification.Name.NSUndoManagerDidRedoChange] {
                NotificationCenter.default.addObserver(self, selector: #selector(historyChanged), name: name, object: undo)
            }
        }

        @objc private func historyChanged() {
            guard !updating, let view else { return }
            // TextKit can complete undo without calling textDidChange. Publish before SwiftUI redraws.
            parent.change(view.string)
            updateMarks(in: view)
            styleAll(view)
        }
        func undoManager(for view: NSTextView) -> UndoManager? { undo }

        func textView(_ textView: NSTextView, clickedOnLink link: Any, at charIndex: Int) -> Bool {
            guard let url = link as? URL, url.scheme == "lumen-source", let id = UUID(uuidString: url.lastPathComponent) else { return false }
            textView.setSelectedRange(NSRange(location: charIndex, length: 0))
            parent.openSource(id)
            return true
        }

        func textView(_ textView: NSTextView, shouldChangeTextIn affectedCharRange: NSRange, replacementString: String?) -> Bool {
            let length = replacementString?.utf16.count ?? 0
            if !marks.isEmpty, affectedCharRange.location != NSNotFound {
                marks = marks.compactMap { mark in
                    if NSMaxRange(mark.range) <= affectedCharRange.location { return mark }
                    if mark.range.location >= NSMaxRange(affectedCharRange) {
                        return (mark.note, NSRange(location: mark.range.location + length - affectedCharRange.length, length: mark.range.length))
                    }
                    textView.textStorage?.removeAttribute(.backgroundColor, range: mark.range)
                    textView.textStorage?.removeAttribute(.toolTip, range: mark.range)
                    return nil
                }
            }
            pendingEdit = NSRange(location: affectedCharRange.location, length: length)
            return true
        }

        func textDidChange(_ notification: Notification) {
            guard !updating, let editor = notification.object as? NSTextView else { return }
            parent.change(editor.string)
            guard !editor.hasMarkedText() else { return }
            restyle(editor, ranges: [pendingEdit, editor.selectedRange()].compactMap { $0 })
            pendingEdit = nil
            scheduleMarks(in: editor)
        }

        func textViewDidChangeSelection(_ notification: Notification) {
            guard !updating, let editor = notification.object as? NSTextView else { return }
            let selected = editor.selectedRange()
            parent.selection(selected)
            guard !editor.hasMarkedText() else { return }
            let previous = (notification.userInfo?["NSOldSelectedCharacterRange"] as? NSValue)?.rangeValue
            restyle(editor, ranges: [previous, selected].compactMap { $0 })
        }

        func styleAll(_ editor: NSTextView) {
            restyle(editor, ranges: [NSRange(location: 0, length: (editor.string as NSString).length)])
        }

        private func restyle(_ editor: NSTextView, ranges: [NSRange]) {
            guard let storage = editor.textStorage, !editor.hasMarkedText() else { return }
            let string = storage.string as NSString
            let paragraph = NSMutableParagraphStyle()
            paragraph.lineSpacing = size * 0.32
            let base: [NSAttributedString.Key: Any] = [
                .font: NSFont.systemFont(ofSize: size), .foregroundColor: NSColor.labelColor,
                .paragraphStyle: paragraph
            ]
            let selected = editor.selectedRange()
            storage.beginEditing()
            for candidate in ranges where candidate.location <= string.length {
                let valid = NSRange(location: candidate.location, length: min(candidate.length, string.length - candidate.location))
                let range = string.paragraphRange(for: valid)
                guard range.length > 0 else { continue }
                storage.setAttributes(base, range: range)
                MarkdownStyle.apply(to: storage, range: range, selection: selected, size: size)
                for mark in marks {
                    let span = NSIntersectionRange(range, mark.range)
                    if span.length > 0 {
                        storage.addAttributes([.backgroundColor: NSColor.systemYellow.withAlphaComponent(0.24),
                                               .toolTip: mark.note.comment], range: span)
                    }
                }
            }
            storage.endEditing()
            editor.typingAttributes = base
        }
    }
}

enum MarkdownStyle {
    private static let patterns: [(NSRegularExpression, String)] = [
        (#"(?m)^(#{1,6} )([^\n]+)"#, "heading"), (#"(?m)^(> )([^\n]+)"#, "quote"),
        (#"(\*\*)([^*\n]+)(\*\*)"#, "bold"), (#"(?<!\*)(\*)([^*\n]+)(\*)(?!\*)"#, "italic"),
        (#"(\[)([^\]\n]+)(\]\([^)\n]+\))"#, "link")
    ].map { (try! NSRegularExpression(pattern: $0.0), $0.1) }

    static func apply(to storage: NSTextStorage, range: NSRange, selection: NSRange, size: CGFloat, readingFace: NSFont? = nil) {
        let fonts = NSFontManager.shared
        for (regex, kind) in patterns {
            for match in regex.matches(in: storage.string, range: range) {
                let body = match.range(at: 2)
                switch kind {
                case "heading":
                    let level = match.range(at: 1).length - 1
                    let heading = readingFace.map { fonts.convert(fonts.convert($0, toHaveTrait: .boldFontMask), toSize: size + CGFloat(max(0, 5 - level))) }
                        ?? NSFont.systemFont(ofSize: size + CGFloat(max(2, 12 - level * 2)), weight: .semibold)
                    storage.addAttribute(.font, value: heading, range: body)
                case "bold": storage.addAttribute(.font, value: readingFace.map { fonts.convert($0, toHaveTrait: .boldFontMask) } ?? NSFont.boldSystemFont(ofSize: size), range: body)
                case "italic": storage.addAttribute(.font, value: fonts.convert(readingFace ?? .systemFont(ofSize: size), toHaveTrait: .italicFontMask), range: body)
                case "quote": storage.addAttribute(.foregroundColor, value: NSColor.secondaryLabelColor, range: body)
                default: storage.addAttribute(.underlineStyle, value: NSUnderlineStyle.single.rawValue, range: body)
                }
                let active = selection.location <= NSMaxRange(match.range) && NSMaxRange(selection) >= match.range.location
                for index in [1, 3] where index < match.numberOfRanges {
                    let mark = match.range(at: index)
                    storage.addAttribute(.foregroundColor, value: active ? NSColor.secondaryLabelColor : NSColor.clear, range: mark)
                    if !active { storage.addAttribute(.font, value: NSFont.systemFont(ofSize: 0.1), range: mark) }
                }
            }
        }
        for match in Source.markerPattern.matches(in: storage.string, range: range) {
            let id = (storage.string as NSString).substring(with: match.range(at: 2))
            if let url = URL(string: "lumen-source://excerpt/" + id) {
                storage.addAttributes([.link: url, .foregroundColor: NSColor.linkColor, .font: NSFont.systemFont(ofSize: size * 0.78)], range: match.range)
            }
            if !(match.range.location...NSMaxRange(match.range)).contains(selection.location) {
                let number = match.range(at: 1)
                let label = number.location == NSNotFound ? NSRange(location: match.range.location + 2, length: 3) : number
                let prefix = NSRange(location: match.range.location, length: label.location - match.range.location)
                let suffix = NSRange(location: NSMaxRange(label), length: NSMaxRange(match.range) - NSMaxRange(label))
                for part in [prefix, suffix] {
                    storage.addAttributes([.foregroundColor: NSColor.clear, .font: NSFont.systemFont(ofSize: 0.1), .underlineStyle: 0], range: part)
                }
                storage.addAttributes([.baselineOffset: size * 0.28, .font: NSFont.systemFont(ofSize: size * 0.68, weight: .medium)], range: label)
            }
        }
    }
}
