import SwiftUI

private struct EditorStoreFocusedKey: FocusedValueKey {
    typealias Value = EditorStore
}

public extension FocusedValues {
    var editorStore: EditorStore? {
        get { self[EditorStoreFocusedKey.self] }
        set { self[EditorStoreFocusedKey.self] = newValue }
    }
}

/// Multiplatform SwiftUI `Commands` providing macOS menu items and iPad hardware
/// keyboard shortcuts for every core editor action.
public struct KeyloomCommands: Commands {
    @FocusedValue(\.editorStore) private var store

    public init() {}

    public var body: some Commands {
        CommandGroup(replacing: .newItem) {
            Button("Open Keymap…") {
                store?.requestOpenKeymap()
            }
            .keyboardShortcut("o", modifiers: .command)

            Button("Import Board Layout (info.json)…") {
                store?.requestImportLayout()
            }
            .keyboardShortcut("l", modifiers: [.command, .shift])

            Divider()

            Button("Open Stock Adv360 Sample") {
                store?.openBundledFixture(.stock)
            }

            Button("Open Mouse Layer Sample") {
                store?.openBundledFixture(.mouse)
            }
        }

        CommandGroup(replacing: .saveItem) {
            Button("Save") {
                store?.save()
            }
            .keyboardShortcut("s", modifiers: .command)
            .disabled(store?.isOpen != true)

            Button("Export Copy…") {
                if store?.commitBindingField() == true {
                    store?.showFileExporter = true
                }
            }
            .keyboardShortcut("s", modifiers: [.command, .shift])
            .disabled(store?.isOpen != true)

            Divider()

            Button("Build & Flash Firmware…") {
                store?.showFirmwareSheet = true
            }
            .keyboardShortcut("f", modifiers: [.command, .shift])
            .disabled(store?.isOpen != true)

            Button("ZMK Studio (Phase 2)…") {
                store?.showStudioSheet = true
            }
            .disabled(store?.isOpen != true)
        }

        CommandGroup(replacing: .undoRedo) {
            Button("Undo Keymap Edit") {
                store?.undo()
            }
            .keyboardShortcut("z", modifiers: .command)
            .disabled(store?.canUndo != true)

            Button("Redo Keymap Edit") {
                store?.redo()
            }
            .keyboardShortcut("z", modifiers: [.command, .shift])
            .disabled(store?.canRedo != true)
        }

        CommandMenu("Keymap") {
            Button("Find Action") {
                store?.requestSearchFocus()
            }
            .keyboardShortcut("f", modifiers: .command)
            .disabled(store?.isOpen != true)

            Divider()

            Button("Previous Key") {
                store?.selectPreviousKey()
            }
            .keyboardShortcut("[", modifiers: .command)
            .disabled(store?.isOpen != true)

            Button("Next Key") {
                store?.selectNextKey()
            }
            .keyboardShortcut("]", modifiers: .command)
            .disabled(store?.isOpen != true)

            Divider()

            Button("Zoom In") {
                store?.zoomIn()
            }
            .keyboardShortcut("=", modifiers: .command)
            .disabled(store?.isOpen != true)

            Button("Zoom Out") {
                store?.zoomOut()
            }
            .keyboardShortcut("-", modifiers: .command)
            .disabled(store?.isOpen != true)

            Button("Actual Size") {
                store?.resetZoom()
            }
            .keyboardShortcut("0", modifiers: .command)
            .disabled(store?.isOpen != true)

            Divider()

            ForEach(0..<8, id: \.self) { index in
                Button("Layer \(index + 1)") {
                    store?.selectLayer(index)
                }
                .keyboardShortcut(KeyEquivalent(Character("\(index + 1)")), modifiers: .command)
                .disabled((store?.layers.count ?? 0) <= index)
            }
        }
    }
}
