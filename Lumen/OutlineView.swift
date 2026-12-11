import SwiftUI

struct OutlineView: View {
    @ObservedObject var model: Workspace
    @State private var collapsed: Set<UUID> = []
    @State private var form: OutlineForm?
    @State private var failure: String?

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 14) {
                Label("Manuscript Outline", systemImage: "list.bullet.indent").font(.headline)
                Spacer()
                Button("Add Chapter…", systemImage: "plus") { present(.addChapter, context: model.book?.title ?? "") }
                Button("Done") { model.outlining = false }.keyboardShortcut(.cancelAction)
            }.padding(.horizontal, 20).padding(.vertical, 12)
            Divider()
            if let book = model.book {
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 0) {
                        Text(book.title).font(.system(size: 30, weight: .medium, design: .serif))
                            .accessibilityAddTraits(.isHeader)
                        synopsis(.manuscript, title: book.title).padding(.top, 6).padding(.bottom, 22)
                        ForEach(Array(book.chapters.enumerated()), id: \.element.id) { index, chapter in
                            Divider()
                            chapterRow(chapter, index: index, count: book.chapters.count)
                            if !collapsed.contains(chapter.id) {
                                VStack(alignment: .leading, spacing: 14) {
                                    ForEach(Array(chapter.sheets.enumerated()), id: \.element.id) { position, sheet in
                                        sheetRow(sheet, position: position, chapter: chapter)
                                    }
                                }
                                .padding(.leading, 14)
                                .overlay(alignment: .leading) { Rectangle().fill(.quaternary).frame(width: 1) }
                                .padding(.leading, 28).padding(.bottom, 20)
                            }
                        }
                    }.padding(.horizontal, 32).padding(.vertical, 24)
                        .frame(maxWidth: 800, alignment: .leading).frame(maxWidth: .infinity)
                }.background(Color(nsColor: .textBackgroundColor))
            }
        }
        .background(Color(nsColor: .windowBackgroundColor))
        .sheet(item: $form) { item in OutlineFieldEditor(item: item) { try save($0, item: item) } }
        .alert("Manuscript Outline", isPresented: Binding(get: { form == nil && (failure != nil || model.message != nil) }, set: { if !$0 { failure = nil; model.message = nil } })) {
            Button("OK") { failure = nil; model.message = nil }
        } message: { Text(failure ?? model.message ?? "") }
    }

    private func chapterRow(_ chapter: Chapter, index: Int, count: Int) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Button {
                    if !collapsed.insert(chapter.id).inserted { collapsed.remove(chapter.id) }
                } label: {
                    Image(systemName: collapsed.contains(chapter.id) ? "chevron.right" : "chevron.down")
                        .font(.caption.weight(.semibold)).frame(width: 12)
                }
                .buttonStyle(.borderless)
                .accessibilityLabel((collapsed.contains(chapter.id) ? "Expand " : "Collapse ") + chapter.title)
                Text("\(index + 1).").font(.body.monospacedDigit()).foregroundStyle(.secondary)
                Button(chapter.title) { open(chapter) }
                    .buttonStyle(.plain).font(.system(.title3, design: .serif).weight(.semibold))
                    .help("Open chapter in draft")
                Spacer(minLength: 8)
                Button { present(.addSheet(chapter.id), context: chapter.title) } label: {
                    Image(systemName: "plus")
                }.buttonStyle(.borderless).help("Add sheet to " + chapter.title).accessibilityLabel("Add sheet to " + chapter.title)
                actions(chapter.id, title: chapter.title, index: index, count: count) { open(chapter) }
            }
            synopsis(.chapter(chapter.id), title: chapter.title).padding(.leading, 28)
        }
        .padding(.vertical, 14)
        .modifier(ManuscriptReorder(model: model, id: chapter.id))
    }

    private func sheetRow(_ sheet: Sheet, position: Int, chapter: Chapter) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                LibraryIconView(icon: sheet.icon, fallback: "doc.text").equatable().foregroundStyle(.secondary)
                Button(sheet.title) { model.openDraftFromOutline(sheet.id) }
                    .buttonStyle(.plain).font(.body.weight(.medium)).help("Open sheet in draft")
                    .accessibilityIdentifier("outline-draft-" + sheet.id.uuidString)
                Spacer()
                if let goal = sheet.writingGoal { SheetGoalDot(goal: goal, count: model.goalCount(for: sheet)) }
                actions(sheet.id, title: sheet.title, index: position, count: chapter.sheets.count, chapter: chapter.id) {
                    model.openDraftFromOutline(sheet.id)
                }
            }
            synopsis(.sheet(sheet.id), title: sheet.title).padding(.leading, 21)
        }
        .modifier(ManuscriptReorder(model: model, id: sheet.id))
    }

    private func open(_ chapter: Chapter) {
        if let sheet = chapter.sheets.first(where: { $0.id == model.selected }) ?? chapter.sheets.first {
            model.openDraftFromOutline(sheet.id)
        }
    }

    private func synopsis(_ target: OutlineTarget, title: String) -> some View {
        let text = model.synopsis(for: target)
        let field = target == .manuscript ? "premise" : "synopsis"
        return Button {
            present(.synopsis(target), context: title, value: text)
        } label: {
            Text(text.isEmpty ? "Add \(field)…" : text)
                .font(text.isEmpty ? .callout : .body)
                .foregroundStyle(text.isEmpty ? .secondary : .primary)
                .multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
        }
        .buttonStyle(.plain).help("Edit \(field) for \(title)")
        .accessibilityLabel("\(title), \(field)").accessibilityValue(text)
        .accessibilityIdentifier("outline-edit-" + target.key)
    }

    private func actions(_ id: UUID, title: String, index: Int, count: Int, chapter: UUID? = nil, open: @escaping () -> Void) -> some View {
        Menu {
            Button("Open in Draft", action: open)
            Button("Rename…") { present(.rename(id), context: title, value: title) }
            Divider()
            Button("Move Up") { move(id, by: -1) }.disabled(index == 0)
            Button("Move Down") { move(id, by: 1) }.disabled(index + 1 == count)
            if let chapter, let book = model.book, book.chapters.count > 1 {
                Menu("Move to Chapter") {
                    ForEach(book.chapters.filter { $0.id != chapter }) { destination in
                        Button(destination.title) {
                            model.attempt { try model.moveSheet(id, from: chapter, to: destination.id) }
                        }
                    }
                }
            }
        } label: { Image(systemName: "ellipsis.circle") }
        .menuStyle(.borderlessButton).fixedSize().accessibilityLabel("Actions for " + title)
    }

    private func move(_ id: UUID, by offset: Int) {
        do { try model.reorder(id, by: offset) } catch { failure = error.localizedDescription }
    }

    private func present(_ action: OutlineForm.Action, context: String, value: String = "") {
        guard let book = model.book else { return }
        form = OutlineForm(project: book.id, action: action, context: context, original: value)
    }

    private func save(_ value: String, item: OutlineForm) throws {
        guard model.book?.id == item.project else { throw ManuscriptError.invalid }
        switch item.action {
        case .synopsis(let target):
            try model.saveSynopsis(value, for: target, replacing: item.original, project: item.project)
        case .rename(let id):
            guard let book = model.book, (OutlineTarget.chapter(id).title(in: book) ?? OutlineTarget.sheet(id).title(in: book)) == item.original else {
                throw CheckInput("This title changed elsewhere. Reopen it to see the latest version.")
            }
            try model.rename(id, title: value)
        case .addChapter:
            try model.add(chapter: true, title: value, selectNew: false)
        case .addSheet(let parent):
            try model.add(chapter: false, title: value, to: parent, selectNew: false)
            collapsed.remove(parent)
        }
        form = nil
    }
}

