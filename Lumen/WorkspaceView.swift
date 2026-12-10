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
    @StateObject private var model = Workspace()
    @SceneStorage("manuscriptBookmark") private var bookmark: Data?
    @State private var naming: Naming?
    @State private var visibility = NavigationSplitViewVisibility.all
    @State private var savedVisibility = NavigationSplitViewVisibility.all
    @AppStorage("writingSize") private var size = 19.0
    @AppStorage("writingColumns") private var columns = 68.0
    @State private var restored = false

    var body: some View {
        Group {
            if model.book != nil { manuscript }
            else {
                VStack(spacing: 20) {
                    Image(systemName: "text.book.closed").font(.system(size: 42, weight: .light)).foregroundStyle(.secondary)
                    Text("Lumen").font(.system(size: 34, weight: .medium))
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
                model.updateTransferStatus()
                if !model.editable && model.cloudStatus == "Waiting for download" { model.attempt { try model.refresh() } }
            }
        }
        .focusedSceneValue(\.manuscript, model)
        .onAppear { if !restored { restored = true; model.restore(bookmark) } }
        .onChange(of: model.book?.id) { _, _ in bookmark = model.bookmark() }
        .onDisappear { model.attempt { try model.flush() }; model.rememberPosition() }
        .alert("Manuscript", isPresented: Binding(get: { model.message != nil }, set: { if !$0 { model.message = nil } })) {
            Button("OK") { model.message = nil }
        } message: { Text(model.message ?? "") }
        .sheet(item: $naming) { action in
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
            if let sheet = model.sheet {
                VStack(spacing: 0) {
                    ManuscriptEditor(identity: sheet.id.uuidString, text: model.text, position: model.caret,
                                     size: size, columns: columns, editable: model.editable, handle: model.editor,
                                     openSource: model.revealSource, change: model.edit, selection: { model.caret = $0 })
                    if !model.focus {
                        HStack {
                            Text(model.dirty ? "Saving…" : model.cloudStatus)
                            Spacer()
                            Text("\(model.text.split(whereSeparator: \.isWhitespace).count) words")
                        }.font(.caption).foregroundStyle(.secondary).padding(.horizontal, 20).padding(.bottom, 10)
                    }
                }
            }
        }
        .inspector(isPresented: $model.inspector) { ResearchMargin(model: model).inspectorColumnWidth(min: 240, ideal: 300, max: 380) }
        .navigationTitle(model.book?.title ?? "Lumen")
        .navigationSubtitle(model.focus ? "" : model.chapter?.title ?? "")
        .onChange(of: model.focus) { _, flag in
            if flag { savedVisibility = visibility; visibility = .detailOnly } else { visibility = savedVisibility }
        }
        .toolbar {
            if !model.focus {
                Button("Chapter Research", systemImage: "sidebar.right") { model.inspector.toggle() }
                    .help("Show chapter notes and sources")
                Menu("Manuscript Actions", systemImage: "ellipsis.circle") {
                    Button("New Chapter…") { naming = .chapter }
                    Button("New Sheet…") { naming = .sheet }
                    Button("Split at Caret…") { naming = .split }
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

    private var sidebar: some View {
        VStack(spacing: 0) {
            TextField("Search manuscript", text: $model.search)
                .textFieldStyle(.roundedBorder).padding([.horizontal, .top], 10)
                .onChange(of: model.search) { _, _ in model.runSearch() }
            List {
                if model.search.isEmpty {
                    ForEach(model.book?.chapters ?? []) { chapter in
                        SidebarRow(title: chapter.title, isChapter: true, active: model.chapter?.id == chapter.id && chapter.sheets.count == 1) {
                            model.select(chapter.sheets[0].id)
                        }
                        .modifier(RowActions(model: model, id: chapter.id, title: chapter.title, naming: $naming))
                        if chapter.sheets.count > 1 {
                            ForEach(chapter.sheets) { item in
                                SidebarRow(title: item.title, isChapter: false, active: item.id == model.selected) { model.select(item.id) }
                                .padding(.leading, 12)
                                .modifier(RowActions(model: model, id: item.id, title: item.title, naming: $naming))
                            }
                        }
                    }
                } else {
                    if model.hits.isEmpty && !model.searching { Text("No matches").foregroundStyle(.secondary) }
                    ForEach(model.hits) { hit in
                        Button {
                            model.select(hit.id)
                            if let range = hit.range { DispatchQueue.main.async { model.editor.select(range) } }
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
                Button("Add Chapter", systemImage: "plus") { naming = .chapter }
                Spacer()
            }.buttonStyle(.borderless).padding(12)
        }
    }
}

private struct SidebarRow: View {
    let title: String
    let isChapter: Bool
    let active: Bool
    let perform: () -> Void
    var body: some View {
        Button(action: perform) {
            Label(title, systemImage: isChapter ? "book.closed" : "doc.text")
                .fontWeight(isChapter ? .medium : .regular)
                .frame(maxWidth: .infinity, alignment: .leading).padding(.vertical, 5).padding(.horizontal, 6)
                .background(active ? Color.accentColor.opacity(0.16) : .clear, in: RoundedRectangle(cornerRadius: 5))
                .contentShape(Rectangle())
        }.buttonStyle(.plain).accessibilityAddTraits(active ? .isSelected : [])
    }
}

private struct RowActions: ViewModifier {
    let model: Workspace
    let id: UUID
    let title: String
    @Binding var naming: Naming?
    func body(content: Content) -> some View {
        content.draggable(id.uuidString)
            .dropDestination(for: String.self) { values, _ in
                guard let value = values.first, let source = UUID(uuidString: value) else { return false }
                return model.drop(source, before: id)
            }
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
