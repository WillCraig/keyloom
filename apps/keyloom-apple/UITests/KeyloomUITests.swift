import XCTest

/// Deterministic end-to-end XCUITest journeys for Keyloom (macOS & iPadOS).
///
/// Design rules:
/// - Zero `sleep()` calls: every transition uses `waitForExistence(timeout:)`.
/// - Animations are disabled via `--uitesting --disable-animations`.
/// - Stable accessibility identifiers match `AccessibilityID` in `KeyloomAppKit`.
final class KeyloomUITests: XCTestCase {
    private let timeout: TimeInterval = 5.0

    override func setUpWithError() throws {
        continueAfterFailure = false
    }

    @MainActor
    private func launchApp(extraArguments: [String] = ["--fixture=stock"]) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["--uitesting", "--disable-animations", "--reset-guide"] + extraArguments
        app.launch()
        return app
    }

    @MainActor
    private func waitAndActivate(_ element: XCUIElement, file: StaticString = #filePath, line: UInt = #line) {
        let found = element.waitForExistence(timeout: timeout)
        XCTAssertTrue(found, "Missing element \(element)", file: file, line: line)
        #if os(macOS)
        element.click()
        #else
        element.tap()
        #endif
    }

    @MainActor
    func testWelcomeScreenOpensStockSample() {
        let app = launchApp(extraArguments: [])
        let openSample = app.buttons["open-stock-sample"]
        waitAndActivate(openSample)

        let key0Exists = app.buttons["key-0"].waitForExistence(timeout: timeout)
        let key75Exists = app.buttons["key-75"].exists
        let key76Exists = app.buttons["key-76"].exists
        XCTAssertTrue(key0Exists)
        XCTAssertTrue(key75Exists)
        XCTAssertFalse(key76Exists)
    }

    @MainActor
    func testSelectKeySearchApplyUndoAndRedo() {
        let app = launchApp()

        waitAndActivate(app.buttons["key-0"])

        let bindingField = app.textFields["binding"]
        let bindingExists = bindingField.waitForExistence(timeout: timeout)
        let initialValue = bindingField.value as? String
        XCTAssertTrue(bindingExists)
        XCTAssertEqual(initialValue, "&kp EQUAL")

        let searchField = app.textFields["find-key"]
        waitAndActivate(searchField)
        searchField.typeText("q\r")

        let bindingUpdated = NSPredicate(format: "value == %@", "&kp Q")
        let updatedExpectation = expectation(for: bindingUpdated, evaluatedWith: bindingField)
        wait(for: [updatedExpectation], timeout: timeout)

        waitAndActivate(app.buttons["undo"])
        let bindingRestored = NSPredicate(format: "value == %@", "&kp EQUAL")
        let restoredExpectation = expectation(for: bindingRestored, evaluatedWith: bindingField)
        wait(for: [restoredExpectation], timeout: timeout)

        waitAndActivate(app.buttons["redo"])
        let redoneExpectation = expectation(for: bindingUpdated, evaluatedWith: bindingField)
        wait(for: [redoneExpectation], timeout: timeout)
    }

    @MainActor
    func testModifierRowAppliesAndUndoesBinding() {
        let app = launchApp()

        waitAndActivate(app.buttons["key-15"])
        let bindingField = app.textFields["binding"]
        let bindingExists = bindingField.waitForExistence(timeout: timeout)
        let initialValue = bindingField.value as? String
        XCTAssertTrue(bindingExists)
        XCTAssertEqual(initialValue, "&kp Q")

        waitAndActivate(app.buttons["mod-lshft"])
        waitAndActivate(app.buttons["style-tap"])

        let shifted = NSPredicate(format: "value == %@", "&kp LS(Q)")
        let shiftedExpectation = expectation(for: shifted, evaluatedWith: bindingField)
        wait(for: [shiftedExpectation], timeout: timeout)

        waitAndActivate(app.buttons["undo"])
        let plain = NSPredicate(format: "value == %@", "&kp Q")
        let plainExpectation = expectation(for: plain, evaluatedWith: bindingField)
        wait(for: [plainExpectation], timeout: timeout)
    }

    @MainActor
    func testLayerFillRenameClearAndUndo() {
        let app = launchApp()

        waitAndActivate(app.buttons["layer-4"])
        waitAndActivate(app.buttons["fill-from-0"])

        let status = app.staticTexts["status"]
        let statusExists = status.waitForExistence(timeout: timeout)
        let statusLabel = status.label
        XCTAssertTrue(statusExists)
        XCTAssertTrue(statusLabel.contains("cannot be reached"))

        let clearTrans = app.buttons["clear-trans"]
        waitAndActivate(clearTrans)

        waitAndActivate(app.buttons["undo"])
        waitAndActivate(app.buttons["undo"])
        let fillReturned = app.buttons["fill-from-0"].waitForExistence(timeout: timeout)
        XCTAssertTrue(fillReturned)
    }

    @MainActor
    func testQuickLayoutPreviewCancelAndApply() {
        let app = launchApp()

        waitAndActivate(app.buttons["quick-colemak"])
        let previewShown = app.buttons["preview-apply"].waitForExistence(timeout: timeout)
        XCTAssertTrue(previewShown)
        waitAndActivate(app.buttons["preview-cancel"])
        let previewStillVisible = app.buttons["preview-apply"].exists
        XCTAssertFalse(previewStillVisible)

        waitAndActivate(app.buttons["quick-alt-gui"])
        waitAndActivate(app.buttons["preview-apply"])
        let undoEnabled = app.buttons["undo"].isEnabled
        XCTAssertTrue(undoEnabled)
    }

    @MainActor
    func testGuideDismissAndSheetsOpen() {
        let app = launchApp()

        let guideShown = app.staticTexts["guide-step-1"].waitForExistence(timeout: timeout)
        XCTAssertTrue(guideShown)
        waitAndActivate(app.buttons["guide-dismiss"])
        let guideStillVisible = app.staticTexts["guide-step-1"].exists
        XCTAssertFalse(guideStillVisible)

        waitAndActivate(app.buttons["flash-firmware"])
        let flashVisible = app.buttons["flash-close"].waitForExistence(timeout: timeout)
        XCTAssertTrue(flashVisible)
        waitAndActivate(app.buttons["flash-close"])

        waitAndActivate(app.buttons["studio-stub"])
        let studioStatusVisible = app.staticTexts["studio-unlock-status"].waitForExistence(timeout: timeout)
        XCTAssertTrue(studioStatusVisible)
        waitAndActivate(app.buttons["studio-close"])
    }

    /// Waits for `element`'s value to become `value`, or fails the current test.
    ///
    /// The expectation is built and awaited in one `@MainActor` call so nothing
    /// crosses an isolation boundary; bare `waitForExpectations` would send
    /// `self`, which Swift 6 rejects as non-`Sendable`.
    @MainActor
    private func waitForValue(
        _ value: String,
        of element: XCUIElement,
        file: StaticString = #filePath,
        line: UInt = #line
    ) {
        let matched = NSPredicate(format: "value == %@", value)
        let settled = expectation(for: matched, evaluatedWith: element)
        wait(for: [settled], timeout: timeout)
        XCTAssertEqual(element.value as? String, value, file: file, line: line)
    }

    /// Waits for `element`'s label to become `label`, or fails the current test.
    @MainActor
    private func waitForLabel(
        _ label: String,
        of element: XCUIElement,
        file: StaticString = #filePath,
        line: UInt = #line
    ) {
        let matched = NSPredicate(format: "label == %@", label)
        let settled = expectation(for: matched, evaluatedWith: element)
        wait(for: [settled], timeout: timeout)
        XCTAssertEqual(element.label, label, file: file, line: line)
    }

    // MARK: - Arrow-key navigation

    /// Left and Right move between keys with a binding, matching the GPUI editor.
    /// Selecting a key hands focus back to the board, so the arrow that follows
    /// keeps moving instead of being swallowed by the key's button.
    @MainActor
    func testArrowKeysMoveSelectionAcrossKeys() throws {
        #if os(macOS)
        let app = launchApp()

        waitAndActivate(app.buttons["key-0"])
        let bindingField = app.textFields["binding"]
        let bindingExists = bindingField.waitForExistence(timeout: timeout)
        let initialValue = bindingField.value as? String
        XCTAssertTrue(bindingExists)
        XCTAssertEqual(initialValue, "&kp EQUAL")

        app.typeKey(XCUIKeyboardKey.rightArrow, modifierFlags: [])
        waitForValue("&kp N1", of: bindingField)

        app.typeKey(XCUIKeyboardKey.rightArrow, modifierFlags: [])
        waitForValue("&kp N2", of: bindingField)

        app.typeKey(XCUIKeyboardKey.leftArrow, modifierFlags: [])
        waitForValue("&kp N1", of: bindingField)

        app.typeKey(XCUIKeyboardKey.leftArrow, modifierFlags: [])
        waitForValue("&kp EQUAL", of: bindingField)
        #else
        // XCUIKeyboardKey and typeKey(_:modifierFlags:) are macOS/Catalyst only,
        // so an iPadOS test target has no supported way to send an arrow key.
        throw XCTSkip("Hardware arrow keys cannot be typed on iPadOS from XCUITest.")
        #endif
    }

    // MARK: - Rejected raw binding banner

    @MainActor
    func testRejectedRawBindingShowsBannerAndKeepsBytes() {
        let app = launchApp()

        waitAndActivate(app.buttons["key-0"])
        let bindingField = app.textFields["binding"]
        let bindingExists = bindingField.waitForExistence(timeout: timeout)
        let initialValue = bindingField.value as? String
        XCTAssertTrue(bindingExists)
        XCTAssertEqual(initialValue, "&kp EQUAL")

        // Any insertion point still yields a binding containing `;`, which the
        // Rust splicer rejects, so this does not depend on caret placement.
        waitAndActivate(bindingField)
        bindingField.typeText("nope;\r")

        let banner = app.staticTexts["binding-rejected-message"]
        let bannerExists = banner.waitForExistence(timeout: timeout)
        let bannerLabel = banner.label
        XCTAssertTrue(bannerExists)
        XCTAssertTrue(bannerLabel.contains("Base key 0"))
        XCTAssertTrue(bannerLabel.contains("The file was not written."))

        let undo = app.buttons["undo"]
        let undoExists = undo.waitForExistence(timeout: timeout)
        let undoEnabled = undo.isEnabled
        XCTAssertTrue(undoExists)
        XCTAssertFalse(undoEnabled)

        waitAndActivate(app.buttons["binding-rejected-dismiss"])
        let dismissed = NSPredicate(format: "exists == false")
        let dismissal = expectation(for: dismissed, evaluatedWith: banner)
        wait(for: [dismissal], timeout: timeout)
    }

    // MARK: - Zoom bounds

    @MainActor
    func testZoomClampsToMinimumAndMaximum() {
        let app = launchApp()

        let zoomLevel = app.staticTexts["zoom-level"]
        let zoomExists = zoomLevel.waitForExistence(timeout: timeout)
        let initialLabel = zoomLevel.label
        XCTAssertTrue(zoomExists)
        XCTAssertEqual(initialLabel, "Zoom 100 percent")

        let zoomOut = app.buttons["zoom-out"]
        for _ in 0..<8 {
            waitAndActivate(zoomOut)
        }
        waitForLabel("Zoom 50 percent", of: zoomLevel)

        let zoomIn = app.buttons["zoom-in"]
        for _ in 0..<12 {
            waitAndActivate(zoomIn)
        }
        waitForLabel("Zoom 250 percent", of: zoomLevel)
    }

    // MARK: - Mouse-key fixture

    @MainActor
    func testMouseKeyFixtureFnLayerShowsMouseBindings() {
        let app = launchApp(extraArguments: ["--fixture=mouse"])

        let firstKeyExists = app.buttons["key-0"].waitForExistence(timeout: timeout)
        XCTAssertTrue(firstKeyExists)
        waitAndActivate(app.buttons["layer-2"])

        let scrollLeft = app.buttons["key-22"]
        let scrollLeftExists = scrollLeft.waitForExistence(timeout: timeout)
        let scrollLeftLabel = scrollLeft.label
        XCTAssertTrue(scrollLeftExists)
        XCTAssertTrue(scrollLeftLabel.contains("X-64"))

        XCTAssertTrue(app.buttons["key-40"].label.contains("Mb4"))
        XCTAssertTrue(app.buttons["key-53"].label.contains("Mmb"))
        XCTAssertTrue(app.buttons["key-71"].label.contains("Y64"))

        // Selecting a key on the Fn layer reads that layer's binding, not Base.
        waitAndActivate(app.buttons["key-0"])
        let bindingField = app.textFields["binding"]
        let bindingExists = bindingField.waitForExistence(timeout: timeout)
        XCTAssertTrue(bindingExists)
        waitForValue("&kp F1", of: bindingField)
    }
}
