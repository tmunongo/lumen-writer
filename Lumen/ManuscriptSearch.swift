import SwiftUI

extension Workspace {
    func searchManuscript(_ query: String) async -> [SearchHit] {
        guard !query.isEmpty, let files, let book else { return [] }
        do { try await Task.sleep(for: .milliseconds(180)) } catch { return [] }
        let active = selected, currentText = text
        let worker = Task.detached(priority: .userInitiated) {
            var hits: [SearchHit] = []
            for chapter in book.chapters {
                for sheet in chapter.sheets {
                    guard !Task.isCancelled else { return hits }
                    let content = sheet.id == active ? currentText : (try? files.readText(sheet)) ?? ""
                    let raw = content as NSString
                    let match = raw.range(of: query, options: [.caseInsensitive, .diacriticInsensitive])
                    let title = book.kind == .book ? chapter.title + " › " + sheet.title : sheet.title
                    if match.location != NSNotFound {
                        hits.append(SearchHit(id: sheet.id, title: title, snippet: raw.substring(with: raw.lineRange(for: match))))
                    } else if title.localizedCaseInsensitiveContains(query) {
                        hits.append(SearchHit(id: sheet.id, title: title, snippet: ""))
                    }
                }
            }
            return hits
        }
        return await withTaskCancellationHandler { await worker.value } onCancel: { worker.cancel() }
    }

    func openSearchHit(_ hit: SearchHit, query: String) {
        guard let selected else { return }
        let origin = (sheet: selected, range: caret)
        if selected != hit.id { select(hit.id) }
        guard self.selected == hit.id else { finding = false; return }
        searchOrigin = origin
        finding = false
        guard editable else { return }
        // Another Mac may have edited the passage since the search returned.
        let match = (text as NSString).range(of: query, options: [.caseInsensitive, .diacriticInsensitive])
        selectWritingRange(match.location == NSNotFound ? caret : match, in: hit.id)
    }

    func returnFromSearch() {
        guard let origin = searchOrigin else { return }
        guard book?.chapters.contains(where: { $0.sheets.contains(where: { $0.id == origin.sheet }) }) == true else {
            searchOrigin = nil
            message = "The original sheet is no longer in this manuscript."
            return
        }
        if selected != origin.sheet { select(origin.sheet) }
        guard selected == origin.sheet, editable else { return }
        selectWritingRange(origin.range, in: origin.sheet)
        searchOrigin = nil
    }

    private func selectWritingRange(_ range: NSRange, in sheet: UUID) {
        let length = text.utf16.count
        let start = min(range.location, length)
        let bounded = NSRange(location: start, length: min(range.length, length - start))
        caret = bounded
        DispatchQueue.main.async { [weak self] in
            guard let self, selected == sheet, editor.view?.string == text else { return }
            editor.select(bounded)
        }
    }
}

struct ManuscriptSearchCommands: View {
    @ObservedObject var model: Workspace

    var body: some View {
        Button(model.kind == .book ? "Find in Manuscript…" : "Find in Draft…") { model.finding = true }
            .keyboardShortcut("j", modifiers: [.command, .shift])
        Button("Back to Writing Position") { model.returnFromSearch() }
            .keyboardShortcut("[")
            .disabled(model.searchOrigin == nil)
    }
}

struct ManuscriptSearchView: View {
    @ObservedObject var model: Workspace
    @State private var query = ""
    @State private var reviewed = ""
    @State private var hits: [SearchHit] = []
    @State private var selection: UUID?
    @FocusState private var typing: Bool

    private var results: [SearchHit] { query == reviewed ? hits : [] }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(model.kind == .book ? "Find in Manuscript" : "Find in Draft").font(.headline)
            TextField(model.kind == .book ? "Chapter, sheet, or passage" : "Point or passage", text: $query)
                .accessibilityLabel("Search draft").focused($typing)
                .onKeyPress(.upArrow) { step(-1); return .handled }
                .onKeyPress(.downArrow) { step(1); return .handled }
                .onSubmit(openSelection)
            if results.isEmpty {
                VStack {
                    if query != reviewed { ProgressView().controlSize(.small) }
                    else if !query.isEmpty { Text("No matches").foregroundStyle(.secondary) }
                }.frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                ScrollViewReader { proxy in
                    List(results, selection: $selection) { hit in
                        VStack(alignment: .leading, spacing: 3) {
                            Text(hit.title)
                            if !hit.snippet.isEmpty { Text(hit.snippet).font(.caption).foregroundStyle(.secondary).lineLimit(2) }
                        }.tag(hit.id)
                    }
                    .onChange(of: selection) { _, id in if let id { proxy.scrollTo(id) } }
                }
            }
            HStack {
                Spacer()
                Button("Cancel") { model.finding = false }.keyboardShortcut(.cancelAction)
                Button("Open", action: openSelection).keyboardShortcut(.defaultAction)
                    .disabled(!results.contains { $0.id == selection })
            }
        }
        .padding(16).frame(width: 420, height: 280)
        .onAppear { typing = true }
        .task(id: query) {
            let input = query
            let matches = await model.searchManuscript(input)
            guard !Task.isCancelled else { return }
            reviewed = input; hits = matches; selection = matches.first?.id
        }
    }

    private func step(_ offset: Int) {
        guard !results.isEmpty else { return }
        let index = results.firstIndex { $0.id == selection } ?? 0
        selection = results[min(max(0, index + offset), results.count - 1)].id
    }

    private func openSelection() {
        if let hit = results.first(where: { $0.id == selection }) { model.openSearchHit(hit, query: query) }
    }
}
