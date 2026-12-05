import SwiftUI
import UniformTypeIdentifiers

/// Firmware build & flash workflow:
/// 1. Trigger or inspect the existing GitHub Actions firmware build workflow.
/// 2. Pick a built `.uf2` image and the keyboard's bootloader drive via the
///    system document picker (security-scoped URLs) and copy the image across.
public struct FirmwareFlashSheetView: View {
    @Environment(\.dismiss) private var dismiss
    @State private var config = GitHubFirmwareConfig()
    @State private var githubToken: String = KeychainTokenStore.load() ?? ""
    @State private var recentRuns: [GitHubWorkflowRun] = []
    @State private var isLoadingRuns = false
    @State private var buildStatus: String = "Check recent builds or trigger GitHub Actions after pushing your saved .keymap."

    private enum FlashPickerKind {
        case uf2
        case drive
    }

    @State private var selectedFirmwareURL: URL?
    @State private var selectedBootloaderDriveURL: URL?
    @State private var activePicker: FlashPickerKind?
    @State private var isPickerPresented = false
    @State private var flashStatus: String = "Select a .uf2 firmware image and the mounted ADV360PRO bootloader drive."

    private let client = GitHubActionsClient()

    private var pickerContentTypes: [UTType] {
        switch activePicker {
        case .drive:
            return [.folder]
        case .uf2, .none:
            return [.uf2Firmware, .data]
        }
    }

    public init() {}

    public var body: some View {
        NavigationStack {
            Form {
                Section("1. Build Firmware via GitHub Actions") {
                    TextField("Repository (owner/repo)", text: $config.repository)
                        .accessibilityIdentifier(AccessibilityID.flashRepoField)
                    TextField("Branch", text: $config.branch)
                        .accessibilityIdentifier(AccessibilityID.flashBranchField)
                    TextField("Workflow file", text: $config.workflowFile)

                    SecureField("GitHub Token (optional for public reads, required to dispatch)", text: $githubToken)
                        .onChange(of: githubToken) { _, newValue in
                            KeychainTokenStore.save(newValue)
                        }

                    HStack(spacing: 12) {
                        Button("Refresh Runs") {
                            Task { await refreshRuns() }
                        }
                        .disabled(isLoadingRuns)

                        Button("Trigger Build") {
                            Task { await triggerBuild() }
                        }
                        .disabled(isLoadingRuns)

                        if let actionsURL = config.actionsPageURL() {
                            Link("Open Actions", destination: actionsURL)
                        }
                    }

                    Text(buildStatus)
                        .font(.footnote)
                        .foregroundStyle(.secondary)

                    ForEach(recentRuns) { run in
                        HStack {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(run.name ?? "Workflow #\(run.id)")
                                    .font(.subheadline.weight(.medium))
                                Text("\(run.status) \(run.conclusion ?? "") • \(run.headBranch ?? "")")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                            Spacer()
                            Link("Artifacts", destination: run.htmlURL)
                                .font(.caption)
                        }
                    }
                }

                Section("2. Flash .uf2 to Bootloader Drive") {
                    Text("Put one Advantage360 Pro half into bootloader mode (Mod + Bootloader key or double-tap reset button), then choose the .uf2 file and mounted ADV360PRO volume.")
                        .font(.footnote)
                        .foregroundStyle(.secondary)

                    HStack {
                        Button("Choose .uf2 Image…") {
                            activePicker = .uf2
                            isPickerPresented = true
                        }
                        .accessibilityIdentifier(AccessibilityID.flashPickUF2)

                        Spacer()

                        Text(selectedFirmwareURL?.lastPathComponent ?? "None selected")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                    }

                    HStack {
                        Button("Choose Bootloader Drive…") {
                            activePicker = .drive
                            isPickerPresented = true
                        }
                        .accessibilityIdentifier(AccessibilityID.flashPickDrive)

                        Spacer()

                        Text(selectedBootloaderDriveURL?.lastPathComponent ?? "None selected")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                    }

                    Button("Write .uf2 to Bootloader Drive") {
                        performFlash()
                    }
                    .buttonStyle(.borderedProminent)
                    .disabled(selectedFirmwareURL == nil || selectedBootloaderDriveURL == nil)
                    .accessibilityIdentifier(AccessibilityID.flashWriteButton)

                    Text(flashStatus)
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
            }
            .navigationTitle("Build & Flash Firmware")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Done") {
                        dismiss()
                    }
                    .accessibilityIdentifier(AccessibilityID.flashClose)
                }
            }
            .fileImporter(
                isPresented: $isPickerPresented,
                allowedContentTypes: pickerContentTypes
            ) { result in
                let kind = activePicker ?? .uf2
                activePicker = nil
                switch (kind, result) {
                case let (.uf2, .success(url)):
                    selectedFirmwareURL = url
                    flashStatus = "Selected firmware: \(url.lastPathComponent)"
                case let (.drive, .success(url)):
                    selectedBootloaderDriveURL = url
                    flashStatus = "Selected bootloader drive: \(url.lastPathComponent)"
                case let (.uf2, .failure(error)):
                    flashStatus = "Could not pick .uf2 file: \(error.localizedDescription)"
                case let (.drive, .failure(error)):
                    flashStatus = "Could not pick bootloader drive: \(error.localizedDescription)"
                }
            }
        }
        .frame(minWidth: 520, minHeight: 520)
        .accessibilityIdentifier(AccessibilityID.flashSheet)
    }

    private func refreshRuns() async {
        isLoadingRuns = true
        defer { isLoadingRuns = false }
        do {
            let runs = try await client.fetchRecentRuns(
                config: config,
                token: githubToken.isEmpty ? nil : githubToken
            )
            recentRuns = runs
            buildStatus = runs.isEmpty ? "No recent workflow runs found." : "Loaded \(runs.count) recent workflow run(s)."
        } catch {
            buildStatus = error.localizedDescription
        }
    }

    private func triggerBuild() async {
        isLoadingRuns = true
        defer { isLoadingRuns = false }
        do {
            try await client.triggerWorkflowDispatch(
                config: config,
                token: githubToken.isEmpty ? nil : githubToken
            )
            buildStatus = "Workflow dispatch accepted on branch \(config.branch). Refresh in a moment to view progress."
        } catch {
            buildStatus = error.localizedDescription
        }
    }

    private func performFlash() {
        guard let firmwareURL = selectedFirmwareURL,
              let driveURL = selectedBootloaderDriveURL
        else { return }
        do {
            let writtenURL = try BootloaderFlashWriter.flash(
                firmwareURL: firmwareURL,
                toBootloaderDirectory: driveURL
            )
            flashStatus = "Wrote \(writtenURL.lastPathComponent). The keyboard half will reboot automatically."
        } catch {
            flashStatus = error.localizedDescription
        }
    }
}
