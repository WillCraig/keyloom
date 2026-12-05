import Foundation
import SwiftUI
import UniformTypeIdentifiers

public extension UTType {
    /// ZMK `.keymap` source file (UTF-8 devicetree text).
    static let zmkKeymap = UTType(
        exportedAs: "com.willcraig.keyloom.keymap",
        conformingTo: .plainText
    )

    /// USB Flashing Format (`.uf2`) firmware image for ZMK bootloaders.
    static let uf2Firmware = UTType(
        exportedAs: "com.willcraig.keyloom.uf2",
        conformingTo: .data
    )
}

/// Raw-byte `FileDocument` wrapper used for `.fileExporter` saves so Keyloom
/// writes the exact Rust-spliced UTF-8 bytes with zero reformatting.
public struct KeymapFileDocument: FileDocument {
    public static var readableContentTypes: [UTType] { [.zmkKeymap, .plainText] }
    public static var writableContentTypes: [UTType] { [.zmkKeymap, .plainText] }

    public var data: Data

    public init(data: Data) {
        self.data = data
    }

    public init(source: String) {
        self.data = Data(source.utf8)
    }

    public init(configuration: ReadConfiguration) throws {
        guard let regularContents = configuration.file.regularFileContents else {
            throw CocoaError(.fileReadCorruptFile)
        }
        self.data = regularContents
    }

    public func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper {
        FileWrapper(regularFileWithContents: data)
    }
}
