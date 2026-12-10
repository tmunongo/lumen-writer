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
            Button("Focus Writing") { model?.toggleFocus() }.keyboardShortcut("f", modifiers: [.command, .shift])
            Button("Chapter Research") {
                if model?.focus == true { model?.toggleFocus() }
                model?.inspector.toggle()
            }.keyboardShortcut("r", modifiers: [.command, .option])
            Button("Show Source at Caret") {
                if let model, let id = Source.id(at: model.caret.location, in: model.text) { model.revealSource(id) }
            }
            Divider()
            Button("Reload from Disk") { model?.attempt { try model?.flush(); try model?.refresh() } }
            Button("Open Recovery Folder") { model?.openRecovery() }
            Divider()
            Button("Move Sheet Up") { move(-1) }.keyboardShortcut(.upArrow, modifiers: [.control, .command])
            Button("Move Sheet Down") { move(1) }.keyboardShortcut(.downArrow, modifiers: [.control, .command])
        }
    }

    private func move(_ offset: Int) {
        guard let model, let id = model.selected else { return }
        model.attempt { try model.reorder(id, by: offset) }
    }
}
