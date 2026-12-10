import SwiftUI

private enum ResearchForm: Identifiable {
    case source(Source), note(UUID, String, Data?)
    var id: String {
        switch self {
        case .source(let source): source.id.uuidString
        case .note: "note"
        }
    }
}

struct ResearchMargin: View {
    @ObservedObject var model: Workspace
    @State private var form: ResearchForm?
    @State private var note = ""
    @State private var noteBytes: Data?
    @State private var noteAvailable = false
    @State private var removing: Source?

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                VStack(alignment: .leading, spacing: 4) {
                    Text("Research").font(.title2.bold())
                    Text(model.chapter?.title ?? "").font(.subheadline).foregroundStyle(.secondary)
                }
                Spacer()
                Button("Return to Writing", systemImage: "sidebar.right") { model.returnToWriting() }.labelStyle(.iconOnly)
            }.padding(16)
            Divider()
            ScrollViewReader { proxy in
                ScrollView {
                    VStack(alignment: .leading, spacing: 18) {
                        HStack {
                            Text("Chapter notes").font(.headline)
                            Spacer()
                            Button(note.isEmpty ? "Add" : "Edit") { if let id = model.chapter?.id { form = .note(id, note, noteBytes) } }.disabled(!noteAvailable)
                        }
                        if !note.isEmpty { Text(note).textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading) }
                        Divider()
                        HStack {
                            Text("Sources").font(.headline)
                            Spacer()
                            Menu {
                                Button("New Excerpt or Takeaway…") { form = .source(Source()) }
                                let available = model.sources.filter { item in !model.chapterSources.contains(where: { $0.id == item.id }) }
                                if !available.isEmpty {
                                    Menu("Use Existing Source") {
                                        ForEach(available) { item in Button(item.title) { form = .source(item) } }
                                    }
                                }
                            } label: { Image(systemName: "plus") }.menuStyle(.borderlessButton).fixedSize().accessibilityLabel("Add source")
                        }
                        if visibleSources.isEmpty {
                            Button("Add an excerpt or takeaway…") { form = .source(Source()) }.buttonStyle(.link)
                        }
                        ForEach(visibleSources) { source in
                            let number = (model.sources.firstIndex(where: { $0.id == source.id }) ?? 0) + 1
                            VStack(alignment: .leading, spacing: 7) {
                                if !source.excerpt.isEmpty { Text("“\(source.excerpt)”").textSelection(.enabled) }
                                if let use = source.uses.first(where: { $0.chapter == model.chapter?.id }), !use.takeaway.isEmpty { Text(use.takeaway).foregroundStyle(.secondary).textSelection(.enabled) }
                                Text("[\(number)] \(source.attribution)").font(.caption).foregroundStyle(.secondary).textSelection(.enabled)
                                HStack {
                                    Button("Insert Source Note") { model.editor.insert(source.marker(number: number)) }.disabled(!model.editable)
                                    Menu {
                                        Button("Edit Source…") { form = .source(source) }
                                        if let url = source.webURL { Link("Open Original", destination: url) }
                                        if source.uses.contains(where: { $0.chapter == model.chapter?.id }) {
                                            Button("Remove from Chapter…") { removing = source }
                                        }
                                    } label: { Image(systemName: "ellipsis.circle") }.menuStyle(.borderlessButton).fixedSize().accessibilityLabel("Source actions")
                                }.controlSize(.small)
                            }.padding(.leading, 8)
                            .overlay(alignment: .leading) { if model.highlightedSource == source.id { Capsule().fill(.tint).frame(width: 2) } }
                            .id(source.id)
                            Divider()
                        }
                    }.padding(16).frame(maxWidth: .infinity, alignment: .leading)
                }
                .onChange(of: model.highlightedSource, initial: true) { _, id in if let id { proxy.scrollTo(id, anchor: .center) } }
            }
        }
        .onChange(of: model.chapter?.id, initial: true) { _, _ in loadNote() }
        .confirmationDialog("Remove this source and its takeaway from this chapter?", isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }), presenting: removing) { source in
            Button("Remove from Chapter", role: .destructive) {
                model.attempt { try model.detachSource(source.id) }
            }
        } message: { _ in Text("Existing source notes in the manuscript will still work.") }
        .onChange(of: model.noteRevision) { _, _ in loadNote() }
        .sheet(item: $form) { form in
            switch form {
            case .source(let source): SourceForm(model: model, source: source)
            case .note(let id, let original, let bytes): NoteForm(text: original) { value in
                guard let files = model.files else { throw ManuscriptError.invalid }
                try files.write(Data(value.utf8), to: files.note(id), replacing: bytes)
                loadNote()
            }
            }
        }
    }

    private var visibleSources: [Source] {
        var result = model.chapterSources
        if let source = model.sources.first(where: { $0.id == model.highlightedSource }), !result.contains(where: { $0.id == source.id }) { result.append(source) }
        return result
    }

    private func loadNote() {
        noteAvailable = false; note = ""; noteBytes = nil
        model.attempt { (note, noteBytes) = try model.chapterNote(); noteAvailable = true }
    }
}

private struct NoteForm: View {
    @State var text: String
    let save: (String) throws -> Void
    @State private var error = ""
    @Environment(\.dismiss) var dismiss
    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Chapter Notes").font(.headline)
            TextEditor(text: $text).font(.body).frame(minHeight: 160).accessibilityLabel("Chapter notes")
            if !error.isEmpty { Text(error).foregroundStyle(.red) }
            HStack { Spacer(); Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
                Button("Save") { do { try save(text); dismiss() } catch { self.error = error.localizedDescription } }.keyboardShortcut(.defaultAction)
            }
        }.padding(20).frame(width: 420)
    }
}

private struct SourceForm: View {
    @ObservedObject var model: Workspace
    let original: Source
    @State var source: Source
    init(model: Workspace, source: Source) {
        self.model = model
        original = source
        _source = State(initialValue: source)
    }
    @State private var takeaway = ""
    @State private var error = ""
    @Environment(\.dismiss) var dismiss
    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Source for \(model.chapter?.title ?? "Chapter")").font(.headline)
            Form {
                TextField("Title", text: $source.title)
                TextField("Author", text: $source.author)
                TextField("Page or location", text: $source.locator)
                TextField("Web address", text: $source.url)
                TextField("Excerpt", text: $source.excerpt, axis: .vertical).lineLimit(2...7)
                TextField("My takeaway", text: $takeaway, axis: .vertical).lineLimit(2...5)
            }
            if !error.isEmpty { Text(error).foregroundStyle(.red) }
            HStack { Spacer(); Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
                Button("Keep Source") {
                    do { try model.keep(source, takeaway: takeaway, original: original); dismiss() } catch { self.error = error.localizedDescription }
                }.keyboardShortcut(.defaultAction)
            }
        }.padding(22).frame(width: 450)
        .onAppear { takeaway = source.uses.first(where: { $0.chapter == model.chapter?.id })?.takeaway ?? "" }
    }
}
