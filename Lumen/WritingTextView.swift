import AppKit

final class WritingTextView: NSTextView {
    var columnWidth: CGFloat = 650 { didSet { updateInsets() } }

    var showMarkup = false
    var updateEmphasis: ((Set<WritingFormat>) -> Void)?
    private var pendingFormats: Set<WritingFormat> = []
    private var pendingPosition: Int?
    private var composingInput = false

    func resetTypingFormat() {
        pendingFormats.removeAll()
        pendingPosition = nil
    }

    func selectionMoved() {
        guard !composingInput, !hasMarkedText(), let pendingPosition else { return }
        if selectedRange() != NSRange(location: pendingPosition, length: 0) { resetTypingFormat() }
    }

    func reportEmphasis() {
        guard !hasMarkedText() else { return }
        let selected = selectedRange()
        let raw = string as NSString
        guard selected.location != NSNotFound, selected.location <= raw.length else { return }
        let line = raw.lineRange(for: NSRange(location: selected.location, length: 0))
        var active = Set<WritingFormat>()
        if NSMaxRange(selected) <= NSMaxRange(line) {
            for format in [WritingFormat.bold, .italic] where format.runs(in: string, range: line).contains(where: {
                let body = $0.range(at: 2)
                return body.location <= selected.location && NSMaxRange(body) >= NSMaxRange(selected)
            }) { active.insert(format) }
        }
        updateEmphasis?(active.symmetricDifference(pendingFormats))
    }

    func applyFormat(_ format: WritingFormat) {
        guard isEditable, !hasMarkedText() else { return }
        defer { reportEmphasis() }
        var selection = selectedRange()
        if format.isInline, !showMarkup {
            let line = (string as NSString).lineRange(for: selection)
            for token in Source.markerPattern.matches(in: string, range: line) {
                if selection.length == 0, NSLocationInRange(selection.location, token.range), selection.location > token.range.location {
                    selection.location = NSMaxRange(token.range)
                    setSelectedRange(selection)
                } else if NSIntersectionRange(selection, token.range).length > 0 { selection = NSUnionRange(selection, token.range) }
            }
        }
        if format.isInline && selection.length == 0 {
            let line = (string as NSString).lineRange(for: selection)
            if let run = format.runs(in: string, range: line).first(where: {
                let body = $0.range(at: 2)
                return [body.location, NSMaxRange(body), $0.range.location, NSMaxRange($0.range)].contains(selection.location)
            }) {
                let body = run.range(at: 2)
                let target: Int
                switch selection.location {
                case body.location: target = run.range.location
                case NSMaxRange(body): target = NSMaxRange(run.range)
                case run.range.location: target = body.location
                default: target = NSMaxRange(body)
                }
                setSelectedRange(NSRange(location: target, length: 0))
                return
            }
            pendingPosition = selection.location
            if !pendingFormats.insert(format).inserted { pendingFormats.remove(format) }
        } else if let edit = format.edit(string, selection: selection) {
            replace(edit, name: format.rawValue)
        }
    }

    private func replace(_ edit: WritingFormat.Edit, name: String) {
        resetTypingFormat()
        breakUndoCoalescing()
        // AppKit can keep the implicit event group open across typing and a menu command.
        // Close that group so a single Undo affects only this formatting operation.
        let history = undoManager
        if let history, history.groupsByEvent, history.groupingLevel == 1 {
            history.endUndoGrouping()
            history.beginUndoGrouping()
        }
        super.insertText(edit.replacement, replacementRange: edit.range)
        setSelectedRange(edit.selection)
        breakUndoCoalescing()
        history?.setActionName(name)
    }

    override func setMarkedText(_ value: Any, selectedRange: NSRange, replacementRange: NSRange) {
        composingInput = true
        super.setMarkedText(value, selectedRange: selectedRange, replacementRange: replacementRange)
        composingInput = false
    }

    override func insertText(_ value: Any, replacementRange proposed: NSRange) {
        let insertion = proposed.location != NSNotFound ? proposed : hasMarkedText() ? markedRange() : selectedRange()
        let typed = (value as? NSAttributedString)?.string ?? (value as? String)
        guard !pendingFormats.isEmpty, pendingPosition == insertion.location, let typed, !typed.isEmpty else {
            super.insertText(value, replacementRange: proposed)
            return
        }
        if typed.trimmingCharacters(in: .whitespaces).isEmpty {
            let formats = pendingFormats
            super.insertText(value, replacementRange: proposed)
            pendingFormats = formats
            pendingPosition = selectedRange().location
            reportEmphasis()
            return
        }
        let raw = string as NSString
        let line = raw.lineRange(for: insertion)
        let local = NSRange(location: insertion.location - line.location, length: insertion.length)
        var result = (raw.substring(with: line) as NSString).replacingCharacters(in: local, with: typed)
        var selected = NSRange(location: local.location, length: typed.utf16.count)
        for format in [WritingFormat.bold, .italic] where pendingFormats.contains(format) {
            if let edit = format.edit(result, selection: selected) {
                result = (result as NSString).replacingCharacters(in: edit.range, with: edit.replacement)
                selected = edit.selection
            }
        }
        replace(.init(range: line, replacement: result, selection: NSRange(location: line.location + NSMaxRange(selected), length: 0)), name: "Typing")
    }

