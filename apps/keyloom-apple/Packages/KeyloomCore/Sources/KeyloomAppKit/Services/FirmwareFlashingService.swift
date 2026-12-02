import Foundation
import Security

/// Configuration for building ZMK firmware through the user's GitHub Actions repository.
public struct GitHubFirmwareConfig: Equatable, Codable, Sendable {
    public var repository: String
    public var branch: String
    public var workflowFile: String

    public init(
        repository: String = "WillCraig/Adv360-Pro-ZMK",
        branch: String = "V3.0",
        workflowFile: String = "build.yml"
    ) {
        self.repository = repository
        self.branch = branch
        self.workflowFile = workflowFile
    }

    public var normalizedOwnerRepo: (owner: String, repo: String)? {
        let trimmed = repository.trimmingCharacters(in: .whitespacesAndNewlines)
        let parts = trimmed.split(separator: "/", omittingEmptySubsequences: true)
        guard parts.count == 2 else { return nil }
        return (String(parts[0]), String(parts[1]))
    }

    public func runsEndpoint() -> URL? {
        guard let (owner, repo) = normalizedOwnerRepo else { return nil }
        let workflow = workflowFile.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !workflow.isEmpty else { return nil }
        var components = URLComponents()
        components.scheme = "https"
        components.host = "api.github.com"
        components.path = "/repos/\(owner)/\(repo)/actions/workflows/\(workflow)/runs"
        components.queryItems = [
            URLQueryItem(name: "per_page", value: "5"),
        ]
        return components.url
    }

    public func dispatchEndpoint() -> URL? {
        guard let (owner, repo) = normalizedOwnerRepo else { return nil }
        let workflow = workflowFile.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !workflow.isEmpty else { return nil }
        var components = URLComponents()
        components.scheme = "https"
        components.host = "api.github.com"
        components.path = "/repos/\(owner)/\(repo)/actions/workflows/\(workflow)/dispatches"
        return components.url
    }

    public func actionsPageURL() -> URL? {
        guard let (owner, repo) = normalizedOwnerRepo else { return nil }
        return URL(string: "https://github.com/\(owner)/\(repo)/actions")
    }
}

public struct GitHubWorkflowRun: Equatable, Identifiable, Decodable, Sendable {
    public let id: Int
    public let name: String?
    public let status: String
    public let conclusion: String?
    public let headBranch: String?
    public let htmlURL: URL
    public let createdAt: String

    enum CodingKeys: String, CodingKey {
        case id
        case name
        case status
        case conclusion
        case headBranch = "head_branch"
        case htmlURL = "html_url"
        case createdAt = "created_at"
    }
}

public struct GitHubWorkflowRunsResponse: Decodable, Sendable {
    public let workflowRuns: [GitHubWorkflowRun]

    enum CodingKeys: String, CodingKey {
        case workflowRuns = "workflow_runs"
    }
}

public enum GitHubFirmwareError: LocalizedError, Equatable, Sendable {
    case invalidRepository
    case missingTokenForDispatch
    case httpStatus(Int)

    public var errorDescription: String? {
        switch self {
        case .invalidRepository:
            return "Enter a GitHub repository in owner/repo format (for example, WillCraig/Adv360-Pro-ZMK)."
        case .missingTokenForDispatch:
            return "A GitHub Personal Access Token (actions:write) is required to trigger a workflow dispatch."
        case let .httpStatus(code):
            return "GitHub API returned HTTP \(code)."
        }
    }
}

/// Minimal `URLSession` client for the existing GitHub Actions firmware build workflow.
public struct GitHubActionsClient: Sendable {
    private let session: URLSession

    public init(session: URLSession = .shared) {
        self.session = session
    }

    public func fetchRecentRuns(
        config: GitHubFirmwareConfig,
        token: String?
    ) async throws -> [GitHubWorkflowRun] {
        guard let url = config.runsEndpoint() else {
            throw GitHubFirmwareError.invalidRepository
        }
        var request = URLRequest(url: url)
        request.setValue("application/vnd.github+json", forHTTPHeaderField: "Accept")
        request.setValue("2022-11-28", forHTTPHeaderField: "X-GitHub-Api-Version")
        if let token, !token.isEmpty {
            request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        }

        let (data, response) = try await session.data(for: request)
        if let http = response as? HTTPURLResponse, !(200...299).contains(http.statusCode) {
            throw GitHubFirmwareError.httpStatus(http.statusCode)
        }
        let decoded = try JSONDecoder().decode(GitHubWorkflowRunsResponse.self, from: data)
        return decoded.workflowRuns
    }

