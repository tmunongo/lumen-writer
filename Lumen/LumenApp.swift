import SwiftUI
import AppKit

struct ActiveWorkspaceKey: FocusedValueKey { typealias Value = Workspace }
extension FocusedValues {
    var manuscript: Workspace? {
        get { self[ActiveWorkspaceKey.self] }
        set { self[ActiveWorkspaceKey.self] = newValue }
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        for window in Workspace.windows.allObjects {
            do { try window.flush(); window.rememberPosition() }
            catch {
                window.message = error.localizedDescription
                return .terminateCancel
            }
        }
        return .terminateNow
    }
}

#if !LUMEN_CHECK
@main
#endif
struct LumenApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) var delegate
    var body: some Scene {
        WindowGroup("Lumen") {
            WorkspaceView().frame(minWidth: 680, minHeight: 440)
        }
        .defaultSize(width: 1080, height: 740)
        .commands { ManuscriptCommands() }
    }
}

struct ManuscriptCommands: Commands {
    @FocusedValue(\.manuscript) private var model
    var body: some Commands {
        CommandGroup(replacing: .textFormatting) {
            if let model { WritingFormatItems(model: model, requireEditorFocus: true) }
        }
        CommandGroup(after: .newItem) {
            Button("New Manuscript…") { model?.chooseProject(new: true) }.keyboardShortcut("n", modifiers: [.command, .shift])
            Button("Open Manuscript…") { model?.chooseProject(new: false) }.keyboardShortcut("o")
            Menu("Export") {
                Button("Chapter as Markdown…") { model?.export(pdf: false, wholeBook: false) }
                Button("Chapter as Reading PDF…") { model?.export(pdf: true, wholeBook: false) }
                Divider()
                Button("Manuscript as Markdown…") { model?.export(pdf: false, wholeBook: true) }
                Button("Manuscript as Reading PDF…") { model?.export(pdf: true, wholeBook: true) }
            }.disabled(model?.book == nil)
            Button("Import Markdown…") { model?.importDrafts() }.disabled(model?.book == nil)
        }
        CommandMenu("Manuscript") {
            Button("New Chapter…") { model?.naming = .chapter }.keyboardShortcut("n", modifiers: [.command, .option])
                .disabled(model?.book == nil)
            Button("New Sheet…") { model?.naming = .sheet }.disabled(model?.book == nil)
            Button("Split at Caret…") { model?.naming = .split }.keyboardShortcut("k", modifiers: [.command, .shift])
                .disabled(model?.editable != true)
            Divider()
            if let model { DraftCommentCommand(model: model) }
            if let model { ManuscriptSearchCommands(model: model).disabled(model.book == nil || model.reading) }
            Button("Manuscript Outline…") { model?.openOutline() }
                .keyboardShortcut("o", modifiers: [.command, .option]).disabled(model?.book == nil)
            Button("Read Through Manuscript…") { model?.openReadThrough() }
                .keyboardShortcut("r", modifiers: [.command, .shift]).disabled(model?.book == nil)
            Button("Focus Writing") { model?.toggleFocus() }.keyboardShortcut("f", modifiers: [.command, .shift])
            Button("Chapter Research") {
                model?.showInspector(revision: false)
            }.keyboardShortcut("r", modifiers: [.command, .option])
            Button("Revise Sheet") { model?.showInspector(revision: true) }.keyboardShortcut("e", modifiers: [.command, .option])
            Button("Show Source at Caret") {
                if let model, let id = Source.id(at: model.caret.location, in: model.text) { model.revealSource(id) }
            }
            Divider()
            Button("Reload from Disk") { model?.attempt { try model?.flush(); try model?.refresh() } }
            Button("Open Recovery Folder") { model?.openRecovery() }
            Divider()
            Button("Move Chapter Up") { if let model, let id = model.chapter?.id { model.attempt { try model.reorder(id, by: -1) } } }
            Button("Move Chapter Down") { if let model, let id = model.chapter?.id { model.attempt { try model.reorder(id, by: 1) } } }
            Button("Move Sheet Up") { move(-1) }.keyboardShortcut(.upArrow, modifiers: [.control, .command])
            Button("Move Sheet Down") { move(1) }.keyboardShortcut(.downArrow, modifiers: [.control, .command])
        }
    }

    private func move(_ offset: Int) {
        guard let model, let id = model.selected else { return }
        model.attempt { try model.reorder(id, by: offset) }
    }
}
