import SwiftUI

struct WorkspaceView: View {
    @StateObject private var editor = EditorHandle()
    @State private var draft = ""
    @State private var focus = false
    @State private var message: String?
    @AppStorage("draftCaret") private var caret = 0
    @AppStorage("writingSize") private var size = 19.0
    @AppStorage("writingColumns") private var columns = 68.0

    private var url: URL {
        URL.applicationSupportDirectory.appending(path: "Lumen/Draft.md")
    }

    var body: some View {
        ManuscriptEditor(identity: "draft", text: draft, position: NSRange(location: caret, length: 0), size: size, columns: columns, editable: true, handle: editor) { text in
            draft = text
            do {
                try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
                try text.write(to: url, atomically: true, encoding: .utf8)
            } catch { message = error.localizedDescription }
        } selection: { caret = $0.location }
        .onAppear {
            if FileManager.default.fileExists(atPath: url.path) {
                do { draft = try String(contentsOf: url, encoding: .utf8) }
                catch { message = error.localizedDescription }
            }
        }
        .toolbar {
            Button("Focus", systemImage: "viewfinder") { focus.toggle(); editor.focus() }
            if !focus {
                Menu("Type", systemImage: "textformat.size") {
                    Button("Larger") { size = min(size + 1, 32) }
                    Button("Smaller") { size = max(size - 1, 12) }
                    Button("Wider") { columns = min(columns + 4, 92) }
                    Button("Narrower") { columns = max(columns - 4, 48) }
                }
            }
        }
        .overlay(alignment: .bottomLeading) {
            if let message { Text(message).foregroundStyle(.red).padding() }
        }
    }
}
