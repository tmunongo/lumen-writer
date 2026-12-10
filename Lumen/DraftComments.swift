import SwiftUI

struct DraftComment: Identifiable {
    let id = UUID()
    let project: UUID
    let anchor: PassageAnchor
    let chapter: String
    var existing: RevisionNote?
    var notice: String?
}

extension Workspace {
    func draftSelectionChanged(_ range: NSRange) {
        caret = range
        let selected = range.length > 0 && Range(range, in: text).map { !text[$0].allSatisfy(\.isWhitespace) } == true
        if hasPassageSelection != selected { hasPassageSelection = selected }
    }

    var sheetComments: [RevisionNote] {
        revisionNotes.filter { (commentLocations[$0.id] ?? $0.anchor.sheetID) == selected }
    }

    // A split replaces backing files. Confirm the destination across sheets before highlighting either half.
    func indexMovedComments() {
        commentIndexTask?.cancel()
        guard let book, let files else { return }
        let sheets = book.chapters.flatMap(\.sheets)
        let moved = revisionNotes.filter { note in
            sheets.first { $0.id == note.anchor.sheetID }?.file != note.anchor.backingID
        }
        guard !moved.isEmpty else {
            if !commentLocations.isEmpty { commentLocations = [:] }
            return
        }
        commentIndexTask = Task { [weak self] in
            let worker = Task.detached(priority: .utility) { () -> [UUID: UUID] in
                var locations: [UUID: UUID] = [:], cache: [UUID: String] = [:]
                for note in moved {
                    if Task.isCancelled { break }
                    let match = try? note.anchor.locate(in: sheets) { sheet in
                        if let text = cache[sheet.id] { return text }
                        let text = try files.readText(sheet)
                        cache[sheet.id] = text
                        return text
                    }
                    locations[note.id] = match?.sheetID
                }
                return locations
            }
            let locations = await withTaskCancellationHandler { await worker.value } onCancel: { worker.cancel() }
            if !Task.isCancelled, self?.commentLocations != locations { self?.commentLocations = locations }
        }
    }

    func addDraftComment() {
        guard editable, !reading, commentForm == nil, naming == nil,
              let project = book?.id, let sheet, let chapter,
              let view = editor.view, view.string == text,
              let anchor = PassageAnchor(sheetID: sheet.id, backingID: sheet.file, text: text, range: view.selectedRange())
        else { return }
        commentForm = DraftComment(project: project, anchor: anchor, chapter: chapter.title)
    }

    func editComment(_ note: RevisionNote, notice: String? = nil) {
        guard let project = book?.id else { return }
        commentForm = DraftComment(project: project, anchor: note.anchor, chapter: note.originalChapter,
                                   existing: note, notice: notice)
    }

    func showDraftComment(_ note: RevisionNote) {
        do { try jumpToNote(note) }
        catch { editComment(note, notice: error.localizedDescription) }
    }

    func saveComment(_ draft: DraftComment, text: String) throws {
        guard draft.project == book?.id, let files else { throw ManuscriptError.invalid }
        let comment = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !comment.isEmpty else { throw CheckInput("Write a comment before saving.") }
        if let original = draft.existing {
            revisionNotes = try files.updateRevisionNotes { notes in
                guard let index = notes.firstIndex(where: { $0.id == original.id }), notes[index] == original else {
                    throw CheckInput("This comment was changed or resolved elsewhere. Copy your edits before reopening it.")
                }
                notes[index].comment = comment
            }
            if editingNote?.id == original.id { editingNote = revisionNotes.first { $0.id == original.id } }
        } else {
            try flush()
            editingNote = try markPassage(draft.anchor, comment: comment, chapter: draft.chapter)
        }
        commentForm = nil
    }
}

struct DraftCommentCommand: View {
    @ObservedObject var model: Workspace
    var body: some View {
        Button("Add Comment to Selection…") {
            guard let editor = model.editor.view, editor.window?.firstResponder === editor else { return }
            model.addDraftComment()
        }
        .keyboardShortcut("m", modifiers: [.command, .shift])
        .disabled(!model.hasPassageSelection || !model.editable || model.reading || model.commentForm != nil || model.naming != nil)
    }
}

struct DraftCommentForm: View {
    @ObservedObject var model: Workspace
    let draft: DraftComment
    @State private var comment: String
    @State private var notice: String?
    @FocusState private var typing: Bool

    init(model: Workspace, draft: DraftComment) {
        self.model = model
        self.draft = draft
        _comment = State(initialValue: draft.existing?.comment ?? "")
        _notice = State(initialValue: draft.notice)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(draft.existing == nil ? "Add Comment" : "Edit Comment").font(.headline)
            Text(draft.anchor.displayQuote).font(.system(.body, design: .serif)).lineLimit(4)
                .padding(.leading, 10).overlay(alignment: .leading) { Capsule().fill(.orange).frame(width: 2) }
            TextField("Your comment", text: $comment, axis: .vertical)
                .lineLimit(3...8).textFieldStyle(.roundedBorder).focused($typing)
            if let notice { Text(notice).font(.callout).foregroundStyle(.secondary).textSelection(.enabled) }
            HStack {
                if let note = draft.existing {
                    Button("Resolve") {
                        do { try model.resolveNote(note.id); model.commentForm = nil }
                        catch { notice = error.localizedDescription }
                    }
                }
                Spacer()
                Button("Cancel") { model.commentForm = nil }.keyboardShortcut(.cancelAction)
                Button("Save Comment") {
                    do { try model.saveComment(draft, text: comment) }
                    catch { notice = error.localizedDescription }
                }.keyboardShortcut(.return, modifiers: .command)
                 .disabled(comment.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
        }.padding(20).frame(width: 390)
            .onAppear { typing = true }
    }
}
