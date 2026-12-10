import SwiftUI

@main
struct LumenApp: App {
    var body: some Scene {
        WindowGroup("Lumen") {
            WorkspaceView()
                .frame(minWidth: 720, minHeight: 460)
        }
        .defaultSize(width: 1050, height: 720)
    }
}