    public func triggerWorkflowDispatch(
        config: GitHubFirmwareConfig,
        token: String?
    ) async throws {
        guard let token, !token.isEmpty else {
            throw GitHubFirmwareError.missingTokenForDispatch
        }
        guard let url = config.dispatchEndpoint() else {
            throw GitHubFirmwareError.invalidRepository
        }
        var request = URLRequest(url: url)
        request.httpMethod = "POST"
        request.setValue("application/vnd.github+json", forHTTPHeaderField: "Accept")
        request.setValue("2022-11-28", forHTTPHeaderField: "X-GitHub-Api-Version")
        request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        let payload = ["ref": config.branch]
        request.httpBody = try JSONEncoder().encode(payload)

        let (_, response) = try await session.data(for: request)
        if let http = response as? HTTPURLResponse, !(200...299).contains(http.statusCode) {
            throw GitHubFirmwareError.httpStatus(http.statusCode)
        }
    }
}

/// First-party Keychain storage for the optional GitHub token used to trigger firmware builds.
public enum KeychainTokenStore {
    private static let service = "com.willcraig.keyloom.github-token"
    private static let account = "default"

    public static func load() -> String? {
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
            kSecReturnData as String: true,
            kSecMatchLimit as String: kSecMatchLimitOne,
        ]
        var result: AnyObject?
        let status = SecItemCopyMatching(query as CFDictionary, &result)
        guard status == errSecSuccess, let data = result as? Data else { return nil }
        return String(data: data, encoding: .utf8)
    }

    @discardableResult
    public static func save(_ token: String) -> Bool {
        delete()
        guard !token.isEmpty else { return true }
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
            kSecValueData as String: Data(token.utf8),
            kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        ]
        return SecItemAdd(query as CFDictionary, nil) == errSecSuccess
    }

    @discardableResult
    public static func delete() -> Bool {
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
        ]
        let status = SecItemDelete(query as CFDictionary)
        return status == errSecSuccess || status == errSecItemNotFound
    }
}

public enum BootloaderFlashError: LocalizedError, Equatable, Sendable {
    case invalidUF2Header
    case emptyFirmware
    case destinationNotDirectory
    case writeFailed(String)

    public var errorDescription: String? {
        switch self {
        case .invalidUF2Header:
            return "The selected file does not start with a valid UF2 magic header."
        case .emptyFirmware:
            return "The selected UF2 file is empty."
        case .destinationNotDirectory:
            return "Choose the bootloader drive folder (for example, ADV360PRO)."
        case let .writeFailed(reason):
            return "Flashing failed: \(reason)"
        }
    }
}

/// Validates and copies a `.uf2` firmware file onto a bootloader volume selected
/// through the system document picker using security-scoped URLs.
public enum BootloaderFlashWriter {
    /// Standard Microsoft UF2 block magic numbers (little-endian):
    /// magicStart0 = 0x0A324655 ("UF2\n"), magicStart1 = 0x9E5D5157.
    private static let magicStart0: [UInt8] = [0x55, 0x46, 0x32, 0x0A]
    private static let magicStart1: [UInt8] = [0x57, 0x51, 0x5D, 0x9E]
    private static let uf2BlockSize = 512

    public static func isValidUF2(_ data: Data) -> Bool {
        guard data.count >= uf2BlockSize, data.count % uf2BlockSize == 0 else {
            return false
        }
        let header0 = Array(data.prefix(4))
        let header1 = Array(data.dropFirst(4).prefix(4))
        return header0 == magicStart0 && header1 == magicStart1
    }

    /// Writes `firmwareURL` into `bootloaderDriveURL` while bracketing both URLs
    /// with security-scoped resource access for iPadOS Files / macOS sandboxed volumes.
    public static func flash(
        firmwareURL: URL,
        toBootloaderDirectory bootloaderDriveURL: URL
    ) throws -> URL {
        let firmwareScoped = firmwareURL.startAccessingSecurityScopedResource()
        defer {
            if firmwareScoped { firmwareURL.stopAccessingSecurityScopedResource() }
        }
        let driveScoped = bootloaderDriveURL.startAccessingSecurityScopedResource()
        defer {
            if driveScoped { bootloaderDriveURL.stopAccessingSecurityScopedResource() }
        }

        let data: Data
        do {
            data = try Data(contentsOf: firmwareURL)
        } catch {
            throw BootloaderFlashError.writeFailed(error.localizedDescription)
        }

        guard !data.isEmpty else {
            throw BootloaderFlashError.emptyFirmware
        }
        guard isValidUF2(data) else {
            throw BootloaderFlashError.invalidUF2Header
        }

        var isDir: ObjCBool = false
        guard FileManager.default.fileExists(atPath: bootloaderDriveURL.path, isDirectory: &isDir),
              isDir.boolValue
        else {
            throw BootloaderFlashError.destinationNotDirectory
        }

        let destinationURL = bootloaderDriveURL.appendingPathComponent(firmwareURL.lastPathComponent)
        do {
            try data.write(to: destinationURL, options: .withoutOverwriting)
        } catch let error as CocoaError where error.code == .fileWriteFileExists {
            do {
                try data.write(to: destinationURL, options: .atomic)
            } catch {
                throw BootloaderFlashError.writeFailed(error.localizedDescription)
            }
        } catch {
            throw BootloaderFlashError.writeFailed(error.localizedDescription)
        }
        return destinationURL
    }
}