private struct OutlineForm: Identifiable {
    enum Action { case synopsis(OutlineTarget), rename(UUID), addChapter, addSheet(UUID) }
    let id = UUID()
    let project: UUID
    let action: Action
    let context: String
    let original: String

    var label: String {
        switch action {
        case .synopsis(.manuscript): "Manuscript Premise"
        case .synopsis: "Synopsis"
        case .rename: "Rename"
        case .addChapter: "New Chapter"
        case .addSheet: "New Sheet"
        }
    }
    var multiline: Bool {
        if case .synopsis = action { return true }
        return false
    }
}

private struct OutlineFieldEditor: View {
    let item: OutlineForm
    let save: (String) throws -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var text: String
    @State private var error: String?
    @FocusState private var focused: Bool

    init(item: OutlineForm, save: @escaping (String) throws -> Void) {
        self.item = item
        self.save = save
        _text = State(initialValue: item.original)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(item.label).font(.headline)
            Text(item.context).foregroundStyle(.secondary)
            if item.multiline {
                TextEditor(text: $text).font(.body).frame(height: 100)
                    .overlay { RoundedRectangle(cornerRadius: 4).strokeBorder(.quaternary) }
                    .accessibilityLabel(item.label).focused($focused)
            } else {
                TextField("Title", text: $text).focused($focused)
            }
            if let error { Text(error).font(.callout).foregroundStyle(.secondary).textSelection(.enabled) }
            HStack {
                Spacer()
                Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
                Button("Save") {
                    do { try save(text.trimmingCharacters(in: .whitespacesAndNewlines)) }
                    catch { self.error = error.localizedDescription }
                }
                .keyboardShortcut(.return, modifiers: item.multiline ? .command : [])
                .accessibilityIdentifier("outline-save")
                .disabled(!item.multiline && text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
        }.padding(20).frame(width: 380).onAppear { focused = true }
    }
}
