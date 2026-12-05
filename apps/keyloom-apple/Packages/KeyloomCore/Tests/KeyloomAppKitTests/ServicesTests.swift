import Foundation
import KeyloomAppKit
import KeyloomFFI
import XCTest

final class ServicesTests: XCTestCase {
    func testLaunchConfigurationParsing() {
        let config = LaunchConfiguration.parse(arguments: [
            "Keyloom",
            "--uitesting",
            "--fixture=mouse",
            "--keymap-path=/tmp/custom.keymap",
        ])
        XCTAssertTrue(config.isUITesting)
        XCTAssertTrue(config.disableAnimations)
        XCTAssertTrue(config.resetGuide)
        XCTAssertEqual(config.initialFixture, .mouse)
        XCTAssertEqual(config.keymapPath, "/tmp/custom.keymap")
    }

    func testGitHubFirmwareEndpointsAndDecoding() throws {
        let config = GitHubFirmwareConfig(
            repository: "WillCraig/Adv360-Pro-ZMK",
            branch: "V3.0",
            workflowFile: "build.yml"
        )
        XCTAssertEqual(
            config.runsEndpoint()?.absoluteString,
            "https://api.github.com/repos/WillCraig/Adv360-Pro-ZMK/actions/workflows/build.yml/runs?per_page=5"
        )
        XCTAssertEqual(
            config.dispatchEndpoint()?.absoluteString,
            "https://api.github.com/repos/WillCraig/Adv360-Pro-ZMK/actions/workflows/build.yml/dispatches"
        )

        let invalid = GitHubFirmwareConfig(repository: "not-a-repo")
        XCTAssertNil(invalid.runsEndpoint())

        let sampleJSON = """
        {
          "workflow_runs": [
            {
              "id": 42,
              "name": "Build Firmware",
              "status": "completed",
              "conclusion": "success",
              "head_branch": "V3.0",
              "html_url": "https://github.com/WillCraig/Adv360-Pro-ZMK/actions/runs/42",
              "created_at": "2026-12-01T12:00:00Z"
            }
          ]
        }
        """
        let decoded = try JSONDecoder().decode(
            GitHubWorkflowRunsResponse.self,
            from: Data(sampleJSON.utf8)
        )
        XCTAssertEqual(decoded.workflowRuns.count, 1)
        XCTAssertEqual(decoded.workflowRuns[0].id, 42)
        XCTAssertEqual(decoded.workflowRuns[0].conclusion, "success")
    }

    func testUF2ValidationAndBootloaderFlashCopy() throws {
        var validBlock = Data(repeating: 0, count: 512)
        validBlock[0] = 0x55
        validBlock[1] = 0x46
        validBlock[2] = 0x32
        validBlock[3] = 0x0A
        validBlock[4] = 0x57
        validBlock[5] = 0x51
        validBlock[6] = 0x5D
        validBlock[7] = 0x9E

        XCTAssertTrue(BootloaderFlashWriter.isValidUF2(validBlock))
        XCTAssertFalse(BootloaderFlashWriter.isValidUF2(Data("not uf2".utf8)))

        let tempDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("keyloom-uf2-\(UUID().uuidString)", isDirectory: true)
        let driveDir = tempDir.appendingPathComponent("ADV360PRO", isDirectory: true)
        try FileManager.default.createDirectory(at: driveDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let firmwareURL = tempDir.appendingPathComponent("adv360_left.uf2")
        try validBlock.write(to: firmwareURL)

        let writtenURL = try BootloaderFlashWriter.flash(
            firmwareURL: firmwareURL,
            toBootloaderDirectory: driveDir
        )
        XCTAssertEqual(writtenURL.lastPathComponent, "adv360_left.uf2")
        XCTAssertEqual(try Data(contentsOf: writtenURL), validBlock)

        let badURL = tempDir.appendingPathComponent("bad.uf2")
        try Data("garbage".utf8).write(to: badURL)
        XCTAssertThrowsError(
            try BootloaderFlashWriter.flash(firmwareURL: badURL, toBootloaderDirectory: driveDir)
        ) { error in
            XCTAssertEqual(error as? BootloaderFlashError, .invalidUF2Header)
        }
    }

    func testStudioUnlockAuditOnStockKeymap() throws {
        let session = try KeymapSession.parse(source: bundledStockKeymap())
        let layers = session.layers().map { layer in
            (name: layer.displayName ?? layer.name, bindings: session.layerBindings(layer: layer.index))
        }
        let audit = ZMKStudioUnlockAudit.audit(layers: layers)
        XCTAssertTrue(audit.hasUnlockKey)
        XCTAssertEqual(audit.unlockLocations.first?.layerName, "Mod")

        let emptyAudit = ZMKStudioUnlockAudit.audit(layers: [(name: "Base", bindings: ["&kp A"])])
        XCTAssertFalse(emptyAudit.hasUnlockKey)
    }

    func testStudioStubTransportReportsPhaseTwo() async {
        let transport = StubZMKStudioTransport()
        XCTAssertEqual(transport.state, .phaseTwoStub)
        do {
            try await transport.startScanning()
            XCTFail("Expected stub error")
        } catch {
            XCTAssertEqual(error as? StubZMKStudioTransport.StubError, .notImplemented)
        }
    }
}
