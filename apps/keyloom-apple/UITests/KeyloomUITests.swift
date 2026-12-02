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

    private func launchApp(extraArguments: [String] = ["--fixture=stock"]) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["--uitesting", "--disable-animations", "--reset-guide"] + extraArguments
        app.launch()
        return app
    }

    private func waitAndActivate(_ element: XCUIElement, file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertTrue(element.waitForExistence(timeout: timeout), "Missing element \(element)", file: file, line: line)
        #if os(macOS)
        element.click()
        #else
        element.tap()
        #endif
    }

    func testWelcomeScreenOpensStockSample() {
        let app = launchApp(extraArguments: [])
        let openSample = app.buttons["open-stock-sample"]
        waitAndActivate(openSample)

        XCTAssertTrue(app.buttons["key-0"].waitForExistence(timeout: timeout))
        XCTAssertTrue(app.buttons["key-75"].exists)
        XCTAssertFalse(app.buttons["key-76"].exists)
    }

    func testSelectKeySearchApplyUndoAndRedo() {
        let app = launchApp()

        waitAndActivate(app.buttons["key-0"])

        let bindingField = app.textFields["binding"]
        XCTAssertTrue(bindingField.waitForExistence(timeout: timeout))
        XCTAssertEqual(bindingField.value as? String, "&kp EQUAL")

        let searchField = app.textFields["find-key"]
        waitAndActivate(searchField)
        searchField.typeText("q\r")

        let bindingUpdated = NSPredicate(format: "value == %@", "&kp Q")
        expectation(for: bindingUpdated, evaluatedWith: bindingField)
        waitForExpectations(timeout: timeout)

        waitAndActivate(app.buttons["undo"])
        let bindingRestored = NSPredicate(format: "value == %@", "&kp EQUAL")
        expectation(for: bindingRestored, evaluatedWith: bindingField)
        waitForExpectations(timeout: timeout)

        waitAndActivate(app.buttons["redo"])
        expectation(for: bindingUpdated, evaluatedWith: bindingField)
        waitForExpectations(timeout: timeout)
    }

    func testModifierRowAppliesAndUndoesBinding() {
        let app = launchApp()

        waitAndActivate(app.buttons["key-15"])
        let bindingField = app.textFields["binding"]
        XCTAssertTrue(bindingField.waitForExistence(timeout: timeout))
        XCTAssertEqual(bindingField.value as? String, "&kp Q")

        waitAndActivate(app.buttons["mod-lshft"])
        waitAndActivate(app.buttons["style-tap"])

        let shifted = NSPredicate(format: "value == %@", "&kp LS(Q)")
        expectation(for: shifted, evaluatedWith: bindingField)
        waitForExpectations(timeout: timeout)

        waitAndActivate(app.buttons["undo"])
        let plain = NSPredicate(format: "value == %@", "&kp Q")
        expectation(for: plain, evaluatedWith: bindingField)
        waitForExpectations(timeout: timeout)
    }

    func testLayerFillRenameClearAndUndo() {
        let app = launchApp()

        waitAndActivate(app.buttons["layer-4"])
        waitAndActivate(app.buttons["fill-from-0"])

        let status = app.staticTexts["status"]
        XCTAssertTrue(status.waitForExistence(timeout: timeout))
        XCTAssertTrue(status.label.contains("cannot be reached"))

        let clearTrans = app.buttons["clear-trans"]
        waitAndActivate(clearTrans)

        waitAndActivate(app.buttons["undo"])
        waitAndActivate(app.buttons["undo"])
        XCTAssertTrue(app.buttons["fill-from-0"].waitForExistence(timeout: timeout))
    }

    func testQuickLayoutPreviewCancelAndApply() {
        let app = launchApp()

        waitAndActivate(app.buttons["quick-colemak"])
        XCTAssertTrue(app.buttons["preview-apply"].waitForExistence(timeout: timeout))
        waitAndActivate(app.buttons["preview-cancel"])
        XCTAssertFalse(app.buttons["preview-apply"].exists)

        waitAndActivate(app.buttons["quick-alt-gui"])
        waitAndActivate(app.buttons["preview-apply"])
        XCTAssertTrue(app.buttons["undo"].isEnabled)
    }

    func testGuideDismissAndSheetsOpen() {
        let app = launchApp()

        XCTAssertTrue(app.staticTexts["guide-step-1"].waitForExistence(timeout: timeout))
        waitAndActivate(app.buttons["guide-dismiss"])
        XCTAssertFalse(app.staticTexts["guide-step-1"].exists)

        waitAndActivate(app.buttons["flash-firmware"])
        XCTAssertTrue(app.buttons["flash-close"].waitForExistence(timeout: timeout))
        waitAndActivate(app.buttons["flash-close"])

        waitAndActivate(app.buttons["studio-stub"])
        XCTAssertTrue(app.staticTexts["studio-unlock-status"].waitForExistence(timeout: timeout))
        waitAndActivate(app.buttons["studio-close"])
    }
}
