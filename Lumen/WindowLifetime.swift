import SwiftUI

// SwiftUI can keep a window's scene alive after its close button was pressed.
struct WindowLifetime: NSViewRepresentable {
    let model: Workspace

    final class Probe: NSView {
        weak var model: Workspace?
        var tokens: [NSObjectProtocol] = []
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            tokens.forEach(NotificationCenter.default.removeObserver)
            tokens.removeAll()
            guard let window else { return }
            for event in [NSWindow.willCloseNotification, NSWindow.didResignKeyNotification] {
                let token = NotificationCenter.default.addObserver(forName: event, object: window, queue: .main) { [weak self] _ in
                    MainActor.assumeIsolated {
                        guard let model = self?.model else { return }
                        model.attempt { try model.flush() }
                        model.rememberPosition()
                    }
                }
                tokens.append(token)
            }
        }
        deinit { tokens.forEach(NotificationCenter.default.removeObserver) }
    }
    func makeNSView(context: Context) -> Probe { let probe = Probe(); probe.model = model; return probe }
    func updateNSView(_ nsView: Probe, context: Context) { nsView.model = model }
}
