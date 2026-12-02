import Foundation

/// Stable accessibility identifiers shared between SwiftUI views and XCUITests.
///
/// Identifiers intentionally mirror the GPUI headless harness where possible
/// (`key-0`, `layer-0`, `find-key`, `pick-0`, `binding`, `status`, etc.) so
/// parity tests map cleanly across platforms.
public enum AccessibilityID {
    public static let status = "status"
    public static let board = "board"
    public static let undo = "undo"
    public static let redo = "redo"
    public static let save = "save"
    public static let exportCopy = "export-copy"
    public static let openKeymap = "open-keymap"
    public static let openStockSample = "open-stock-sample"
    public static let openMouseSample = "open-mouse-sample"
    public static let importLayout = "import-layout"
    public static let zoomIn = "zoom-in"
    public static let zoomOut = "zoom-out"
    public static let zoomReset = "zoom-reset"
    public static let flashFirmware = "flash-firmware"
    public static let studioStub = "studio-stub"

    public static let findKey = "find-key"
    public static let hint = "hint"
    public static let binding = "binding"
    public static let bindingApply = "binding-apply"
    public static let bindingName = "binding-name"
    public static let bindingDetail = "binding-detail"
    public static let bindingRejectedBanner = "binding-rejected-banner"
    public static let bindingRejectedMessage = "binding-rejected-message"
    public static let bindingRejectedDismiss = "binding-rejected-dismiss"

    public static let zoomLevel = "zoom-level"

    public static let modifierRow = "modifier-row"
    public static let styleTap = "style-tap"
    public static let styleSticky = "style-sticky"
    public static let styleHold = "style-hold"

    public static let layerActions = "layer-actions"
    public static let layerName = "layer-name"
    public static let layerRename = "layer-rename"
    public static let clearTrans = "clear-trans"
    public static let clearNone = "clear-none"

    public static let quickActions = "quick-actions"
    public static let quickQwerty = "quick-qwerty"
    public static let quickDvorak = "quick-dvorak"
    public static let quickColemak = "quick-colemak"
    public static let quickAltGui = "quick-alt-gui"
    public static let quickFn = "quick-fn"
    public static let quickTrans = "quick-trans"
    public static let quickPreview = "quick-preview"
    public static let previewCancel = "preview-cancel"
    public static let previewApply = "preview-apply"

    public static let guide = "guide"
    public static let guideDismiss = "guide-dismiss"

    public static let previousKey = "key-previous"
    public static let nextKey = "key-next"

    public static let flashSheet = "flash-sheet"
    public static let flashRepoField = "flash-repo-field"
    public static let flashBranchField = "flash-branch-field"
    public static let flashPickUF2 = "flash-pick-uf2"
    public static let flashPickDrive = "flash-pick-drive"
    public static let flashWriteButton = "flash-write-button"
    public static let flashClose = "flash-close"

    public static let studioSheet = "studio-sheet"
    public static let studioClose = "studio-close"
    public static let studioUnlockStatus = "studio-unlock-status"

    public static func key(_ index: Int) -> String { "key-\(index)" }
    public static func layer(_ index: Int) -> String { "layer-\(index)" }
    public static func pick(_ index: Int) -> String { "pick-\(index)" }
    public static func modifier(_ keycode: String) -> String { "mod-\(keycode.lowercased())" }
    public static func fillFrom(_ index: Int) -> String { "fill-from-\(index)" }
    public static func previewChange(_ index: Int) -> String { "preview-change-\(index)" }
    public static func previewKeep(_ index: Int) -> String { "preview-keep-\(index)" }
    public static func guideStep(_ step: Int) -> String { "guide-step-\(step)" }
}
