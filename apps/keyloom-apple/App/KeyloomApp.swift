import KeyloomAppKit
import SwiftUI

@main
struct KeyloomApp: App {
    @State private var store: EditorStore

    init() {
        let config = LaunchConfiguration.current
        if !config.isUITesting {
            DiagnosticsManager.shared.start()
        }
        _store = State(initialValue: EditorStore(launchConfiguration: config))
    }

    var body: some Scene {
        WindowGroup {
            EditorWorkspaceView(store: store)
                .preferredColorScheme(.dark)
        }
        .commands {
            KeyloomCommands()
        }
        #if os(macOS)
        .defaultSize(width: 1280, height: 820)
        #endif
    }
}
