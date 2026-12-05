import CoreGraphics
import Foundation
import KeyloomFFI
import Observation

public extension KeyloomError {
    var userMessage: String {
        switch self {
        case let .Parse(message):
            return message
        case let .Edit(_, message):
            return message
        case let .Layout(message):
            return message
        }
    }
}

public enum PencilToolMode: String, Equatable, Sendable {
    case select
    case stampTransparent

    public var label: String {
        switch self {
        case .select:
            return "Pencil: Select"
        case .stampTransparent:
            return "Pencil: Tap to set Transparent"
        }
    }
}

/// Main `@Observable` state container for the Keyloom editor.
///
/// All parsing, byte-preserving splicing, history snapshots, layout geometry,
/// catalog search, modifier synthesis, and quick-layout previews are delegated
/// to `keyloom-keymap` through the `KeyloomFFI` UniFFI bridge.
@MainActor
@Observable
public final class EditorStore {
    public static let hintText = "Type a plain name. Save changes only the selected key."
    public static let diskUnchangedSuffix = "The file on disk is unchanged."
    public static let bundledLayoutStatus = "The bundled Advantage360 layout is in use."
    public static let guideSteps: [String] = [
        "Open a keymap.",
        "Tap or click a key.",
        "Type a plain name such as equals, then press Return.",
        "Save.",
    ]

    public static let zoomMin: CGFloat = 0.5
    public static let zoomMax: CGFloat = 2.5
    public static let zoomStep: CGFloat = 1.25

    private static let guideDismissedKey = "keyloom.guide.dismissed.v1"

    public private(set) var session: KeymapSession?
    public private(set) var layout: PhysicalLayoutHandle
    public private(set) var physicalKeys: [FfiPhysicalKey]
    public private(set) var layoutExtent: FfiLayoutExtent
    public private(set) var isBundledLayout: Bool = true

    public private(set) var currentFileURL: URL?
    public private(set) var documentTitle: String = "Keyloom"

    public private(set) var layers: [FfiLayerInfo] = []
    public private(set) var activeLayerIndex: Int = 0
    public private(set) var activeLayerBindings: [String] = []
    public private(set) var selectedKeyIndex: Int?
    public var hoveredKeyIndex: Int?

    public var bindingFieldText: String = ""
    public var layerNameFieldText: String = ""
    public var searchQuery: String = "" {
        didSet {
            if searchQuery != oldValue {
                refreshSearchMatches()
            }
        }
    }
    public private(set) var searchMatches: [FfiKeyAction] = []
    public private(set) var selectedModifiers: Set<UInt32> = []
    public private(set) var quickPreview: FfiQuickPreview?
    /// VoiceOver label and hint for every key, rebuilt when the layer's
    /// bindings change so hover and selection redraws stay allocation-free.
    public private(set) var spokenKeyDescriptions: [Int: KeySpokenDescription] = [:]
    /// Set when the raw binding field is rejected, so the inspector can show a
    /// banner that explains why the bytes on disk did not change.
    public private(set) var rejectedBindingMessage: String?
    public private(set) var statusMessage: String = "Open a keymap."
    public private(set) var showGuide: Bool
    public private(set) var zoomScale: CGFloat = 1.0
    public private(set) var canUndo: Bool = false
    public private(set) var canRedo: Bool = false
    public private(set) var hasUnsavedChanges: Bool = false

    public var pencilToolMode: PencilToolMode = .select
    public var showPencilQuickPalette: Bool = false
    public var showFirmwareSheet: Bool = false
    public var showStudioSheet: Bool = false
    public var showFileExporter: Bool = false
    public var showUnsavedAlert: Bool = false
    public var searchFocusToken: Int = 0
    public var openKeymapToken: Int = 0
    public var importLayoutToken: Int = 0

    public let modifiers: [FfiModifier]
    public let launchConfiguration: LaunchConfiguration
    private let userDefaults: UserDefaults

    public init(
        launchConfiguration: LaunchConfiguration = .current,
        userDefaults: UserDefaults = .standard
    ) {
        self.launchConfiguration = launchConfiguration
        self.userDefaults = userDefaults
        self.modifiers = modifierList()

        if launchConfiguration.resetGuide {
            userDefaults.removeObject(forKey: Self.guideDismissedKey)
        }
        self.showGuide = !userDefaults.bool(forKey: Self.guideDismissedKey)

        let bundledLayout = try! PhysicalLayoutHandle.bundledAdv360()
        self.layout = bundledLayout
        self.physicalKeys = bundledLayout.keys()
        self.layoutExtent = bundledLayout.extent()
        self.searchMatches = searchActions(query: "")

        if let path = launchConfiguration.keymapPath {
            open(url: URL(fileURLWithPath: path))
        } else if let fixture = launchConfiguration.initialFixture {
            openBundledFixture(fixture)
        }
    }

