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
        let menuFont = Font(NSFont.menuFont(ofSize: 0))
        Group {
            Toggle(isOn: emphasis(.bold)) { preview("Bold", font: menuFont.bold()) }
                .keyboardShortcut(requireEditorFocus ? KeyboardShortcut("b") : nil)
            Toggle(isOn: emphasis(.italic)) { preview("Italic", font: menuFont.italic()) }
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

    private func preview(_ title: LocalizedStringResource, font: Font) -> Text {
        // Native menus retain the font when it is part of the attributed title.
        var label = AttributedString(localized: title)
        label.font = font
        return Text(label)
    }

    private func emphasis(_ format: WritingFormat) -> Binding<Bool> {
        Binding(get: { editor.emphasis.contains(format) }, set: { _ in apply(format) })
    }

    private func apply(_ format: WritingFormat) {
        guard let view = model.editor.view, !requireEditorFocus || view.window?.firstResponder === view else { return }
        model.editor.format(format)
    }
}
