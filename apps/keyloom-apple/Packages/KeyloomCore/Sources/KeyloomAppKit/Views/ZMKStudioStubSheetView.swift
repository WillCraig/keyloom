import SwiftUI

/// Phase 2 design stub sheet for ZMK Studio live wireless editing over CoreBluetooth.
public struct ZMKStudioStubSheetView: View {
    @Environment(\.dismiss) private var dismiss
    let store: EditorStore
    private let transport = StubZMKStudioTransport()

    public init(store: EditorStore) {
        self.store = store
    }

    public var body: some View {
        let audit = store.studioUnlockAudit()
        let diagnostics = DiagnosticsManager.shared.summary()

        NavigationStack {
            Form {
                Section("Phase 2: Live Editing over CoreBluetooth") {
                    LabeledContent("Status", value: transport.state.label)
                    LabeledContent("GATT Service UUID", value: ZMKStudioGATT.serviceUUIDString)
                    LabeledContent("RPC Characteristic", value: ZMKStudioGATT.rpcCharacteristicUUIDString)

                    Text("Live ZMK Studio editing over CoreBluetooth is designed for Phase 2. Keyloom will keep your .keymap file as the source of truth and synchronize changes without losing comments or #include directives.")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }

                Section("Unlock Chord Safety Guardrail") {
                    HStack(spacing: 10) {
                        Image(systemName: audit.hasUnlockKey ? "checkmark.shield.fill" : "exclamationmark.triangle.fill")
                            .foregroundStyle(audit.hasUnlockKey ? .green : .orange)
                            .accessibilityHidden(true)
                        Text(audit.summary)
                            .font(.callout)
                            .accessibilityIdentifier(AccessibilityID.studioUnlockStatus)
                    }
                }

                Section("Diagnostics (First-Party Apple MetricKit)") {
                    LabeledContent("MetricKit Active", value: diagnostics.isActive ? "Yes" : "Paused in UI Tests")
                    LabeledContent("Metric Payloads", value: "\(diagnostics.metricPayloadCount)")
                    LabeledContent("Diagnostic Payloads", value: "\(diagnostics.diagnosticPayloadCount)")
                }
            }
            .navigationTitle("ZMK Studio (Phase 2)")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Done") {
                        dismiss()
                    }
                    .accessibilityIdentifier(AccessibilityID.studioClose)
                }
            }
        }
        .frame(minWidth: 480, minHeight: 420)
        .accessibilityIdentifier(AccessibilityID.studioSheet)
    }
}