    public var isOpen: Bool { session != nil }

    public var isAlignedWithLayout: Bool {
        guard let session else { return false }
        return session.matchesLayoutLen(layoutLen: layout.keyCount())
    }

    public var functionRowAvailable: Bool {
        session?.functionRowAvailable() ?? false
    }

    public var activeLayer: FfiLayerInfo? {
        guard activeLayerIndex >= 0, activeLayerIndex < layers.count else { return nil }
        return layers[activeLayerIndex]
    }

    public var currentBindingAction: FfiKeyAction? {
        guard selectedKeyIndex != nil else { return nil }
        return actionForBinding(binding: bindingFieldText)
    }

    public var differsFromDisk: Bool {
        guard let session else { return false }
        if session.hasUnsavedChanges() {
            return true
        }
        guard let index = selectedKeyIndex else { return false }
        let trimmed = bindingFieldText.trimmingCharacters(in: .whitespacesAndNewlines)
        return session.binding(layer: UInt32(activeLayerIndex), index: UInt32(index)) != trimmed
    }

    public func makeExportDocument() -> KeymapFileDocument {
        KeymapFileDocument(data: session?.sourceBytes() ?? Data())
    }

    public func keyCapLabel(at index: Int) -> String {
        guard index >= 0, index < physicalKeys.count else { return "" }
        if isAlignedWithLayout, index < activeLayerBindings.count {
            return keyLabel(binding: activeLayerBindings[index])
        }
        return physicalKeys[index].legend
    }

    /// Raw binding text for a key on the active layer.
    public func bindingText(at index: Int) -> String {
        guard let session else { return "" }
        return session.binding(layer: UInt32(activeLayerIndex), index: UInt32(index)) ?? ""
    }

    private func spokenKeyLabel(at index: Int, binding: String) -> String {
        var parts = ["Key \(index + 1)"]
        let cap = keyCapLabel(at: index).trimmingCharacters(in: .whitespacesAndNewlines)
        if !cap.isEmpty {
            parts.append(cap)
        }
        if !binding.isEmpty {
            let title = actionForBinding(binding: binding)?.title ?? binding
            if !parts.contains(title) {
                parts.append(title)
            }
        }
        return parts.joined(separator: ", ")
    }

