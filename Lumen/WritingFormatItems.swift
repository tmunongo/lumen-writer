import SwiftUI

struct WritingFormatItems: View {
    @ObservedObject var model: Workspace
    @ObservedObject private var editor: EditorHandle
    let requireEditorFocus: Bool
    init(model: Workspace, requireEditorFocus: Bool) {
        self.model = model
        self.editor = model.editor
        self.requireEditorFocus = requireEditorFocus
    }
    @AppStorage("showMarkdown") private var showMarkup = false

    var body: some View {
        Group {
            Toggle("Bold", isOn: emphasis(.bold))
                .keyboardShortcut(requireEditorFocus ? KeyboardShortcut("b") : nil)
            Toggle("Italic", isOn: emphasis(.italic))
                .keyboardShortcut(requireEditorFocus ? KeyboardShortcut("i") : nil)
            Divider()
            ForEach([WritingFormat.body, .heading, .subheading, .quote, .bullet], id: \.self) { format in
                Button(format.rawValue) { apply(format) }
            }
            Divider()
            Toggle("Show Markdown", isOn: $showMarkup)
        }
        .disabled(!model.editable || model.reading || model.commentForm != nil || model.naming != nil)
    }

    private func emphasis(_ format: WritingFormat) -> Binding<Bool> {
        Binding(get: { editor.emphasis.contains(format) }, set: { _ in apply(format) })
    }

    private func apply(_ format: WritingFormat) {
        guard let view = model.editor.view, !requireEditorFocus || view.window?.firstResponder === view else { return }
        model.editor.format(format)
    }
}