    override func insertNewline(_ sender: Any?) {
        guard !showMarkup, !hasMarkedText(), selectedRange().length == 0 else { super.insertNewline(sender); return }
        let raw = string as NSString
        let line = raw.lineRange(for: selectedRange())
        let before = raw.substring(with: NSRange(location: line.location, length: selectedRange().location - line.location))
        let bullet = ["- ", "* ", "+ "].first { before.hasPrefix($0) } ?? ""
        if !bullet.isEmpty && raw.substring(with: line).dropFirst(2).trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            insertText("", replacementRange: NSRange(location: line.location, length: 2))
            return
        }
        var point = selectedRange().location
        let runs = [WritingFormat.bold, .italic].flatMap { $0.runs(in: string, range: line) }
            .sorted { $0.range.length < $1.range.length }
        for run in runs {
            let body = run.range(at: 2)
            if point == NSMaxRange(body) { point = NSMaxRange(run.range) }
            else if point == body.location { point = run.range.location }
        }
        let crossing = runs.filter { $0.range(at: 2).location < point && point < NSMaxRange($0.range(at: 2)) }
        let closing = crossing.map { raw.substring(with: $0.range(at: 3)) }.joined()
        let opening = crossing.reversed().map { raw.substring(with: $0.range(at: 1)) }.joined()
        if bullet.isEmpty && crossing.isEmpty && point == selectedRange().location { super.insertNewline(sender) }
        else { insertText(closing + "\n" + bullet + opening, replacementRange: NSRange(location: point, length: 0)) }
    }

    private func hiddenRange(at index: Int) -> NSRange? {
        guard !showMarkup, !hasMarkedText(), let storage = textStorage, index >= 0, index < storage.length else { return nil }
        guard storage.attribute(MarkdownStyle.hidden, at: index, effectiveRange: nil) != nil else { return nil }
        var range = NSRange()
        guard storage.attribute(MarkdownStyle.hidden, at: index, longestEffectiveRange: &range,
                                in: NSRange(location: 0, length: storage.length)) != nil else { return nil }
        return range
    }

    override func moveRight(_ sender: Any?) {
        let caret = selectedRange()
        if caret.length == 0, let hidden = hiddenRange(at: caret.location) {
            setSelectedRange(NSRange(location: NSMaxRange(hidden), length: 0))
            if NSMaxRange(hidden) == string.utf16.count { return }
        }
        super.moveRight(sender)
    }

    override func moveLeft(_ sender: Any?) {
        let caret = selectedRange()
        if caret.length == 0, let hidden = hiddenRange(at: caret.location - 1) {
            setSelectedRange(NSRange(location: hidden.location, length: 0))
            if hidden.location == 0 { return }
        }
        super.moveLeft(sender)
    }

    // Expand a deletion to paired delimiters when its last visible character is removed.
    private func deleteStyledSelection(_ selection: NSRange) -> Bool {
        guard !showMarkup, !hasMarkedText(), selection.length > 0 else { return false }
        let line = (string as NSString).lineRange(for: selection)
        var span = selection
        for token in Source.markerPattern.matches(in: string, range: line) where NSIntersectionRange(span, token.range).length > 0 {
            span = NSUnionRange(span, token.range)
        }
        let runs = [WritingFormat.bold, .italic].flatMap { $0.runs(in: string, range: line) }
            .sorted { $0.range.length < $1.range.length }
        for run in runs where NSIntersectionRange(span, run.range(at: 2)) == run.range(at: 2) {
            span = NSUnionRange(span, run.range)
        }
        guard span != selection else { return false }
        insertText("", replacementRange: span)
        return true
    }

    override func deleteForward(_ sender: Any?) {
        let caret = selectedRange()
        if deleteStyledSelection(caret) { return }
        if caret.length == 0, !showMarkup, !hasMarkedText(), caret.location < string.utf16.count,
           deleteStyledSelection(NSRange(location: caret.location, length: 1)) { return }
        if caret.length == 0, let hidden = hiddenRange(at: caret.location) {
            setSelectedRange(NSRange(location: NSMaxRange(hidden), length: 0))
        }
        let position = selectedRange().location
        if caret.length == 0, position < (string as NSString).length,
           deleteStyledSelection((string as NSString).rangeOfComposedCharacterSequence(at: position)) { return }
        super.deleteForward(sender)
    }

    override func deleteBackward(_ sender: Any?) {
        let cursor = selectedRange()
        if deleteStyledSelection(cursor) { return }
        if !showMarkup, !hasMarkedText(), cursor.length == 0, cursor.location > 0 {
            let raw = string as NSString
            let line = raw.lineRange(for: cursor)
            let before = raw.substring(with: NSRange(location: line.location, length: cursor.location - line.location))
            if before.range(of: #"^(?:#{1,6}|>|[-*+]) $"#, options: .regularExpression) != nil {
                insertText("", replacementRange: NSRange(location: line.location, length: before.utf16.count))
                return
            }
            if deleteStyledSelection(NSRange(location: cursor.location - 1, length: 1)) { return }
            if let hidden = hiddenRange(at: cursor.location - 1) {
                setSelectedRange(NSRange(location: hidden.location, length: 0))
                if hidden.location == 0 { return }
            }
            let position = selectedRange().location
            if position > 0, deleteStyledSelection(raw.rangeOfComposedCharacterSequence(at: position - 1)) { return }
        }
        super.deleteBackward(sender)
    }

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
