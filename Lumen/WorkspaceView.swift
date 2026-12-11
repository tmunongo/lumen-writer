import SwiftUI
import AppKit

enum Naming: Identifiable {
    case chapter, sheet, split, rename(UUID, String)
    case prompts(ProjectKind), projectTitle(UUID, String), shots(UUID, String)
    var id: String { String(describing: self) }
    var label: String {
        switch self {
        case .chapter: "New Chapter"
        case .sheet: "New Sheet"
        case .split: "Split at Caret"
        case .rename: "Rename"
        case .prompts(let kind): kind.addPromptsLabel
        case .projectTitle: "Edit Project Title"
        case .shots: "Shot Notes"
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
                        Button("Open Project…") { model.chooseProject(new: false) }
                        Button("New Project…") { model.chooseProject(new: true) }.keyboardShortcut(.defaultAction)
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
        .focusedSceneValue(\.projectKind, model.book?.kind)
        .onAppear { if !restored { restored = true; if model.book == nil { model.restore(bookmark) } } }
        .onChange(of: model.book?.id) { _, _ in bookmark = model.bookmark() }
        .onDisappear { model.attempt { try model.flush() }; model.rememberPosition() }
        .alert("Lumen", isPresented: Binding(get: { !model.outlining && !(model.reading && model.kind != .book) && model.message != nil }, set: { if !$0 { model.message = nil } })) {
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
            Group {
                if model.kind == .book { ReadingView(model: model) }
                else { ShortPreview(model: model) }
            }.frame(width: min(980, max(600, window.width - 44)), height: min(740, max(360, window.height - 52)))
        }
        .sheet(item: $model.commentForm, onDismiss: model.editor.focus) { draft in
            DraftCommentForm(model: model, draft: draft)
        }
        .sheet(item: $model.naming, onDismiss: model.editor.focus) { action in
            NameForm(action: action) { title in
                switch action {
                case .chapter: try model.add(chapter: true, title: title)
                case .sheet: try model.add(chapter: false, title: title)
                case .split: try model.split(title: title)
                case .rename(let id, _): try model.rename(id, title: title)
                case .prompts: try model.addPrompts(title)
                case .projectTitle(let id, let original):
                    try model.changeBook { book, _ in
                        guard book.id == id, book.title == original else {
                            throw CheckInput("The project title changed elsewhere. Reopen it to see the current title.")
                        }
                        book.title = title
                    }
                case .shots(let id, let original):
                    try model.updatePart(id) { part, _ in
                        guard part.shotNotes ?? "" == original else {
                            throw CheckInput("These shot notes changed elsewhere. Copy your edits and reopen the notes.")
                        }
                        part.shotNotes = title.isEmpty ? nil : title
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
                        else if model.kind == .youtubeScript, let sheet = model.sheet { ShotMargin(model: model, sheet: sheet) }
                        else { ResearchMargin(model: model) }
                    }.frame(minWidth: 234, idealWidth: 285, maxWidth: 305, maxHeight: .infinity)
                        .background(Color(nsColor: .windowBackgroundColor))
                }
            }
            .background(Color(nsColor: .windowBackgroundColor))
        }
        .navigationTitle(model.book?.title ?? "Lumen")
        .navigationSubtitle(model.focus ? "" : model.kind == .book ? model.chapter?.title ?? "" : model.kind.label)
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
                        Section("On This " + model.kind.partLabel) {
                            ForEach(model.sheetComments) { note in
                                Button(String(note.comment.prefix(64))) { model.showDraftComment(note) }
                            }
                        }
                    }
                    let others = model.revisionNotes.filter { (model.commentLocations[$0.id] ?? $0.anchor.sheetID) != model.selected }
                    if !others.isEmpty {
                        Menu("Other " + model.kind.partLabel + "s") {
                            ForEach(others) { note in
                                Button(String(note.comment.prefix(64))) { model.showDraftComment(note) }
                            }
                        }
                    }
                }.help("Comment on a selection or revisit a saved comment")
                Button(model.kind == .book ? "Read Through" : model.kind.previewLabel, systemImage: "book.pages") { model.openReadThrough() }
                if model.kind != .blogPost {
                    Button(model.kind == .book ? "Chapter Research" : "Shots and Visuals", systemImage: "sidebar.right") { model.showInspector(revision: false) }
                }
                Menu(model.kind == .book ? "Manuscript Actions" : "Project Actions", systemImage: "ellipsis.circle") {
                    if model.kind == .book {
                        Button("New Chapter…") { model.naming = .chapter }
                        Button("New Sheet…") { model.naming = .sheet }
                        Button("Split at Caret…") { model.naming = .split }
                    } else if let book = model.book {
                        Button(model.kind == .blogPost ? "Edit Headline…" : "Edit Script Title…") { model.naming = .projectTitle(book.id, book.title) }
                        ShortExportItems(model: model)
                    }
                    Button(model.kind == .book ? "Revise Sheet" : "Revise Draft") { model.showInspector(revision: true) }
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
                if model.kind != .book && !model.focus {
                    HStack {
                        Button(sheet.title.isEmpty ? "Name this point…" : sheet.title) { model.naming = .rename(sheet.id, sheet.title) }
                            .buttonStyle(.plain).font(.headline).help("Rename this point")
                        Spacer()
                        if model.kind == .blogPost && !sheet.title.isEmpty {
                            Toggle("Publish as subheading", isOn: Binding(get: { sheet.publishHeading == true }, set: { flag in
                                model.attempt { try model.updatePart(sheet.id) { part, _ in part.publishHeading = flag } }
                            })).controlSize(.small)
                        }
                    }.padding(.horizontal, 18).padding(.vertical, 10)
                    Divider()
                }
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
                ManuscriptEditor(identity: sheet.id.uuidString, accessibilityLabel: model.kind.editorLabel, text: model.text, position: model.caret,
                                 size: size, columns: columns, showMarkup: showMarkup, editable: model.editable, handle: model.editor,
                                 sheet: sheet, comments: model.sheetComments.filter { $0.anchor.backingID == sheet.file || model.commentLocations[$0.id] == sheet.id },
                                 addComment: model.addDraftComment,
                                 showComment: model.showDraftComment, openSource: model.revealSource,
                                 change: model.edit, selection: model.draftSelectionChanged)
                if !model.focus {
                    HStack {
                        Text(model.dirty ? "Saving…" : model.cloudStatus)
                        Spacer()
                        if let book = model.book {
                            WritingGoalButton(model: model, book: book, sheet: sheet).id(sheet.id)
                        }
                    }.font(.caption).foregroundStyle(.secondary).padding(.horizontal, 20).padding(.bottom, 10)
                }
            }
        }
    }

    private var sidebar: some View {
        VStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 5) {
                if let book = model.book {
                    HStack(spacing: 7) {
                        Menu {
                            IconChoices(model: model, project: book.id, sheet: nil, original: book.icon)
                        } label: {
                            LibraryIconView(icon: book.icon, fallback: "folder", size: 20).equatable()
                        }.menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
                            .accessibilityLabel("Choose project icon").help("Choose project icon")
                        Text(book.title)
                            .font(.title3.weight(.semibold)).lineLimit(2).accessibilityAddTraits(.isHeader)
                    }
                    WritingGoalButton(model: model, book: book).id(book.id)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 16).padding(.vertical, 14)
            Divider().padding(.horizontal, 12)
            if model.kind == .book {
                Button { model.openOutline() } label: {
                    Label("Manuscript Outline", systemImage: "list.bullet.indent").frame(maxWidth: .infinity, alignment: .leading)
                }.buttonStyle(.borderless).padding(.horizontal, 14).padding(.top, 12)
                .help("Plan chapters and sheets").accessibilityIdentifier("show-manuscript-outline")
            }
            TextField(model.kind == .book ? "Search manuscript" : "Search draft", text: $model.search)
                .textFieldStyle(.roundedBorder).padding([.horizontal, .top], 10)
                .onChange(of: model.search) { _, _ in model.runSearch() }
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 3) {
                    if model.search.isEmpty {
                        ForEach(model.book?.chapters ?? []) { chapter in
                            if model.kind == .book {
                                let soleSheet = chapter.sheets.count == 1 ? chapter.sheets.first : nil
                                SidebarRow(title: chapter.title, sheet: soleSheet, count: model.goalCount(for: soleSheet),
                                           isChapter: true, active: model.chapter?.id == chapter.id && soleSheet != nil) {
                                    model.select(chapter.sheets[0].id)
                                }
                                .modifier(RowActions(model: model, id: chapter.id, title: chapter.title, sheet: soleSheet, naming: $model.naming))
                            }
                            if model.kind != .book || chapter.sheets.count > 1 {
                                ForEach(chapter.sheets) { item in
                                    SidebarRow(title: item.title.isEmpty ? "Draft" : item.title, sheet: item,
                                               count: model.goalCount(for: item), active: item.id == model.selected) { model.select(item.id) }
                                    .padding(.leading, model.kind == .book ? 12 : 0)
                                    .modifier(RowActions(model: model, id: item.id, title: item.title, sheet: item, naming: $model.naming))
                                }
                            }
                        }
                    } else {
                        let sheets = Dictionary(uniqueKeysWithValues: (model.book?.chapters.flatMap(\.sheets) ?? []).map { ($0.id, $0) })
                        if model.hits.isEmpty && !model.searching { Text("No matches").foregroundStyle(.secondary) }
                        ForEach(model.hits) { hit in
                            let sheet = sheets[hit.id]
                            SidebarRow(title: hit.title, sheet: sheet, count: model.goalCount(for: sheet),
                                       active: hit.id == model.selected, snippet: hit.snippet) {
                                model.openSearchHit(hit, query: model.search)
                            }
                        }
                    }
                }.padding(.horizontal, 10).padding(.vertical, 8)
            }.frame(maxHeight: .infinity)
            HStack {
                Button(model.kind == .book ? "Add Chapter" : model.kind.addPromptsLabel, systemImage: "plus") {
                    model.naming = model.kind == .book ? .chapter : .prompts(model.kind)
                }
                Spacer()
            }.buttonStyle(.borderless).padding(12)
        }
    }
}

