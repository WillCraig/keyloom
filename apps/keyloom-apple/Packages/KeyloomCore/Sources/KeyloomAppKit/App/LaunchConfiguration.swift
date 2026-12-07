import Foundation

/// Deterministic startup configuration parsed from process launch arguments.
///
/// XCUITests pass `--uitesting --disable-animations --fixture=stock` so tests
/// never rely on wall-clock sleeps, file pickers, or persisted preferences.
public struct LaunchConfiguration: Equatable, Sendable {
    public enum InitialFixture: String, Equatable, Sendable {
        case stock
        case mouse
    }

    public let isUITesting: Bool
    public let disableAnimations: Bool
    public let resetGuide: Bool
    public let initialFixture: InitialFixture?
    public let keymapPath: String?

    public init(
        isUITesting: Bool = false,
        disableAnimations: Bool = false,
        resetGuide: Bool = false,
        initialFixture: InitialFixture? = nil,
        keymapPath: String? = nil
    ) {
        self.isUITesting = isUITesting
        self.disableAnimations = disableAnimations
        self.resetGuide = resetGuide
        self.initialFixture = initialFixture
        self.keymapPath = keymapPath
    }

    public static var current: LaunchConfiguration {
        parse(arguments: ProcessInfo.processInfo.arguments)
    }

    public static func parse(arguments: [String]) -> LaunchConfiguration {
        let isUITesting = arguments.contains("--uitesting")
        let disableAnimations = arguments.contains("--disable-animations") || isUITesting
        let resetGuide = arguments.contains("--reset-guide") || isUITesting

        var fixture: InitialFixture?
        var keymapPath: String?

        for argument in arguments {
            if let value = argument.stripPrefix("--fixture=") {
                fixture = InitialFixture(rawValue: value.lowercased())
            } else if let value = argument.stripPrefix("--keymap-path=") {
                if !value.isEmpty {
                    keymapPath = value
                }
            }
        }

        return LaunchConfiguration(
            isUITesting: isUITesting,
            disableAnimations: disableAnimations,
            resetGuide: resetGuide,
            initialFixture: fixture,
            keymapPath: keymapPath
        )
    }
}

private extension String {
    func stripPrefix(_ prefix: String) -> String? {
        guard hasPrefix(prefix) else { return nil }
        return String(dropFirst(prefix.count))
    }
}
