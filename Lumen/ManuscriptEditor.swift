import AppKit
import SwiftUI

@MainActor
final class EditorHandle: ObservableObject {
    weak var view: NSTextView?
    @Published var emphasis: Set<WritingFormat> = []

    func focus() { view?.window?.makeFirstResponder(view) }

    func select(_ range: NSRange) {
        guard let view, NSMaxRange(range) <= (view.string as NSString).length else { return }
        focus()
        view.setSelectedRange(range)
        view.scrollRangeToVisible(range)
    }

    func format(_ format: WritingFormat) {
        guard let editor = view as? WritingTextView, editor.isEditable else { return }
        focus()
        editor.applyFormat(format)
    }

    func insert(_ value: String) {
        guard let view else { return }
        focus()
        view.insertText(value, replacementRange: view.selectedRange())
    }
}

struct ManuscriptEditor: NSViewRepresentable {
    let identity: String
    let accessibilityLabel: String
    let text: String
    let position: NSRange
    let size: CGFloat
    let columns: Double
    let showMarkup: Bool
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
        editor.updateEmphasis = { [weak handle] active in
            if handle?.emphasis != active { handle?.emphasis = active }
        }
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
        let modeChanged = editor.showMarkup != showMarkup
        editor.showMarkup = showMarkup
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
            editor.setAccessibilityLabel(accessibilityLabel)
            editor.resetTypingFormat()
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
            DispatchQueue.main.async { [weak editor] in editor?.reportEmphasis() }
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
        } else if newSize || modeChanged { coordinator.styleAll(editor) }
    }

    final class Coordinator: NSObject, NSTextViewDelegate {
        var parent: ManuscriptEditor
        var document = ""
        var size: CGFloat = 18
        var updating = false
        var pendingEdit: NSRange?
        var marks: [(note: RevisionNote, range: NSRange)] = []
        private var markupTask: Task<Void, Never>?

        func updateMarks(in editor: NSTextView, afterTyping: Bool = false) {
            markupTask?.cancel()
            if !afterTyping { marks = [] }
            let notes = parent.comments
            guard !notes.isEmpty else { return }
            let sheet = parent.sheet, text = editor.string
            markupTask = Task { @MainActor [weak self, weak editor] in
                if afterTyping {
                    do { try await Task.sleep(for: .milliseconds(220)) } catch { return }
                }
                let worker = Task.detached(priority: .utility) {
                    notes.compactMap { note -> (note: RevisionNote, range: NSRange)? in
                        guard !Task.isCancelled, let match = try? note.anchor.locate(in: [sheet], read: { _ in text }) else { return nil }
                        return (note, match.range)
                    }
                }
                let result = await withTaskCancellationHandler { await worker.value } onCancel: { worker.cancel() }
                guard !Task.isCancelled, let self, let editor, !editor.hasMarkedText(), editor.string == text else { return }
                let previous = marks.map(\.range)
                marks = result
                restyle(editor, ranges: previous + result.map(\.range))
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
            (view as? WritingTextView)?.resetTypingFormat()
            updateMarks(in: view)
            styleAll(view)
            (view as? WritingTextView)?.reportEmphasis()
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
            updateMarks(in: editor, afterTyping: true)
            (editor as? WritingTextView)?.reportEmphasis()
        }

        func textViewDidChangeSelection(_ notification: Notification) {
            guard !updating, let editor = notification.object as? NSTextView else { return }
            let selected = editor.selectedRange()
            (editor as? WritingTextView)?.selectionMoved()
            (editor as? WritingTextView)?.reportEmphasis()
            parent.selection(selected)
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
            storage.beginEditing()
            for candidate in ranges where candidate.location <= string.length {
                let valid = NSRange(location: candidate.location, length: min(candidate.length, string.length - candidate.location))
                let range = string.paragraphRange(for: valid)
                guard range.length > 0 else { continue }
                storage.setAttributes(base, range: range)
                MarkdownStyle.apply(to: storage, range: range, size: size, showMarkup: parent.showMarkup)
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
    static let hidden = NSAttributedString.Key("LumenHiddenSyntax")
    private static let patterns: [(NSRegularExpression, String)] = [
        (#"(?m)^(#{1,6} )([^\n]*)"#, "heading"), (#"(?m)^(> )([^\n]*)"#, "quote"),
        (#"(\[)([^\]\n]+)(\]\([^)\n]+\))"#, "link")
    ].map { (try! NSRegularExpression(pattern: $0.0), $0.1) }
        + [(WritingFormat.boldPattern, "bold")] + WritingFormat.italicPatterns.map { ($0, "italic") }

    static func apply(to storage: NSTextStorage, range: NSRange, size: CGFloat, showMarkup: Bool = false, readingFace: NSFont? = nil) {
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
                case "bold", "italic":
                    storage.enumerateAttribute(.font, in: body) { value, span, _ in
                        let font = value as? NSFont ?? readingFace ?? .systemFont(ofSize: size)
                        storage.addAttribute(.font, value: fonts.convert(font, toHaveTrait: kind == "bold" ? .boldFontMask : .italicFontMask), range: span)
                    }
                case "quote":
                    storage.addAttribute(.foregroundColor, value: NSColor.secondaryLabelColor, range: body)
                    let style = (storage.attribute(.paragraphStyle, at: match.range.location, effectiveRange: nil) as? NSParagraphStyle)?.mutableCopy() as? NSMutableParagraphStyle ?? NSMutableParagraphStyle()
                    style.firstLineHeadIndent = size; style.headIndent = size
                    storage.addAttribute(.paragraphStyle, value: style, range: match.range)
                default: storage.addAttribute(.underlineStyle, value: NSUnderlineStyle.single.rawValue, range: body)
                }
                for index in [1, 3] where index < match.numberOfRanges {
                    let mark = match.range(at: index)
                    storage.addAttribute(.foregroundColor, value: showMarkup ? NSColor.secondaryLabelColor : NSColor.clear, range: mark)
                    if !showMarkup { storage.addAttributes([hidden: true, .font: NSFont.systemFont(ofSize: 0.1)], range: mark) }
                }
            }
        }
        for match in Source.markerPattern.matches(in: storage.string, range: range) {
            let id = (storage.string as NSString).substring(with: match.range(at: 2))
            if let url = URL(string: "lumen-source://excerpt/" + id) {
                storage.addAttributes([.link: url, .foregroundColor: NSColor.linkColor, .font: NSFont.systemFont(ofSize: size * 0.78)], range: match.range)
            }
            if !showMarkup {
                let number = match.range(at: 1)
                let label = number.location == NSNotFound ? NSRange(location: match.range.location + 2, length: 3) : number
                let prefix = NSRange(location: match.range.location, length: label.location - match.range.location)
                let suffix = NSRange(location: NSMaxRange(label), length: NSMaxRange(match.range) - NSMaxRange(label))
                for part in [prefix, suffix] {
                    storage.addAttributes([hidden: true, .foregroundColor: NSColor.clear, .font: NSFont.systemFont(ofSize: 0.1), .underlineStyle: 0], range: part)
                }
                storage.addAttributes([.baselineOffset: size * 0.28, .font: NSFont.systemFont(ofSize: size * 0.68, weight: .medium)], range: label)
            }
        }
    }
}
