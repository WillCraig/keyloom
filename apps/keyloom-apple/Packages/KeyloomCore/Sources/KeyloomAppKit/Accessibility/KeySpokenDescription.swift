import Foundation

/// Precomputed VoiceOver text for one key on the active layer.
///
/// The canvas builds these once per layer or binding change instead of calling
/// the UniFFI catalog for every visible key on every SwiftUI render, which
/// includes hover changes.
public struct KeySpokenDescription: Equatable, Sendable {
    public let label: String
    public let hint: String

    public init(label: String, hint: String) {
        self.label = label
        self.hint = hint
    }
}
