import SwiftUI
import UniformTypeIdentifiers

/// Multiplatform root workspace for iPadOS and macOS.
public struct EditorWorkspaceView: View {
    private enum ImporterKind {
        case keymap
        case layout
    }

    @Bindable var store: EditorStore
    @State private var activeImporter: ImporterKind?
    @State private var isImporterPresented = false

    public init(store: EditorStore) {
        self.store = store
    }

    private var importerContentTypes: [UTType] {
        switch activeImporter {
        case .layout:
            return [.json]
        case .keymap, .none:
            return [.zmkKeymap, .plainText]
        }
    }

    public var body: some View {
        NavigationStack {
            Group {
                if store.isOpen {
                    editorContent
                } else {
                    WelcomeView(
                        store: store,
                        onOpenKeymap: { presentImporter(.keymap) },
                        onImportLayout: { presentImporter(.layout) }
                    )
                }
            }
            .navigationTitle(store.isOpen ? store.documentTitle : "Keyloom")
            .toolbar {
                if store.isOpen {
                    editorToolbar
                }
            }
        }
        .focusedSceneValue(\.editorStore, store)
        .onChange(of: store.openKeymapToken) { _, _ in
            presentImporter(.keymap)
        }
        .onChange(of: store.importLayoutToken) { _, _ in
            presentImporter(.layout)
        }
        .fileImporter(
            isPresented: $isImporterPresented,
            allowedContentTypes: importerContentTypes
        ) { result in
            let kind = activeImporter ?? .keymap
            activeImporter = nil
            switch result {
            case let .success(url):
                switch kind {
                case .keymap:
                    store.open(url: url)
                case .layout:
                    store.importLayout(url: url)
                }
            case let .failure(error):
                store.reportOpenFailure(error)
            }
        }
        .fileExporter(
            isPresented: $store.showFileExporter,
            document: store.makeExportDocument(),
            contentType: .zmkKeymap,
            defaultFilename: store.documentTitle
        ) { result in
            store.handleExportResult(result)
        }
        .sheet(isPresented: $store.showFirmwareSheet) {
            FirmwareFlashSheetView()
        }
        .sheet(isPresented: $store.showStudioSheet) {
            ZMKStudioStubSheetView(store: store)
        }
        .transaction { transaction in
            if store.launchConfiguration.disableAnimations {
                transaction.disablesAnimations = true
            }
        }
    }

    private func presentImporter(_ kind: ImporterKind) {
        activeImporter = kind
        isImporterPresented = true
    }

    private var editorContent: some View {
        VStack(spacing: 0) {
            FirstRunGuideView(store: store)
            LayerSidebarView(store: store)
            QuickLayoutsView(store: store)
            KeyboardCanvasView(store: store)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            Divider().overlay(KeyloomTheme.keyCapBorder)
            KeyInspectorView(store: store)
            statusBar
        }
        .background(KeyloomTheme.boardSurface)
    }

    private var statusBar: some View {
        HStack(spacing: 12) {
            Text(store.statusMessage)
                .font(.footnote)
                .foregroundStyle(KeyloomTheme.keyCapInk)
                .lineLimit(2)
                .accessibilityIdentifier(AccessibilityID.status)
                .accessibilityLabel(store.statusMessage)

            Spacer(minLength: 8)

            if store.pencilToolMode != .select {
                Text(store.pencilToolMode.label)
                    .font(.caption.weight(.medium))
                    .foregroundStyle(KeyloomTheme.accent)
            }

            Text("\(Int((store.zoomScale * 100).rounded()))%")
                .font(.caption.monospacedDigit())
                .foregroundStyle(KeyloomTheme.keyCapInk.opacity(0.75))
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 6)
        .background(KeyloomTheme.chromeSurface)
        .overlay(alignment: .top) {
            Divider().overlay(KeyloomTheme.keyCapBorder)
        }
    }

    @ToolbarContentBuilder
    private var editorToolbar: some ToolbarContent {
        ToolbarItemGroup(placement: .automatic) {
            Button("Open", systemImage: "folder") {
                presentImporter(.keymap)
            }
            .accessibilityIdentifier(AccessibilityID.openKeymap)

            Button("Undo", systemImage: "arrow.uturn.backward") {
                store.undo()
            }
            .disabled(!store.canUndo)
            .help("Restore the previous keymap bytes")
            .accessibilityIdentifier(AccessibilityID.undo)

            Button("Redo", systemImage: "arrow.uturn.forward") {
                store.redo()
            }
            .disabled(!store.canRedo)
            .help("Put the undone keymap bytes back")
            .accessibilityIdentifier(AccessibilityID.redo)

            Button("Save", systemImage: "square.and.arrow.down") {
                store.save()
            }
            .accessibilityIdentifier(AccessibilityID.save)

            Button("Previous Key", systemImage: "chevron.left") {
                store.selectPreviousKey()
            }
            .accessibilityIdentifier(AccessibilityID.previousKey)

            Button("Next Key", systemImage: "chevron.right") {
                store.selectNextKey()
            }
            .accessibilityIdentifier(AccessibilityID.nextKey)

            Button("Zoom out", systemImage: "minus.magnifyingglass") {
                store.zoomOut()
            }
            .accessibilityIdentifier(AccessibilityID.zoomOut)

            Button("Zoom in", systemImage: "plus.magnifyingglass") {
                store.zoomIn()
            }
            .accessibilityIdentifier(AccessibilityID.zoomIn)

            Button("Flash", systemImage: "bolt.horizontal.circle") {
                store.showFirmwareSheet = true
            }
            .help("Build via GitHub Actions and flash .uf2 to bootloader drive")
            .accessibilityIdentifier(AccessibilityID.flashFirmware)

            Button("Studio", systemImage: "antenna.radiowaves.left.and.right") {
                store.showStudioSheet = true
            }
            .help("ZMK Studio live wireless editing (Phase 2)")
            .accessibilityIdentifier(AccessibilityID.studioStub)
        }
    }
}