private struct SidebarRow: View {
    @Environment(\.colorScheme) private var appearance
    let title: String
    let sheet: Sheet?
    let count: Int?
    var isChapter = false
    let active: Bool
    var snippet = ""
    let perform: () -> Void
    var body: some View {
        Button(action: perform) {
            HStack(spacing: 7) {
                LibraryIconView(icon: sheet?.icon, fallback: isChapter ? "book.closed" : "doc.text").equatable()
                    .foregroundStyle(active ? (appearance == .dark ? Color.white : Color.black) : Color.secondary)
                VStack(alignment: .leading, spacing: 3) {
                    Text(title).fontWeight(isChapter ? .medium : .regular)
                    if !snippet.isEmpty { Text(snippet).lineLimit(2).font(.caption).foregroundStyle(.secondary) }
                }.frame(maxWidth: .infinity, alignment: .leading)
                if let goal = sheet?.writingGoal { SheetGoalDot(goal: goal, count: count) }
            }.foregroundStyle(appearance == .dark ? Color.white : Color.black)
                .padding(.vertical, 5).padding(.horizontal, 6)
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
    let sheet: Sheet?
    @Binding var naming: Naming?
    func body(content: Content) -> some View {
        content.modifier(ManuscriptReorder(model: model, id: id))
            .contextMenu {
                Button("Rename…") { naming = .rename(id, title) }
                if let sheet, let project = model.book?.id {
                    Menu("Choose Icon") { IconChoices(model: model, project: project, sheet: sheet, original: sheet.icon) }
                }
                Button("Move Up") { model.attempt { try model.reorder(id, by: -1) } }
                Button("Move Down") { model.attempt { try model.reorder(id, by: 1) } }
            }
    }
}

private struct NameForm: View {
    let action: Naming
    let save: (String) throws -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var title = ""
    @State private var error: String?
    @FocusState private var focused: Bool
    private var multiline: Bool {
        switch action { case .prompts, .shots: true; default: false }
    }
    private var allowsEmpty: Bool { if case .shots = action { true } else { false } }
    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text(action.label).font(.headline)
            if multiline {
                if case .prompts = action { Text("Type or paste one point per line.").foregroundStyle(.secondary) }
                TextEditor(text: $title).frame(height: 150).focused($focused).accessibilityLabel(action.label)
            } else {
                TextField("Title", text: $title).focused($focused)
            }
            if let error { Text(error).foregroundStyle(.secondary).textSelection(.enabled) }
            HStack {
                Spacer()
                Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
                Button("Save") {
                    do { try save(title.trimmingCharacters(in: .whitespacesAndNewlines)); dismiss() }
                    catch { self.error = error.localizedDescription }
                }.keyboardShortcut(.return, modifiers: multiline ? .command : [])
                    .disabled(!allowsEmpty && title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
        }.padding(22).frame(width: 340)
        .onAppear {
            switch action {
            case .rename(_, let name), .projectTitle(_, let name), .shots(_, let name): title = name
            default: break
            }
            focused = true
        }
    }
}
