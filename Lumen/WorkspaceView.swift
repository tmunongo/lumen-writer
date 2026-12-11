import SwiftUI
import AppKit

enum Naming: Identifiable {
    case chapter, sheet, split, rename(UUID, String)
    var id: String { String(describing: self) }
    var label: String {
        switch self {
        case .chapter: "New Chapter"
        case .sheet: "New Sheet"
        case .split: "Split at Caret"
        case .rename: "Rename"
        }
    }
}

struct WorkspaceView: View {
    @StateObject private var model: Workspace
    init(model: Workspace? = nil) { _model = StateObject(wrappedValue: model ?? Workspace()) }
    @SceneStorage("manuscriptBookmark") private var bookmark: Data?
    @State private var visibility = NavigationSplitViewVisibility.all
    @State private var savedVisibility = NavigationSplitViewVisibility.all
    @AppStorage("showMarkdown") private var showMarkup = false
    @AppStorage("writingSize") private var size = 19.0
    @AppStorage("writingColumns") private var columns = 68.0
    @State private var restored = false

    var body: some View {
        Group {
            if model.book != nil { manuscript }
            else {
                VStack(spacing: 20) {
                    Image(nsImage: NSApplication.shared.applicationIconImage)
                        .resizable().frame(width: 100, height: 100).accessibilityHidden(true)
                    Text("Lumen").font(.system(size: 42, weight: .medium, design: .serif))
                    HStack {
                        Button("Open Manuscript…") { model.chooseProject(new: false) }
                        Button("New Manuscript…") { model.chooseProject(new: true) }.keyboardShortcut(.defaultAction)
                    }
                }.frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .task(id: model.files?.root) {
            guard model.files != nil else { return }
            while !Task.isCancelled {
                do { try await Task.sleep(for: .seconds(5)) } catch { return }
                let waiting = model.cloudStatus == "Waiting for download"
                model.updateTransferStatus()
                if !model.editable && (waiting || model.cloudStatus == "Waiting for download") { model.attempt { try model.refresh() } }
            }
        }
        .background(WindowLifetime(model: model).frame(width: 0, height: 0))
        .focusedSceneValue(\.manuscript, model.outlining || model.finding ? nil : model)
        .onAppear { if !restored { restored = true; if model.book == nil { model.restore(bookmark) } } }
        .onChange(of: model.book?.id) { _, _ in bookmark = model.bookmark() }
        .onDisappear { model.attempt { try model.flush() }; model.rememberPosition() }
        .alert("Manuscript", isPresented: Binding(get: { !model.outlining && model.message != nil }, set: { if !$0 { model.message = nil } })) {
            if model.message?.localizedCaseInsensitiveContains("recovery") == true {
                Button("Open Recovery Folder") { model.openRecovery(); model.message = nil }
            }
            Button("OK") { model.message = nil }
        } message: { Text(model.message ?? "") }
        .sheet(isPresented: $model.finding, onDismiss: model.editor.focus) {
            ManuscriptSearchView(model: model)
        }
        .sheet(isPresented: $model.outlining, onDismiss: model.editor.focus) {
            let window = model.editor.view?.window?.contentLayoutRect.size ?? CGSize(width: 960, height: 680)
            OutlineView(model: model)
                .frame(width: min(850, max(520, window.width - 44)), height: min(720, max(340, window.height - 52)))
        }
        .sheet(isPresented: $model.reading, onDismiss: model.finishReadThrough) {
            let window = model.editor.view?.window?.contentLayoutRect.size ?? CGSize(width: 960, height: 680)
            ReadingView(model: model)
                .frame(width: min(980, max(600, window.width - 44)), height: min(740, max(360, window.height - 52)))
        }
        .sheet(item: $model.commentForm, onDismiss: model.editor.focus) { draft in
            DraftCommentForm(model: model, draft: draft)
        }
        .sheet(item: $model.naming) { action in
            NameForm(action: action) { title in
                model.attempt {
                    switch action {
                    case .chapter: try model.add(chapter: true, title: title)
                    case .sheet: try model.add(chapter: false, title: title)
                    case .split: try model.split(title: title)
                    case .rename(let id, _): try model.rename(id, title: title)
                    }
                }
            }
        }
    }

    private var manuscript: some View {
        NavigationSplitView(columnVisibility: $visibility) {
            sidebar.navigationSplitViewColumnWidth(min: 180, ideal: 225, max: 315)
        } detail: {
            HSplitView {
                writingPane.frame(minWidth: 240, maxWidth: .infinity, maxHeight: .infinity)
                    .background(Color(nsColor: .textBackgroundColor))
                if model.inspector && !model.focus {
                    Group {
                        if model.revising { RevisionMargin(model: model) }
                        else { ResearchMargin(model: model) }
                    }.frame(minWidth: 234, idealWidth: 285, maxWidth: 305, maxHeight: .infinity)
                        .background(Color(nsColor: .windowBackgroundColor))
                }
            }
            .background(Color(nsColor: .windowBackgroundColor))
        }
        .navigationTitle(model.book?.title ?? "Lumen")
        .navigationSubtitle(model.focus ? "" : model.chapter?.title ?? "")
        .onChange(of: model.focus) { _, flag in
            if flag { savedVisibility = visibility; visibility = .detailOnly } else { visibility = savedVisibility }
        }
        .toolbar {
            if !model.focus {
                Menu("Format", systemImage: "textformat") {
                    WritingFormatItems(model: model, requireEditorFocus: false)
                }.help("Format the selected text or paragraph")
                Menu("Comments", systemImage: "text.bubble") {
                    Button("Add Comment to Selection…") { model.addDraftComment() }
                        .disabled(!model.hasPassageSelection || !model.editable)
                    if !model.sheetComments.isEmpty {
                        Section("On This Sheet") {
                            ForEach(model.sheetComments) { note in
                                Button(String(note.comment.prefix(64))) { model.showDraftComment(note) }
                            }
                        }
                    }
                    let others = model.revisionNotes.filter { (model.commentLocations[$0.id] ?? $0.anchor.sheetID) != model.selected }
                    if !others.isEmpty {
                        Menu("Other Sheets") {
                            ForEach(others) { note in
                                Button(String(note.comment.prefix(64))) { model.showDraftComment(note) }
                            }
                        }
                    }
                }.help("Comment on a selection or revisit a saved comment")
                Button("Read Through", systemImage: "book.pages") { model.openReadThrough() }.help("Read the full manuscript and leave revision notes")
                Button("Chapter Research", systemImage: "sidebar.right") { model.showInspector(revision: false) }
                    .help("Show chapter notes and sources")
                Menu("Manuscript Actions", systemImage: "ellipsis.circle") {
                    Button("New Chapter…") { model.naming = .chapter }
                    Button("New Sheet…") { model.naming = .sheet }
                    Button("Revise Sheet") { model.showInspector(revision: true) }
                    Button("Split at Caret…") { model.naming = .split }
                    Button("Import Markdown…") { model.importDrafts() }
                    Divider()
                    Button("Increase Type Size") { size = min(34, size + 1) }
                    Button("Decrease Type Size") { size = max(13, size - 1) }
                    Button("Widen Column") { columns = min(92, columns + 4) }
                    Button("Narrow Column") { columns = max(48, columns - 4) }
                }
            }
            Button(model.focus ? "Leave Focus" : "Focus", systemImage: "viewfinder") { model.toggleFocus() }
            .help(model.focus ? "Leave Focus" : "Focus on Writing")
        }
    }

    @ViewBuilder private var writingPane: some View {
        if let sheet = model.sheet {
            VStack(spacing: 0) {
                if let note = model.editingNote, !model.focus {
                    HStack(alignment: .firstTextBaseline) {
                        Image(systemName: "note.text").accessibilityHidden(true)
                        Text(note.comment).lineLimit(3).help(note.comment)
                        Spacer()
                        Button("Edit…") { model.editComment(note) }
                        Button("Resolve") { model.attempt { try model.resolveNote(note.id) } }
                        Button("Hide Note", systemImage: "xmark") { model.editingNote = nil }
                            .labelStyle(.iconOnly)
                    }.controlSize(.small).padding(10)
                    Divider()
                }
                ManuscriptEditor(identity: sheet.id.uuidString, text: model.text, position: model.caret,
                                 size: size, columns: columns, showMarkup: showMarkup, editable: model.editable, handle: model.editor,
                                 sheet: sheet, comments: model.sheetComments.filter { $0.anchor.backingID == sheet.file || model.commentLocations[$0.id] == sheet.id },
                                 addComment: model.addDraftComment,
                                 showComment: model.showDraftComment, openSource: model.revealSource,
                                 change: model.edit, selection: model.draftSelectionChanged)
                if !model.focus {
                    HStack {
                        Text(model.dirty ? "Saving…" : model.cloudStatus)
                        Spacer()
                        HStack(spacing: 4) {
                            Text("This sheet ·")
                            countLabel(model.editable ? model.wordCount : nil)
                        }.accessibilityElement(children: .combine)
                    }.font(.caption).foregroundStyle(.secondary).padding(.horizontal, 20).padding(.bottom, 10)
                }
            }
        }
    }

    private var sidebar: some View {
        VStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 5) {
                Text(model.book?.title ?? "")
                    .font(.title3.weight(.semibold)).lineLimit(2).accessibilityAddTraits(.isHeader)
                Label {
                    countLabel(model.manuscriptWordCount).font(.callout.weight(.medium)).monospacedDigit()
                } icon: {
                    Image(systemName: "text.alignleft").font(.caption).foregroundStyle(.secondary)
                }
                .accessibilityLabel("Manuscript word count")
                .accessibilityValue(countLabel(model.manuscriptWordCount))
                .help("Total words across all manuscript sheets. An exact total requires all sheets to be available.")
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 16).padding(.vertical, 14)
            Divider().padding(.horizontal, 12)
            Button { model.openOutline() } label: {
                Label("Manuscript Outline", systemImage: "list.bullet.indent").frame(maxWidth: .infinity, alignment: .leading)
            }.buttonStyle(.borderless).padding(.horizontal, 14).padding(.top, 12)
                .help("Plan chapters and sheets").accessibilityIdentifier("show-manuscript-outline")
            TextField("Search manuscript", text: $model.search)
                .textFieldStyle(.roundedBorder).padding([.horizontal, .top], 10)
                .onChange(of: model.search) { _, _ in model.runSearch() }
            List {
                if model.search.isEmpty {
                    ForEach(model.book?.chapters ?? []) { chapter in
                        SidebarRow(title: chapter.title, isChapter: true, active: model.chapter?.id == chapter.id && chapter.sheets.count == 1) {
                            model.select(chapter.sheets[0].id)
                        }
                        .modifier(RowActions(model: model, id: chapter.id, title: chapter.title, naming: $model.naming))
                        if chapter.sheets.count > 1 {
                            ForEach(chapter.sheets) { item in
                                SidebarRow(title: item.title, isChapter: false, active: item.id == model.selected) { model.select(item.id) }
                                .padding(.leading, 12)
                                .modifier(RowActions(model: model, id: item.id, title: item.title, naming: $model.naming))
                            }
                        }
                    }
                } else {
                    if model.hits.isEmpty && !model.searching { Text("No matches").foregroundStyle(.secondary) }
                    ForEach(model.hits) { hit in
                        Button {
                            model.openSearchHit(hit, query: model.search)
                        } label: {
                            VStack(alignment: .leading, spacing: 3) {
                                Text(hit.title)
                                if !hit.snippet.isEmpty { Text(hit.snippet).lineLimit(2).font(.caption).foregroundStyle(.secondary) }
                            }
                        }.buttonStyle(.plain)
                    }
                }
            }.listStyle(.sidebar)
            HStack {
                Button("Add Chapter", systemImage: "plus") { model.naming = .chapter }
                Spacer()
            }.buttonStyle(.borderless).padding(12)
        }
    }