    private func spokenKeyHint(_ binding: String) -> String {
        let trimmed = binding.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return "No binding on this layer." }
        return "Binding \(trimmed)"
    }

    private func rebuildSpokenKeyDescriptions() {
        var descriptions: [Int: KeySpokenDescription] = [:]
        descriptions.reserveCapacity(physicalKeys.count)
        for key in physicalKeys {
            let index = Int(key.index)
            let binding: String
            if isAlignedWithLayout, index < activeLayerBindings.count {
                binding = activeLayerBindings[index]
            } else {
                binding = bindingText(at: index)
            }
            descriptions[index] = KeySpokenDescription(
                label: spokenKeyLabel(at: index, binding: binding),
                hint: spokenKeyHint(binding)
            )
        }
        spokenKeyDescriptions = descriptions
    }

    public func studioUnlockAudit() -> ZMKStudioUnlockAudit {
        guard let session else {
            return ZMKStudioUnlockAudit(unlockLocations: [])
        }
        let snapshots: [(name: String, bindings: [String])] = layers.map { layer in
            let label = layer.displayName ?? layer.name
            let bindings = session.layerBindings(layer: layer.index)
            return (name: label, bindings: bindings)
        }
        return ZMKStudioUnlockAudit.audit(layers: snapshots)
    }

    // MARK: - Open & Save

    public func openBundledFixture(_ fixture: LaunchConfiguration.InitialFixture) {
        let source: String
        let title: String
        switch fixture {
        case .stock:
            source = bundledStockKeymap()
            title = "adv360-stock.keymap"
        case .mouse:
            source = bundledMouseKeymap()
            title = "adv360-mouse.keymap"
        }

        do {
            let newSession = try KeymapSession.parse(source: source)
            let bundled = try PhysicalLayoutHandle.bundledAdv360()
            applyLoadedSession(
                newSession,
                layout: bundled,
                bundledLayout: true,
                fileURL: nil,
                title: title
            )
        } catch let error as KeyloomError {
            statusMessage = error.userMessage
        } catch {
            statusMessage = error.localizedDescription
        }
    }

    public func open(url: URL) {
        let accessed = url.startAccessingSecurityScopedResource()
        defer {
            if accessed { url.stopAccessingSecurityScopedResource() }
        }

        do {
            let data = try Data(contentsOf: url)
            let newSession = try KeymapSession.parseBytes(bytes: data)
            let (loadedLayout, bundled) = try loadLayoutNear(keymapURL: url)
            applyLoadedSession(
                newSession,
                layout: loadedLayout,
                bundledLayout: bundled,
                fileURL: url,
                title: url.lastPathComponent
            )
        } catch let error as KeyloomError {
            statusMessage = error.userMessage
        } catch {
            statusMessage = error.localizedDescription
        }
    }

    public func importLayout(url: URL) {
        let accessed = url.startAccessingSecurityScopedResource()
        defer {
            if accessed { url.stopAccessingSecurityScopedResource() }
        }

        do {
            let json = try String(contentsOf: url, encoding: .utf8)
            let parsedLayout = try PhysicalLayoutHandle.parse(json: json)
            self.layout = parsedLayout
            self.physicalKeys = parsedLayout.keys()
            self.layoutExtent = parsedLayout.extent()
            self.isBundledLayout = false
            self.rebuildSpokenKeyDescriptions()
            self.statusMessage = openingStatus()
        } catch let error as KeyloomError {
            statusMessage = report(error.userMessage)
        } catch {
            statusMessage = report(error.localizedDescription)
        }
    }

    public func save() {
        guard let session else { return }
        guard commitBindingField() else { return }

        guard let url = currentFileURL else {
            showFileExporter = true
            return
        }

        let accessed = url.startAccessingSecurityScopedResource()
        defer {
            if accessed { url.stopAccessingSecurityScopedResource() }
        }

        do {
            try session.sourceBytes().write(to: url, options: .atomic)
            session.markSaved()
            syncDerivedState()
            statusMessage = "Saved"
        } catch {
            let prefix = selectedKeyIndex.map { "\(keyPlace(index: $0)): " } ?? ""
            statusMessage = report("\(prefix)Save failed: \(error.localizedDescription). The file was not written.")
        }
    }

    public func handleExportResult(_ result: Result<URL, Error>) {
        guard let session else { return }
        switch result {
        case let .success(url):
            currentFileURL = url
            documentTitle = url.lastPathComponent
            session.markSaved()
            syncDerivedState()
            statusMessage = "Saved"
        case let .failure(error):
            statusMessage = report("Save failed: \(error.localizedDescription). The file was not written.")
        }
    }

    // MARK: - Selection & Navigation

    public func selectKey(_ index: Int) {
        guard let session else { return }

        if pencilToolMode == .stampTransparent {
            selectKeyAndStampTransparent(index)
            return
        }

        guard session.binding(layer: UInt32(activeLayerIndex), index: UInt32(index)) != nil else {
            statusMessage = report("No binding on this layer")
            return
        }

        guard commitBindingField() else { return }

        selectedKeyIndex = index
        selectedModifiers = []
        bindingFieldText = session.binding(layer: UInt32(activeLayerIndex), index: UInt32(index)) ?? ""
    }

    private func selectKeyAndStampTransparent(_ index: Int) {
        guard let session else { return }
        guard session.binding(layer: UInt32(activeLayerIndex), index: UInt32(index)) != nil else {
            statusMessage = report("No binding on this layer")
            return
        }
        guard commitBindingField() else { return }
        selectedKeyIndex = index
        selectedModifiers = []
        applyBinding("&trans")
    }

    public func selectPreviousKey() {
        moveSelection(forward: false)
    }

    public func selectNextKey() {
        moveSelection(forward: true)
    }

    private func moveSelection(forward: Bool) {
        let indexes = bindingIndexesOnActiveLayer()
        guard let target = neighborIndex(in: indexes, current: selectedKeyIndex, forward: forward) else {
            selectedKeyIndex = nil
            statusMessage = report("No binding on this layer")
            return
        }
        selectKey(target)
    }

    // MARK: - Binding Editing & Search

    @discardableResult
    public func commitBindingField() -> Bool {
        guard let session, let index = selectedKeyIndex else { return true }
        do {
            let changed = try session.replaceBinding(
                layer: UInt32(activeLayerIndex),
                index: UInt32(index),
                newText: bindingFieldText
            )
            syncDerivedState()
            rejectedBindingMessage = nil
            if changed {
                statusMessage = report("Edited")
            }
            return true
        } catch let error as KeyloomError {
            if case let .Edit(kind, _) = error, kind == .outOfRange {
                return true
            }
            let message = report("\(keyPlace(index: index)): \(error.userMessage). The file was not written.")
            rejectedBindingMessage = message
            statusMessage = message
            return false
        } catch {
            statusMessage = report("\(keyPlace(index: index)): \(error.localizedDescription). The file was not written.")
            return false
        }
    }

    public func dismissRejectedBinding() {
        rejectedBindingMessage = nil
    }

    public func applyFirstSearchMatch() {
        guard let first = searchMatches.first else {
            statusMessage = report("No matching key")
            return
        }
        applyBinding(first.binding)
    }

    public func applySearchMatch(at index: Int) {
        guard index >= 0, index < searchMatches.count else { return }
        applyBinding(searchMatches[index].binding)
    }

    public func applyBinding(_ binding: String) {
        guard selectedKeyIndex != nil else {
            statusMessage = report("Select a key first")
            return
        }
        bindingFieldText = binding
        _ = commitBindingField()
    }

    public func requestSearchFocus() {
        searchFocusToken += 1
    }

    public func requestOpenKeymap() {
        openKeymapToken += 1
    }

    public func requestImportLayout() {
        importLayoutToken += 1
    }

    public func reportOpenFailure(_ error: Error) {
        statusMessage = report("Could not open file: \(error.localizedDescription)")
    }

    // MARK: - Modifier Row

    public func toggleModifier(_ index: UInt32) {
        if selectedModifiers.contains(index) {
            selectedModifiers.remove(index)
        } else {
            selectedModifiers.insert(index)
        }
    }

    public func applyModifierStyle(_ style: FfiModifierStyle) {
        guard let session else { return }
        guard let index = selectedKeyIndex else {
            statusMessage = report("Select a key first")
            return
        }
        guard commitBindingField() else { return }

        do {
            let outcome = try session.applyModifier(
                layer: UInt32(activeLayerIndex),
                index: UInt32(index),
                modifierIndices: selectedModifiers.sorted(),
                style: style
            )
            syncDerivedState()
            switch outcome {
            case let .wrote(note):
                statusMessage = report(note ?? "Edited")
                refreshSelectedBindingText()
            case let .kept(reason):
                statusMessage = report(reason)
            }
        } catch let error as KeyloomError {
            statusMessage = report(error.userMessage)
        } catch {
            statusMessage = report(error.localizedDescription)
        }
    }

    // MARK: - Layers

    public func selectLayer(_ index: Int) {
        guard index >= 0, index < layers.count else { return }
        guard commitBindingField() else { return }

        activeLayerIndex = index
        selectedKeyIndex = nil
        quickPreview = nil
        selectedModifiers = []
        bindingFieldText = ""
        layerNameFieldText = layers[index].displayName ?? ""
        syncDerivedState()
    }

    public func fillCurrentLayer(from sourceIndex: Int) {
        guard let session else { return }
        guard commitBindingField() else { return }

        do {
            let notice = try session.fillLayer(
                target: UInt32(activeLayerIndex),
                source: UInt32(sourceIndex)
            )
            syncDerivedState()
            refreshSelectedBindingText()
            statusMessage = report(notice.warning ?? "Edited")
        } catch let error as KeyloomError {
            statusMessage = report(error.userMessage)
        } catch {
            statusMessage = report(error.localizedDescription)
        }
    }

    public func renameCurrentLayer() {
        guard let session else { return }
        guard commitBindingField() else { return }

        do {
            try session.renameLayer(
                layer: UInt32(activeLayerIndex),
                displayName: layerNameFieldText
            )
            syncDerivedState()
            statusMessage = report("Edited")
        } catch let error as KeyloomError {
            statusMessage = report(error.userMessage)
        } catch {
            statusMessage = report(error.localizedDescription)
        }
    }

    public func clearCurrentLayer(_ blank: FfiBlankBinding) {
        guard let session else { return }
        guard commitBindingField() else { return }

        do {
            let notice = try session.clearLayer(layer: UInt32(activeLayerIndex), blank: blank)
            syncDerivedState()
            refreshSelectedBindingText()
            statusMessage = report(notice.warning ?? "Edited")
        } catch let error as KeyloomError {
            statusMessage = report(error.userMessage)
        } catch {
            statusMessage = report(error.localizedDescription)
        }
    }

    // MARK: - Quick Layouts

    public func previewLetters(_ letters: FfiLetterLayout) {
        guard let session else { return }
        do {
            quickPreview = try session.previewLetters(
                layout: layout,
                layer: UInt32(activeLayerIndex),
                letters: letters
            )
            statusMessage = report("Preview")
        } catch let error as KeyloomError {
            statusMessage = report(error.userMessage)
        } catch {
            statusMessage = report(error.localizedDescription)
        }
    }

    public func previewAltGui() {
        guard let session else { return }
        do {
            quickPreview = try session.previewAltGui(layer: UInt32(activeLayerIndex))
            statusMessage = report("Preview")
        } catch let error as KeyloomError {
            statusMessage = report(error.userMessage)
        } catch {
            statusMessage = report(error.localizedDescription)
        }
    }

    public func previewFunctionRow() {
        guard let session else { return }
        do {
            quickPreview = try session.previewFunctionRow(layer: UInt32(activeLayerIndex))
            statusMessage = report("Preview")
        } catch let error as KeyloomError {
            statusMessage = report(error.userMessage)
        } catch {
            statusMessage = report(error.localizedDescription)
        }
    }

    public func previewTransparent() {
        guard let session else { return }
        do {
            quickPreview = try session.previewTransparent(layer: UInt32(activeLayerIndex))
            statusMessage = report("Preview")
        } catch let error as KeyloomError {
            statusMessage = report(error.userMessage)
        } catch {
            statusMessage = report(error.localizedDescription)
        }
    }

    public func cancelPreview() {
        quickPreview = nil
        statusMessage = report("Canceled")
    }

    public func applyPreview() {
        guard let session, let preview = quickPreview else { return }
        do {
            let changed = try session.applyQuick(layer: UInt32(activeLayerIndex), preview: preview)
            quickPreview = nil
            syncDerivedState()
            refreshSelectedBindingText()
            statusMessage = report(changed ? "Edited" : "Nothing to change")
        } catch let error as KeyloomError {
            statusMessage = report(error.userMessage)
        } catch {
            statusMessage = report(error.localizedDescription)
        }
    }

    // MARK: - History

    public func undo() {
        guard let session else { return }
        do {
            let step = try session.undo()
            syncDerivedState()
            switch step {
            case .restored:
                refreshSelectedBindingText()
                refreshLayerNameText()
                statusMessage = report("Undone")
            case .end:
                statusMessage = report("Nothing to undo")
            }
        } catch let error as KeyloomError {
            statusMessage = report("Undo failed: \(error.userMessage)")
        } catch {
            statusMessage = report("Undo failed: \(error.localizedDescription)")
        }
    }

    public func redo() {
        guard let session else { return }
        do {
            let step = try session.redo()
            syncDerivedState()
            switch step {
            case .restored:
                refreshSelectedBindingText()
                refreshLayerNameText()
                statusMessage = report("Redone")
            case .end:
                statusMessage = report("Nothing to redo")
            }
        } catch let error as KeyloomError {
            statusMessage = report("Redo failed: \(error.userMessage)")
        } catch {
            statusMessage = report("Redo failed: \(error.localizedDescription)")
        }
    }

    // MARK: - Zoom, Guide & Apple Pencil

    public func zoomIn() {
        setZoom(zoomScale * Self.zoomStep)
    }

    public func zoomOut() {
        setZoom(zoomScale / Self.zoomStep)
    }

    public func resetZoom() {
        zoomScale = 1.0
    }

    public func setZoom(_ value: CGFloat) {
        zoomScale = min(max(value, Self.zoomMin), Self.zoomMax)
    }

    public func dismissGuide() {
        showGuide = false
        userDefaults.set(true, forKey: Self.guideDismissedKey)
    }

    public func handlePencilDoubleTap() {
        pencilToolMode = (pencilToolMode == .select) ? .stampTransparent : .select
        statusMessage = report(pencilToolMode.label)
    }

    public func handlePencilSqueeze() {
        showPencilQuickPalette.toggle()
    }

    // MARK: - Helpers

    private func applyLoadedSession(
        _ newSession: KeymapSession,
        layout: PhysicalLayoutHandle,
        bundledLayout: Bool,
        fileURL: URL?,
        title: String
    ) {
        self.session = newSession
        self.layout = layout
        self.physicalKeys = layout.keys()
        self.layoutExtent = layout.extent()
        self.isBundledLayout = bundledLayout
        self.currentFileURL = fileURL
        self.documentTitle = title
        self.activeLayerIndex = 0
        self.selectedKeyIndex = nil
        self.hoveredKeyIndex = nil
        self.bindingFieldText = ""
        self.selectedModifiers = []
        self.quickPreview = nil
        syncDerivedState()
        refreshLayerNameText()
        statusMessage = openingStatus()
    }

    private func syncDerivedState() {
        guard let session else {
            layers = []
            activeLayerBindings = []
            spokenKeyDescriptions = [:]
            canUndo = false
            canRedo = false
            hasUnsavedChanges = false
            return
        }
        layers = session.layers()
        if activeLayerIndex >= layers.count {
            activeLayerIndex = max(0, layers.count - 1)
        }
        activeLayerBindings = session.layerBindings(layer: UInt32(activeLayerIndex))
        rebuildSpokenKeyDescriptions()
        canUndo = session.undoAvailable() > 0
        canRedo = session.redoAvailable() > 0
        hasUnsavedChanges = session.hasUnsavedChanges()
    }

    private func refreshSelectedBindingText() {
        guard let session, let index = selectedKeyIndex else { return }
        bindingFieldText = session.binding(layer: UInt32(activeLayerIndex), index: UInt32(index)) ?? ""
    }

    private func refreshLayerNameText() {
        layerNameFieldText = activeLayer?.displayName ?? ""
    }

    private func refreshSearchMatches() {
        searchMatches = searchActions(query: searchQuery)
    }

    private func loadLayoutNear(keymapURL: URL) throws -> (PhysicalLayoutHandle, Bool) {
        let sibling = keymapURL.deletingLastPathComponent().appendingPathComponent("info.json")
        if FileManager.default.isReadableFile(atPath: sibling.path) {
            let json = try String(contentsOf: sibling, encoding: .utf8)
            return (try PhysicalLayoutHandle.parse(json: json), false)
        }
        return (try PhysicalLayoutHandle.bundledAdv360(), true)
    }

    private func openingStatus() -> String {
        let mismatch = isAlignedWithLayout ? nil : layoutMismatchMessage()
        switch (isBundledLayout, mismatch) {
        case (false, nil):
            return "Open"
        case let (false, mismatch?):
            return mismatch
        case (true, nil):
            return Self.bundledLayoutStatus
        case let (true, mismatch?):
            return "\(Self.bundledLayoutStatus) \(mismatch)"
        }
    }

    private func layoutMismatchMessage() -> String {
        let expected = Int(layout.keyCount())
        let wrong = layers.compactMap { layer -> String? in
            if layer.isEmpty || Int(layer.bindingCount) == expected {
                return nil
            }
            let name = layer.displayName ?? layer.name
            let word = layer.bindingCount == 1 ? "key" : "keys"
            return "\(name) has \(layer.bindingCount) \(word)"
        }
        let expectedWord = expected == 1 ? "key" : "keys"
        return "\(wrong.joined(separator: ", ")). The layout has \(expected) \(expectedWord). The file was not written."
    }

    private func keyPlace(index: Int) -> String {
        let layerName = activeLayer.map { $0.displayName ?? $0.name } ?? "This layer"
        return "\(layerName) key \(index)"
    }

    private func report(_ message: String) -> String {
        guard let session else { return message }
        if !session.hasUnsavedChanges() {
            return message
        }
        return "\(message). \(Self.diskUnchangedSuffix)"
    }

    private func bindingIndexesOnActiveLayer() -> [Int] {
        guard let session else { return [] }
        return (0..<physicalKeys.count).filter {
            session.binding(layer: UInt32(activeLayerIndex), index: UInt32($0)) != nil
        }
    }

    private func neighborIndex(in indexes: [Int], current: Int?, forward: Bool) -> Int? {
        guard !indexes.isEmpty else { return nil }
        guard let current, let position = indexes.firstIndex(of: current) else {
            return forward ? indexes.first : indexes.last
        }
        if forward {
            return position + 1 < indexes.count ? indexes[position + 1] : indexes[position]
        } else {
            return position > 0 ? indexes[position - 1] : indexes[0]
        }
    }
}
