import CoreBluetooth
import Foundation

/// Phase 2 architecture stub for live ZMK Studio editing over CoreBluetooth.
///
/// The Phase 1 Apple app edits `.keymap` files directly and flashes firmware
/// via GitHub Actions + `.uf2` bootloader drives. Phase 2 will connect to
/// ZMK Studio over BLE GATT while keeping the `.keymap` file as the source of
/// truth and refusing to overwrite the final `&studio_unlock` binding.
public enum ZMKStudioGATT {
    /// ZMK Studio BLE GATT Service UUID (per upstream ZMK Studio transport spec).
    public static let serviceUUIDString = "00000000-0196-6107-c967-c5cfb1c2482a"

    /// ZMK Studio BLE RPC Characteristic UUID (read/write/notify framed protobuf).
    public static let rpcCharacteristicUUIDString = "00000001-0196-6107-c967-c5cfb1c2482a"

    public static var serviceUUID: CBUUID {
        CBUUID(string: serviceUUIDString)
    }

    public static var rpcCharacteristicUUID: CBUUID {
        CBUUID(string: rpcCharacteristicUUIDString)
    }
}

public enum StudioConnectionState: Equatable, Sendable {
    case phaseTwoStub
    case bluetoothUnavailable
    case scanning
    case connecting(deviceName: String)
    case locked(deviceName: String)
    case unlocked(deviceName: String)
    case error(String)

    public var label: String {
        switch self {
        case .phaseTwoStub:
            return "Planned for Phase 2 (CoreBluetooth GATT)"
        case .bluetoothUnavailable:
            return "Bluetooth unavailable"
        case .scanning:
            return "Scanning for ZMK Studio keyboard…"
        case let .connecting(deviceName):
            return "Connecting to \(deviceName)…"
        case let .locked(deviceName):
            return "\(deviceName) is locked — press your Studio Unlock chord"
        case let .unlocked(deviceName):
            return "Connected and unlocked: \(deviceName)"
        case let .error(message):
            return message
        }
    }
}

/// Phase 2 transport contract to be implemented with `CBCentralManager` and
/// `CBPeripheralDelegate` once live editing begins.
public protocol ZMKStudioTransport: Sendable {
    var state: StudioConnectionState { get }
    func startScanning() async throws
    func disconnect() async
}

/// Stub transport shipped in Phase 1 so UI surfaces and tests validate the
/// Phase 2 design contract without requesting Bluetooth permissions prematurely.
public struct StubZMKStudioTransport: ZMKStudioTransport {
    public let state: StudioConnectionState = .phaseTwoStub

    public init() {}

    public func startScanning() async throws {
        throw StubError.notImplemented
    }

    public func disconnect() async {}

    public enum StubError: LocalizedError, Equatable, Sendable {
        case notImplemented

        public var errorDescription: String? {
            "Live ZMK Studio editing over CoreBluetooth is planned for Phase 2."
        }
    }
}

/// Safety guardrail shared between Phase 1 inspection and Phase 2 live writes:
/// checks whether the keymap still retains at least one `&studio_unlock` key.
public struct ZMKStudioUnlockAudit: Equatable, Sendable {
    public struct Location: Equatable, Hashable, Sendable {
        public let layerIndex: Int
        public let layerName: String
        public let keyIndex: Int

        public init(layerIndex: Int, layerName: String, keyIndex: Int) {
            self.layerIndex = layerIndex
            self.layerName = layerName
            self.keyIndex = keyIndex
        }
    }

    public let unlockLocations: [Location]

    public var hasUnlockKey: Bool { !unlockLocations.isEmpty }

    public var summary: String {
        if unlockLocations.isEmpty {
            return "No &studio_unlock binding found. Add one before enabling live Studio mode."
        }
        let places = unlockLocations
            .map { "\($0.layerName) key \($0.keyIndex)" }
            .joined(separator: ", ")
        return "Studio unlock present at \(places)."
    }

    public static func audit(
        layers: [(name: String, bindings: [String])]
    ) -> ZMKStudioUnlockAudit {
        var found: [Location] = []
        for (layerIndex, layer) in layers.enumerated() {
            for (keyIndex, binding) in layer.bindings.enumerated() {
                let head = binding
                    .trimmingCharacters(in: .whitespacesAndNewlines)
                    .split(whereSeparator: \.isWhitespace)
                    .first
                if head == "&studio_unlock" {
                    found.append(
                        Location(
                            layerIndex: layerIndex,
                            layerName: layer.name,
                            keyIndex: keyIndex
                        )
                    )
                }
            }
        }
        return ZMKStudioUnlockAudit(unlockLocations: found)
    }
}
