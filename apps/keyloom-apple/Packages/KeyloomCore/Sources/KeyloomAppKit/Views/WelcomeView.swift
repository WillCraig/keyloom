import SwiftUI

public struct WelcomeView: View {
    @Bindable var store: EditorStore
    let onOpenKeymap: () -> Void
    let onImportLayout: () -> Void

    public init(
        store: EditorStore,
        onOpenKeymap: @escaping () -> Void,
        onImportLayout: @escaping () -> Void
    ) {
        self.store = store
        self.onOpenKeymap = onOpenKeymap
        self.onImportLayout = onImportLayout
    }

    public var body: some View {
        VStack(spacing: 24) {
            Spacer()

            VStack(spacing: 10) {
                Image(systemName: "keyboard.fill")
                    .font(.largeTitle)
                    .imageScale(.large)
                    .foregroundStyle(KeyloomTheme.accent)
                    .accessibilityHidden(true)

                Text("Keyloom")
                    .font(.largeTitle.weight(.bold))
                    .foregroundStyle(KeyloomTheme.keyCapInk)

                Text("Byte-preserving ZMK keymap editor for Advantage360 Pro on iPad and Mac.")
                    .font(.body)
                    .foregroundStyle(KeyloomTheme.keyCapInk.opacity(0.75))
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: 460)
            }

            VStack(spacing: 12) {
                Button(action: onOpenKeymap) {
                    Label("Open Keymap…", systemImage: "doc.badge.plus")
                        .frame(maxWidth: 280)
                }
                .buttonStyle(.borderedProminent)
                .tint(KeyloomTheme.accent)
                .foregroundStyle(KeyloomTheme.inkOnAccent)
                .controlSize(.large)
                .accessibilityIdentifier(AccessibilityID.openKeymap)
                .accessibilityLabel("Open keymap")
                .accessibilityHint("Choose a .keymap file to edit.")

                HStack(spacing: 12) {
                    Button("Open Stock Adv360 Sample") {
                        store.openBundledFixture(.stock)
                    }
                    .buttonStyle(.bordered)
                    .accessibilityIdentifier(AccessibilityID.openStockSample)
                    .accessibilityHint("Opens the bundled stock Advantage360 keymap.")

                    Button("Open Mouse Layer Sample") {
                        store.openBundledFixture(.mouse)
                    }
                    .buttonStyle(.bordered)
                    .accessibilityIdentifier(AccessibilityID.openMouseSample)
                    .accessibilityHint("Opens the bundled Advantage360 keymap with mouse keys on the Fn layer.")
                }

                Button("Load Custom Board Layout (info.json)…", action: onImportLayout)
                    .buttonStyle(.borderless)
                    .foregroundStyle(KeyloomTheme.keyCapInk.opacity(0.8))
                    .accessibilityIdentifier(AccessibilityID.importLayout)
                    .accessibilityHint("Choose an info.json layout so the canvas matches your board.")
            }

            Text(store.statusMessage)
                .font(.footnote)
                .foregroundStyle(KeyloomTheme.keyCapInk.opacity(0.75))
                .accessibilityIdentifier(AccessibilityID.status)

            Spacer()
        }
        .padding(32)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(KeyloomTheme.boardSurface)
    }
}
