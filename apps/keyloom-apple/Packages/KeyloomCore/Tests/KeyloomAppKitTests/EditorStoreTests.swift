import Foundation
import KeyloomAppKit
import KeyloomFFI
import XCTest

@MainActor
final class EditorStoreTests: XCTestCase {
    private func makeStore(fixture: LaunchConfiguration.InitialFixture? = .stock) -> EditorStore {
        let suiteName = "keyloom.tests.\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suiteName)!
        let config = LaunchConfiguration(
            isUITesting: true,
            disableAnimations: true,
            resetGuide: true,
            initialFixture: fixture
        )
        return EditorStore(launchConfiguration: config, userDefaults: defaults)
    }

    func testSelectSearchUndoRedoAndSaveRoundTrip() throws {
        let tempDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("keyloom-swift-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let keymapURL = tempDir.appendingPathComponent("adv360.keymap")
        let original = bundledStockKeymap()
        try Data(original.utf8).write(to: keymapURL)

        let store = makeStore(fixture: nil)
        store.open(url: keymapURL)
        XCTAssertTrue(store.isOpen)
        XCTAssertTrue(store.isAlignedWithLayout)
        XCTAssertEqual(store.layers.count, 8)

        store.selectKey(0)
        XCTAssertEqual(store.selectedKeyIndex, 0)
        XCTAssertEqual(store.bindingFieldText, "&kp EQUAL")
        XCTAssertEqual(store.currentBindingAction?.title, "Equals")

        store.searchQuery = "q"
        XCTAssertEqual(store.searchMatches.first?.title, "Q")
        store.applyFirstSearchMatch()
        XCTAssertEqual(store.bindingFieldText, "&kp Q")
        XCTAssertTrue(store.hasUnsavedChanges)
        XCTAssertTrue(store.statusMessage.contains("Edited"))
        XCTAssertTrue(store.statusMessage.contains(EditorStore.diskUnchangedSuffix))

        store.save()
        XCTAssertEqual(store.statusMessage, "Saved")
        XCTAssertFalse(store.hasUnsavedChanges)
        let savedText = try String(contentsOf: keymapURL, encoding: .utf8)
        XCTAssertTrue(savedText.contains("#include <behaviors.dtsi>"))
        XCTAssertTrue(savedText.contains("#include \"macros.dtsi\""))
        XCTAssertNotEqual(savedText, original)

        store.undo()
        XCTAssertEqual(store.bindingFieldText, "&kp EQUAL")
        XCTAssertTrue(store.canRedo)
        store.save()
        XCTAssertEqual(try String(contentsOf: keymapURL, encoding: .utf8), original)

        store.redo()
        XCTAssertEqual(store.bindingFieldText, "&kp Q")
    }

    func testRejectedBindingNamesKeyAndPreservesBytes() {
        let store = makeStore(fixture: .stock)
        let before = store.session?.source()

        store.selectKey(0)
        store.bindingFieldText = "nope;"
        XCTAssertFalse(store.commitBindingField())
        XCTAssertTrue(store.statusMessage.hasPrefix("Base key 0:"))
        XCTAssertTrue(store.statusMessage.contains("The file was not written."))
        XCTAssertEqual(store.session?.source(), before)

        // The banner mirrors the status text so the UI test can read one element.
        XCTAssertEqual(store.rejectedBindingMessage, store.statusMessage)
        XCTAssertTrue(store.rejectedBindingMessage?.hasPrefix("Base key 0:") == true)

        store.dismissRejectedBinding()
        XCTAssertNil(store.rejectedBindingMessage)
        XCTAssertEqual(store.session?.source(), before)

        // A later accepted edit clears a stale banner.
        store.bindingFieldText = "nope;"
        XCTAssertFalse(store.commitBindingField())
        store.bindingFieldText = "&kp Q"
        XCTAssertTrue(store.commitBindingField())
        XCTAssertNil(store.rejectedBindingMessage)
        XCTAssertTrue(store.statusMessage.contains("Edited"))
    }

    func testSpokenKeyDescriptionsCoverEveryKey() {
        let store = makeStore(fixture: .stock)
        XCTAssertEqual(store.spokenKeyDescriptions.count, store.physicalKeys.count)

        let first = try! XCTUnwrap(store.spokenKeyDescriptions[0])
        XCTAssertTrue(first.label.contains("Key 1"))
        XCTAssertEqual(first.hint, "Binding &kp EQUAL")

        // The descriptions follow the layer, not just the base bindings.
        store.selectLayer(2)
        let fnFirst = try! XCTUnwrap(store.spokenKeyDescriptions[0])
        XCTAssertEqual(fnFirst.hint, "Binding &kp F1")

        // A layer with no bindings still names each key.
        store.selectLayer(4)
        let reserved = try! XCTUnwrap(store.spokenKeyDescriptions[0])
        XCTAssertFalse(reserved.label.isEmpty)
    }

    func testModifierRowTapStickyHoldAndFallback() {
        let store = makeStore(fixture: .stock)
        store.selectKey(15)
        XCTAssertEqual(store.bindingFieldText, "&kp Q")

        // Left Shift (index 0) + Tap
        store.toggleModifier(0)
        store.applyModifierStyle(.tap)
        XCTAssertEqual(store.bindingFieldText, "&kp LS(Q)")
        store.undo()

        // Two modifiers + Sticky falls back to Tap with note
        store.toggleModifier(1)
        store.applyModifierStyle(.sticky)
        XCTAssertEqual(store.bindingFieldText, "&kp LS(LC(Q))")
        XCTAssertTrue(store.statusMessage.contains("Sticky is one modifier."))
        store.undo()

        // One modifier + HoldTap
        store.toggleModifier(1)
        store.applyModifierStyle(.holdTap)
        XCTAssertEqual(store.bindingFieldText, "&mt LSHFT Q")
        store.undo()

        // Non-&kp binding stays untouched
        store.selectKey(6)
        XCTAssertEqual(store.bindingFieldText, "&tog 1")
        store.toggleModifier(0)
        store.applyModifierStyle(.tap)
        XCTAssertTrue(store.statusMessage.contains("The raw field is the editor for that binding."))
    }

    func testLayerFillRenameClearAndUndo() {
        let store = makeStore(fixture: .stock)
        store.selectLayer(4)
        XCTAssertEqual(store.activeLayer?.isReserved, true)
        XCTAssertEqual(store.layerNameFieldText, "Red")

        store.fillCurrentLayer(from: 0)
        XCTAssertEqual(store.activeLayer?.isReserved, false)
        XCTAssertTrue(store.statusMessage.contains("cannot be reached"))

        store.layerNameFieldText = "Nav"
        store.renameCurrentLayer()
        XCTAssertEqual(store.activeLayer?.displayName, "Nav")

        store.clearCurrentLayer(.trans)
        XCTAssertEqual(store.session?.binding(layer: 4, index: 0), "&trans")

        store.undo()
        XCTAssertEqual(store.session?.binding(layer: 4, index: 0), "&kp EQUAL")
        store.undo()
        XCTAssertEqual(store.activeLayer?.displayName, "Red")
        store.undo()
        XCTAssertEqual(store.activeLayer?.isReserved, true)
    }

    func testQuickLayoutPreviewCancelAndApply() {
        let store = makeStore(fixture: .stock)
        XCTAssertTrue(store.functionRowAvailable)

        store.previewLetters(.colemak)
        let preview = try! XCTUnwrap(store.quickPreview)
        XCTAssertFalse(preview.changes.isEmpty)

        store.cancelPreview()
        XCTAssertNil(store.quickPreview)
        XCTAssertFalse(store.hasUnsavedChanges)

        store.previewAltGui()
        XCTAssertNotNil(store.quickPreview)
        store.applyPreview()
        XCTAssertNil(store.quickPreview)
        XCTAssertTrue(store.hasUnsavedChanges)
        store.undo()
        XCTAssertFalse(store.hasUnsavedChanges)
    }

    func testZoomNavigationGuideAndPencilModes() {
        let store = makeStore(fixture: .stock)
        XCTAssertTrue(store.showGuide)
        store.dismissGuide()
        XCTAssertFalse(store.showGuide)

        store.selectNextKey()
        XCTAssertEqual(store.selectedKeyIndex, 0)
        store.selectNextKey()
        XCTAssertEqual(store.selectedKeyIndex, 1)
        store.selectPreviousKey()
        XCTAssertEqual(store.selectedKeyIndex, 0)

        for _ in 0..<10 { store.zoomIn() }
        XCTAssertEqual(store.zoomScale, EditorStore.zoomMax, accuracy: 0.001)
        for _ in 0..<10 { store.zoomOut() }
        XCTAssertEqual(store.zoomScale, EditorStore.zoomMin, accuracy: 0.001)
        store.resetZoom()
        XCTAssertEqual(store.zoomScale, 1.0, accuracy: 0.001)

        XCTAssertEqual(store.pencilToolMode, .select)
        store.handlePencilDoubleTap()
        XCTAssertEqual(store.pencilToolMode, .stampTransparent)
        store.selectKey(0)
        XCTAssertEqual(store.session?.binding(layer: 0, index: 0), "&trans")

        store.handlePencilSqueeze()
        XCTAssertTrue(store.showPencilQuickPalette)
    }
}
