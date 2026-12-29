import AppKit
import SwiftUI
#if !LUMEN_CHECK
@testable import Lumen
#endif

enum NativeEditorChecks {
    @MainActor static func run() throws {
        _ = NSApplication.shared
        let root = FileManager.default.temporaryDirectory.appending(path: "The Working Coast " + UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let model = Workspace()
        try model.openProject(root, create: true, recordRecent: false)
        try model.changeBook { book, _ in book.title = "The Working Coast" }
        try model.rename(model.chapter!.id, title: "Along the seawall")
        var source = Source()
        source.title = "Harbour field notebook"; source.author = "A. Bell"; source.locator = "p. 18"
        source.excerpt = "We read the tide by the stain it leaves on the stone."
        try model.keep(source, takeaway: "Use this observation when describing how the harbour measures time.")
        let prose = "## The mark on the wall\n\nAt low tide the old harbour shows its foundations. The stones below the waterline are pale, almost silver, and the joints between them hold small pockets of clear water.\n\nThe notebook describes a line on the quay" + source.marker(number: 1) + ". It is easy to miss on a first walk. Once you have seen it, the shape of the harbour changes.\n\nI came back the next morning with a ruler and a different question."
        model.edit(prose)
        try model.flush()
        model.inspector = true
        let suite = "LumenEditorChecks-" + UUID().uuidString
        let preferences = UserDefaults(suiteName: suite)!
        defer { preferences.removePersistentDomain(forName: suite) }
        let controller = NSHostingController(rootView: WorkspaceView(model: model).defaultAppStorage(preferences))
        let window = NSWindow(contentViewController: controller)
        window.setContentSize(NSSize(width: 1120, height: 700))
        window.isReleasedWhenClosed = false
        window.orderBack(nil)
        defer { window.orderOut(nil) }
        spin(0.6)
        guard let editor = model.editor.view else { throw CheckFailure("SwiftUI did not mount the native editor") }
        try ManuscriptChecks.expect(editor.textLayoutManager != nil && editor.string == prose, "TextKit 2 editor mounts the saved sheet")
        let formatMenu = NSHostingMenu(rootView: WritingFormatItems(model: model, requireEditorFocus: false))
        formatMenu.update()
        for (name, trait) in [("Bold", NSFontTraitMask.boldFontMask), ("Italic", .italicFontMask)] {
            let title = try ReadThroughChecks.require(formatMenu.item(withTitle: name)?.attributedTitle, "Missing \(name) preview")
            let font = title.attribute(.font, at: 0, effectiveRange: nil) as? NSFont
            try ManuscriptChecks.expect(font.map { NSFontManager.shared.traits(of: $0).contains(trait) } == true,
                                        "The native Format menu renders \(name) in its own style")
        }
        model.search = "foundations"
        model.runSearch()
        let deadline = Date().addingTimeInterval(4)
        while model.hits.isEmpty && Date() < deadline { spin(0.05) }
        try ManuscriptChecks.expect(model.hits.first?.id == model.selected && model.hits.first?.snippet.contains("foundations") == true, "Search locates text in active sheet (query=\(model.search), hits=\(model.hits.count), searching=\(model.searching))")
        model.search = ""
        model.runSearch()
        let marker = source.marker(number: 1)
        let citation = (prose as NSString).range(of: marker)
        try ManuscriptChecks.expect(Source.id(at: citation.location + 2, in: prose) == source.id, "Numbered marker links to source")
        model.editor.select(NSRange(location: citation.location + 2, length: 0))
        model.revealSource(source.id)
        try ManuscriptChecks.expect(model.highlightedSource == source.id && model.inspector, "Citation reveals the exact excerpt")
        model.returnToWriting()
        try ManuscriptChecks.expect(editor.selectedRange().location == citation.location + 2, "Source lookup returns to citation")
        model.showInspector(revision: false)
        try ManuscriptChecks.expect(editor.accessibilityLabel() == "Manuscript text", "Writing area has an accessibility label")
        let board = NSPasteboard.withUniqueName()
        defer { board.releaseGlobally() }
        model.editor.select(NSRange(location: 0, length: 2))
        board.clearContents()
        try ManuscriptChecks.expect(board.setString("test", forType: .string), "Private test pasteboard is writable")
        let wrote = editor.writeSelection(to: board, types: [.string])
        let copied = board.string(forType: .string)
        try ManuscriptChecks.expect(wrote && copied == "##", "Native copy retains Markdown: wrote=\(wrote) copied=\(copied.debugDescription), range=\(editor.selectedRange()), current=\(editor === model.editor.view), prefix=\(editor.string.prefix(10))")
        board.clearContents()
        board.setString("Pasted text", forType: .string)
        try ManuscriptChecks.expect(editor.readSelection(from: board, type: .string), "Native plain-text paste")
        try ManuscriptChecks.expect(model.text.hasPrefix("Pasted text"), "Paste reaches autosave model")
        model.edit(prose); spin(0.12)
        model.editor.select(NSRange(location: 0, length: 0))
        editor.insertText("Draft: ", replacementRange: editor.selectedRange())
        try ManuscriptChecks.expect(model.text.hasPrefix("Draft: "), "Native typing reaches the manuscript")
        editor.breakUndoCoalescing()
        let undo = editor.undoManager
        undo?.undo()
        spin(0.08)
        try ManuscriptChecks.expect(model.text == prose, "One native undo restores the original prose")
        undo?.redo()
        try ManuscriptChecks.expect(model.text.hasPrefix("Draft: "), "Redo updates the manuscript")
        undo?.undo()
        model.editor.select(NSRange(location: 3, length: 0))
        editor.setMarkedText("に", selectedRange: NSRange(location: 1, length: 0), replacementRange: NSRange(location: NSNotFound, length: 0))
        editor.insertText("日本", replacementRange: NSRange(location: NSNotFound, length: 0))
        try ManuscriptChecks.expect(model.text.contains("日本") && !editor.hasMarkedText(), "Marked input commits intact")
        model.edit("🌊 Harbour\nLow tide"); spin(0.12)
        model.editor.select(NSRange(location: 3, length: 7))
        model.editor.format(.heading)
        try ManuscriptChecks.expect(model.text == "# 🌊 Harbour\nLow tide" && editor.selectedRange() == NSRange(location: 5, length: 7), "Heading command preserves the selected Unicode passage")
        let punctuation = editor.textStorage?.attribute(.foregroundColor, at: 0, effectiveRange: nil) as? NSColor
        try ManuscriptChecks.expect(punctuation == NSColor.clear, "Visual writing hides heading syntax even in the active paragraph")
        preferences.set(true, forKey: "showMarkdown"); spin(0.12)
        try ManuscriptChecks.expect((editor.textStorage?.attribute(.foregroundColor, at: 0, effectiveRange: nil) as? NSColor) != .clear, "Show Markdown reveals the stored punctuation")
        preferences.set(false, forKey: "showMarkdown"); spin(0.1)
        model.editor.format(.bold)
        try ManuscriptChecks.expect(model.text == "# 🌊 **Harbour**\nLow tide", "Bold command uses portable markup")
        model.editor.format(.italic)
        try ManuscriptChecks.expect(model.text == "# 🌊 **_Harbour_**\nLow tide", "Bold and italic can be combined")
        let styled = try ReadThroughChecks.require(editor.textStorage?.attribute(.font, at: editor.selectedRange().location, effectiveRange: nil) as? NSFont, "Missing styled type")
        let traits = NSFontManager.shared.traits(of: styled)
        try ManuscriptChecks.expect(traits.contains(.boldFontMask) && traits.contains(.italicFontMask), "Combined emphasis is visible in the editor")
        model.editor.format(.italic)
        model.editor.format(.bold)
        model.editor.format(.body)
        try ManuscriptChecks.expect(model.text == "🌊 Harbour\nLow tide", "Removing styles restores the exact manuscript")
        model.editor.select(NSRange(location: 0, length: model.text.utf16.count))
        model.editor.format(.bullet)
        try ManuscriptChecks.expect(model.text == "- 🌊 Harbour\n- Low tide", "Bulleted List applies across selected paragraphs")
        model.editor.select(NSRange(location: model.text.utf16.count, length: 0))
        editor.insertNewline(nil)
        try ManuscriptChecks.expect(model.text.hasSuffix("\n- "), "Return continues the list")
        editor.insertNewline(nil)
        try ManuscriptChecks.expect(model.text.hasSuffix("tide\n"), "An empty bullet returns to body text")
        model.editor.format(.bold)
        try ManuscriptChecks.expect(model.text.hasSuffix("tide\n"), "Arming emphasis writes no placeholders")
        editor.insertText("Salt", replacementRange: editor.selectedRange())
        editor.insertText("water", replacementRange: editor.selectedRange())
        model.editor.format(.bold)
        editor.insertText(" flows", replacementRange: editor.selectedRange())
        try ManuscriptChecks.expect(model.text.hasSuffix("**Saltwater** flows"), "A writer can type with bold on and off without touching delimiters")
        spin(0.06)
        model.editor.select((model.text as NSString).range(of: "flows"))
        model.editor.format(.italic); spin(0.06)
        editor.undoManager?.undo(); spin(0.08)
        try ManuscriptChecks.expect(model.text.hasSuffix("**Saltwater** flows"), "Formatting undoes in one native action: \(model.text.debugDescription)")
        editor.undoManager?.redo(); spin(0.08)
        try ManuscriptChecks.expect(model.text.hasSuffix("**Saltwater** _flows_"), "Redo restores the formatting")
        try model.flush()
        try ManuscriptChecks.expect(try model.files!.readText(model.sheet!) == model.text, "Visual editing persists to the original Markdown sheet")
        model.edit("**é**"); spin(0.08)
        model.editor.select(NSRange(location: 3, length: 0))
        editor.insertNewline(nil)
        try ManuscriptChecks.expect(model.text == "**é**\n", "Return at the end of emphasis starts a plain paragraph")
        model.editor.select(NSRange(location: 5, length: 0))
        editor.deleteBackward(nil)
        try ManuscriptChecks.expect(model.text == "\n", "Deleting the last styled letter removes its invisible delimiters")
        model.edit(marker + "!"); spin(0.08)
        model.editor.select(NSRange(location: marker.utf16.count, length: 0))
        editor.deleteBackward(nil)
        try ManuscriptChecks.expect(model.text == "!", "Deleting a visible citation removes its complete token")
        model.edit(""); spin(0.08)
        model.editor.select(NSRange(location: 0, length: 0))
        model.editor.format(.italic)
        editor.setMarkedText("に", selectedRange: NSRange(location: 1, length: 0), replacementRange: NSRange(location: NSNotFound, length: 0))
        editor.insertText("日本", replacementRange: NSRange(location: NSNotFound, length: 0))
        try ManuscriptChecks.expect(model.text == "_日本_" && !editor.hasMarkedText(), "Typing with emphasis commits composed input once")


        model.edit(prose); spin(0.12)
        model.editor.select(NSRange(location: 28, length: 0))
        model.toggleFocus(); spin(0.15)
        try ManuscriptChecks.expect(model.focus && model.editor.view?.selectedRange().location == 28, "Focus preserves insertion point")
        model.toggleFocus(); spin(0.15)
        try ManuscriptChecks.expect(model.inspector && model.editor.view?.selectedRange().location == 28, "Focus restores research and caret (inspector=\(model.inspector), previous=\(model.lastInspector), caret=\(model.editor.view?.selectedRange().location ?? -1))")
        let calendar = WritingGoal.calendar
        let due = calendar.date(byAdding: .day, value: 5, to: .now)!
        let goal = WritingGoal(amount: 120, deadline: calendar.dateComponents([.year, .month, .day], from: due))
        let project = try ReadThroughChecks.require(model.book?.id, "Missing manuscript")
        let opening = try ReadThroughChecks.require(model.sheet, "Missing opening sheet")
        let originalWords = prose.split(whereSeparator: \.isWhitespace).count
        try model.setWritingGoal(goal, replacing: nil, project: project)
        try model.setWritingGoal(WritingGoal(amount: originalWords), replacing: nil, project: project, sheet: opening.id)
        try model.setIcon(.symbol("safari"), replacing: nil, project: project, sheet: nil)
        try model.setIcon(.symbol("water.waves"), replacing: nil, project: project, sheet: opening.id)
        model.toggleFocus(); window.setContentSize(NSSize(width: 740, height: 540)); spin(0.12)
        try capture(window, name: "focus-narrow")

        window.appearance = NSAppearance(named: .aqua)
        window.setContentSize(NSSize(width: 1120, height: 700))
        let marked = (prose as NSString).range(of: "The stones below the waterline are pale, almost silver")
        model.editor.select(marked)
        model.addDraftComment()
        let form = try ReadThroughChecks.require(model.commentForm, "Draft selection did not open the comment composer")
        spin(0.25)
        try ManuscriptChecks.expect(window.attachedSheet != nil && form.anchor.quote == (prose as NSString).substring(with: marked), "Draft composer quotes the exact passage")
        try model.saveComment(form, text: "Check this observation.")
        spin(0.35)
        let saved = try ReadThroughChecks.require(model.sheetComments.first, "Draft comment was not saved")
        try ManuscriptChecks.expect(editor.textStorage?.attribute(.backgroundColor, at: marked.location, effectiveRange: nil) != nil, "The draft highlights a commented passage")
        model.editComment(saved)
        let editing = try ReadThroughChecks.require(model.commentForm, "Draft comment cannot be edited")
        try model.saveComment(editing, text: "Check this against the harbour notebook.")
        try ManuscriptChecks.expect(model.sheetComments.count == 1 && model.sheetComments.first?.id == saved.id && model.editingNote?.comment == "Check this against the harbour notebook.", "Editing preserves comment identity")
        model.showDraftComment(model.sheetComments[0])
        spin(0.3)
        try ManuscriptChecks.expect(editor.selectedRange() == marked, "Comments menu reselects the passage")
        model.editor.select(NSRange(location: marked.location, length: 0))
        model.addDraftComment()
        try ManuscriptChecks.expect(model.commentForm == nil, "An empty selection cannot create a comment")
        model.openReadThrough()
        let deadlineForReader = Date().addingTimeInterval(5)
        while readingPaper(in: window.attachedSheet?.contentView) == nil && Date() < deadlineForReader { spin(0.05) }
        guard let readerWindow = window.attachedSheet, let paper = readingPaper(in: readerWindow.contentView) else { throw CheckFailure("Read-through did not mount in the manuscript window") }
        try ManuscriptChecks.expect(!paper.isEditable && paper.string.contains("The mark on the wall"), "Native reading copy is selectable and read-only")
        spin(0.4)
        let badge = paper.subviews.compactMap { $0 as? NSButton }.first { $0.identifier?.rawValue == model.revisionNotes.first?.id.uuidString }
        try ReadThroughChecks.require(badge, "Missing actionable revision note in the reader margin").performClick(nil)
        spin(0.3)
        try capture(readerWindow, name: "read-through")
        try model.jumpToNote(model.revisionNotes[0])
        let deadlineForEditor = Date().addingTimeInterval(3)
        while (window.attachedSheet != nil || model.editor.view?.selectedRange() != marked) && Date() < deadlineForEditor { spin(0.04) }
        try ManuscriptChecks.expect(window.attachedSheet == nil && model.editor.view?.selectedRange() == marked, "Closing read-through selects exact draft passage")
        try model.resolveNote(model.revisionNotes[0].id)

        let currentChapter = try ReadThroughChecks.require(model.chapter, "Missing outline chapter")
        try model.add(chapter: true, title: "The missing tide tables", selectNew: false)
        let nextChapter = try ReadThroughChecks.require(model.book?.chapters.last, "Missing next chapter")
        try model.add(chapter: false, title: "A record in salt", to: currentChapter.id, selectNew: false)
        let selectedBeforeOutline = model.editor.view?.selectedRange()
        model.openOutline(); spin(0.4)
        let outline = try ReadThroughChecks.require(window.attachedSheet, "Outline did not open in the manuscript window")
        try capture(outline, name: "outline-empty")
        try model.saveSynopsis("How do you read a coast that changes twice a day?", for: .manuscript, replacing: "", project: project)
        try model.saveSynopsis("Start with the stain on the seawall and the question it leaves behind.", for: .chapter(currentChapter.id), replacing: "", project: project)
        try model.saveSynopsis("Trace the winter the harbour stopped recording high water.", for: .chapter(nextChapter.id), replacing: "", project: project)
        try model.saveSynopsis("Return to the quay with the field notebook.", for: .sheet(currentChapter.sheets[0].id), replacing: "", project: project)
        spin(0.15)
        try capture(outline, name: "outline")
        model.openDraftFromOutline(currentChapter.sheets[0].id); spin(0.35)
        try ManuscriptChecks.expect(window.attachedSheet == nil && model.editor.view?.selectedRange() == selectedBeforeOutline, "Opening the current draft preserves the selected passage")
        model.openOutline(); spin(0.35)
        try ManuscriptChecks.expect(window.attachedSheet != nil, "Outline reopens from the draft")
        model.openDraftFromOutline(nextChapter.sheets[0].id); spin(0.35)
        try ManuscriptChecks.expect(window.attachedSheet == nil && model.selected == nextChapter.sheets[0].id && model.editor.view?.string == "", "Opening another outline entry lands in its draft")

        let nextGoal = WritingGoal(amount: 6)
        try model.setWritingGoal(nextGoal, replacing: nil, project: project, sheet: nextChapter.sheets[0].id)
        let activeSheet = try ReadThroughChecks.require(model.sheet, "Missing active sheet")
        for (ending, status) in [(" again", GoalStatus.met), (" each spring", .over), ("", .below)] {
            model.edit("The tide returns at dawn." + ending); spin(0.4)
            try ManuscriptChecks.expect(model.goalCount(for: activeSheet).map(nextGoal.status) == status, "Draft edits update the active sheet's goal status")
        }
        spin(0.6)
        try ManuscriptChecks.expect(model.wordCount == 5 && model.manuscriptWordCount == originalWords + 5, "The manuscript count includes each chapter's draft and omits research and synopses")
        let disk = ProjectFiles(root: root)
        let extraID = try ReadThroughChecks.require(model.book?.chapters.flatMap(\.sheets).first { $0.title == "A record in salt" }?.id, "Missing research draft")
        let extraGoal = WritingGoal(amount: 14, unit: .characters)
        try model.setWritingGoal(extraGoal, replacing: nil, project: project, sheet: extraID)
        let extraSheet = try ReadThroughChecks.require(model.book?.chapters.flatMap(\.sheets).first { $0.id == extraID }, "Missing sheet goal")
        let extraURL = disk.sheet(extraSheet)
        try disk.write(Data("Salt and water.".utf8), to: extraURL, replacing: Data())
        try model.refresh([extraURL]); spin(0.35)
        try ManuscriptChecks.expect(model.manuscriptWordCount == originalWords + 8, "A synced edit to an inactive sheet updates the sidebar total")
        try ManuscriptChecks.expect(model.manuscriptCount(in: .paragraphs) == SheetCounts(prose).paragraphs + 2, "Project goals include paragraph counts from active and synced sheets")
        try ManuscriptChecks.expect(model.goalCount(for: extraSheet).map(extraGoal.status) == .over, "A synced edit updates the inactive sheet's character goal")
        let lookupTarget = nextChapter.sheets[0].id
        let lookupOrigin = currentChapter.sheets[0].id
        model.select(lookupOrigin)
        if model.focus { model.toggleFocus() }
        window.appearance = NSAppearance(named: .aqua); spin(0.4)
        try capture(window, name: "workspace-light")
        window.appearance = NSAppearance(named: .darkAqua); spin(0.15)
        try capture(window, name: "workspace-dark")
        window.appearance = NSAppearance(named: .aqua)
        if !model.focus { model.toggleFocus(); spin(0.12) }
        let originRange = NSRange(location: 12, length: 3)
        model.editor.select(originRange)
        model.finding = true; spin(0.35)
        let searchWindow = try ReadThroughChecks.require(window.attachedSheet, "Find in Manuscript opens from Focus")
        let field = try ReadThroughChecks.require(searchWindow.firstResponder as? NSTextView, "Find focuses the query field")
        field.insertText("tide", replacementRange: field.selectedRange())
        spin(0.5)
        try sendKey("\u{F701}", code: 125, to: searchWindow)
        try sendKey("\r", code: 36, to: searchWindow)
        spin(0.35)
        try ManuscriptChecks.expect(model.focus && window.attachedSheet == nil && model.selected == lookupTarget && editor.selectedRange() == NSRange(location: 4, length: 4), "Arrow and Return select a matching passage while staying in Focus")
        try ManuscriptChecks.expect(model.manuscriptWordCount == originalWords + 8, "Opening another sheet keeps the same manuscript total")
        model.returnFromSearch(); spin(0.15)
        try ManuscriptChecks.expect(model.selected == lookupOrigin && editor.selectedRange() == originRange && window.firstResponder === editor, "Back restores the exact draft selection and typing focus")
        model.select(lookupTarget); spin(0.12)

        let long = Array(repeating: "The tide rose at noon.", count: 5_000).joined(separator: "\n")
        model.edit(long); spin(0.35)
        guard let active = model.editor.view else { throw CheckFailure("Long chapter lost its editor") }
        let length = (long as NSString).length
        model.editor.select(NSRange(location: length, length: 0))
        let start = Date()
        active.insertText(" End.", replacementRange: active.selectedRange())
        let elapsed = Date().timeIntervalSince(start)
        try ManuscriptChecks.expect(model.text.hasSuffix(" End."), "Editing a 25,000-word chapter")
        print("Native insert into 25,000 words: \(Int(elapsed * 1000)) ms")
        try model.flush()

        try model.openProject(root.appending(path: "Post"), create: true, kind: .blogPost, recordRecent: false)
        try model.addPrompts("- Start at the quay\n- Describe the ring")
        model.edit("Along the quay.\n\n🌊 A pale line.")
        spin(0.2)
        try ManuscriptChecks.expect(model.editor.view?.accessibilityLabel() == "Article text", "Blog opens in the article editor")
        model.openReadThrough(); spin(0.35)
        try ManuscriptChecks.expect(window.attachedSheet != nil, "Post preview opens in the writing window")
        let paragraph = (model.text as NSString).range(of: "🌊 A pale line.")
        model.editPreviewPart(try model.shortDraft().parts[0], paragraph: paragraph); spin(0.35)
        try ManuscriptChecks.expect(window.attachedSheet == nil && model.editor.view?.selectedRange() == paragraph, "Preview returns to the chosen paragraph")

        try model.openProject(root.appending(path: "Video"), create: true, kind: .youtubeScript, recordRecent: false)
        try model.addPrompts("Opening shot\nNotebook reveal")
        model.edit("See the mark above the ring?")
        try model.updatePart(model.selected!) { part, _ in part.shotNotes = "Cut to the close-up on ‘ring’." }
        let script = try ReadThroughChecks.require(model.book, "Missing script project")
        let beatGoal = WritingGoal(amount: 3, unit: .readingTime)
        try model.setWritingGoal(beatGoal, replacing: nil, project: script.id, sheet: model.selected)
        try model.setWritingGoal(WritingGoal(amount: 30, unit: .readingTime), replacing: nil, project: script.id)
        let beatDeadline = Date().addingTimeInterval(4)
        while model.goalCount(for: model.sheet) != 3 && Date() < beatDeadline { spin(0.05) }
        try ManuscriptChecks.expect(model.goalCount(for: model.sheet) == 3, "A beat's duration tracks only its narration")
        let secondBeat = script.chapters[0].sheets[1]
        model.select(secondBeat.id)
        model.edit("## [Watch the **tide**](https://example.org/tide).")
        let scriptDeadline = Date().addingTimeInterval(4)
        while model.manuscriptCount(in: .readingTime) != 4 && Date() < scriptDeadline { spin(0.05) }
        let estimate = try model.shortDraft().spokenSeconds
        try ManuscriptChecks.expect(estimate == 4 && model.manuscriptCount(in: .readingTime) == estimate,
                                    "The live script goal and rehearsal time agree across rendered beats and private shot notes")
        try capture(window, name: "narration-goal")
        try ManuscriptChecks.expect(model.inspector && model.editor.view?.accessibilityLabel() == "Narration", "Script opens with narration and its shot margin")
        model.openReadThrough(); spin(0.35)
        try ManuscriptChecks.expect(window.attachedSheet != nil, "Script rehearsal opens in the writing window")
        if let rehearsal = window.attachedSheet { try capture(rehearsal, name: "rehearsal-goal") }
        model.reading = false; spin(0.35)
        let visibleWindows = Set(NSApp.windows.filter(\.isVisible).map(ObjectIdentifier.init))
        let projectCount = NSPoint(x: 51, y: window.contentView!.bounds.height - 67)
        for type in [NSEvent.EventType.leftMouseDown, .leftMouseUp] {
            let click = try ReadThroughChecks.require(NSEvent.mouseEvent(with: type, location: projectCount,
                modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                context: nil, eventNumber: 1, clickCount: 1, pressure: 1), "Cannot click the project goal")
            window.sendEvent(click)
        }
        spin(0.4)
        let popover = NSApp.windows.first { $0.isVisible && !visibleWindows.contains(ObjectIdentifier($0)) }
        let targetField = popover?.firstResponder as? NSTextView
        try ManuscriptChecks.expect(targetField?.string == "0:30", "First opening the saved goal restores its duration and selected measure")
        if let popover { try sendKey("\u{1b}", code: 53, to: popover) }
    }

    @MainActor private static func sendKey(_ characters: String, code: UInt16, to window: NSWindow) throws {
        let event = try ReadThroughChecks.require(NSEvent.keyEvent(with: .keyDown, location: .zero,
            modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
            context: nil, characters: characters, charactersIgnoringModifiers: characters, isARepeat: false,
            keyCode: code), "Could not create key event")
        window.sendEvent(event)
    }

    @MainActor private static func readingPaper(in view: NSView?) -> NSTextView? {
        guard let view else { return nil }
        if let text = view as? NSTextView, text.identifier?.rawValue == "read-through-paper" { return text }
        for child in view.subviews {
            if let found = readingPaper(in: child) { return found }
        }
        return nil
    }

    @MainActor private static func spin(_ seconds: TimeInterval) {
        RunLoop.current.run(until: Date().addingTimeInterval(seconds))
    }

    @MainActor private static func capture(_ window: NSWindow, name: String) throws {
        guard let folder = ProcessInfo.processInfo.environment["LUMEN_SCREENSHOTS"], let view = window.contentView else { return }
        window.displayIfNeeded()
        guard let bitmap = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { throw CheckFailure("Cannot render test window") }
        view.cacheDisplay(in: view.bounds, to: bitmap)
        let directory = URL(fileURLWithPath: folder)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        guard let png = bitmap.representation(using: .png, properties: [:]) else { throw CheckFailure("Cannot encode test window") }
        try png.write(to: directory.appending(path: name + ".png"))
    }
}