    private func countLabel(_ count: Int?) -> Text {
        guard let count else { return Text("— words") }
        return count == 1 ? Text("1 word") : Text("\(count.formatted()) words")
    }
}

private struct SidebarRow: View {
    @Environment(\.colorScheme) private var appearance
    let title: String
    let isChapter: Bool
    let active: Bool
    let perform: () -> Void
    var body: some View {
        Button(action: perform) {
            Label {
                Text(title)
            } icon: {
                Image(systemName: isChapter ? "book.closed" : "doc.text")
                    .foregroundStyle(active ? (appearance == .dark ? Color.white : Color.black) : Color.secondary)
            }
                .fontWeight(isChapter ? .medium : .regular)
                .foregroundStyle(active && appearance == .dark ? Color.white : Color.primary)
                .frame(maxWidth: .infinity, alignment: .leading).padding(.vertical, 5).padding(.horizontal, 6)
                .background(active ? Color.accentColor.opacity(0.16) : .clear, in: RoundedRectangle(cornerRadius: 5))
                .contentShape(Rectangle())
        }.buttonStyle(.plain).accessibilityAddTraits(active ? .isSelected : [])
    }
}

struct ManuscriptReorder: ViewModifier {
    let model: Workspace
    let id: UUID

    func body(content: Content) -> some View {
        content.contentShape(Rectangle()).draggable(id.uuidString)
            .dropDestination(for: String.self) { values, _ in
                guard let value = values.first, let source = UUID(uuidString: value) else { return false }
                return model.drop(source, onto: id)
            }
    }
}

private struct RowActions: ViewModifier {
    let model: Workspace
    let id: UUID
    let title: String
    @Binding var naming: Naming?
    func body(content: Content) -> some View {
        content.modifier(ManuscriptReorder(model: model, id: id))
            .contextMenu {
                Button("Rename…") { naming = .rename(id, title) }
                Button("Move Up") { model.attempt { try model.reorder(id, by: -1) } }
                Button("Move Down") { model.attempt { try model.reorder(id, by: 1) } }
            }
    }
}

private struct NameForm: View {
    let action: Naming
    let save: (String) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var title = ""
    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text(action.label).font(.headline)
            TextField("Title", text: $title)
            HStack {
                Spacer()
                Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
                Button("Save") { save(title.trimmingCharacters(in: .whitespacesAndNewlines)); dismiss() }
                    .keyboardShortcut(.defaultAction).disabled(title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
        }.padding(22).frame(width: 340)
        .onAppear { if case .rename(_, let name) = action { title = name } }
    }
}
