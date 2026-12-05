import Foundation
import MetricKit
import os

/// First-party Apple MetricKit subscriber for performance and crash diagnostics.
///
/// Keyloom uses zero third-party analytics or crash-reporting SDKs. Payloads
/// delivered by the OS are logged locally via unified logging (`os.Logger`)
/// and summarized in memory for inspection.
public final class DiagnosticsManager: NSObject, MXMetricManagerSubscriber, @unchecked Sendable {
    public static let shared = DiagnosticsManager()

    private let logger = Logger(subsystem: "com.willcraig.keyloom", category: "metrics")
    private let lock = NSLock()
    private var started = false
    private var metricPayloadCount = 0
    private var diagnosticPayloadCount = 0
    private var lastDeliveryDate: Date?

    public struct Summary: Equatable, Sendable {
        public let isActive: Bool
        public let metricPayloadCount: Int
        public let diagnosticPayloadCount: Int
        public let lastDeliveryDate: Date?
    }

    private override init() {
        super.init()
    }

    public func start() {
        lock.lock()
        let shouldStart = !started
        started = true
        lock.unlock()

        guard shouldStart else { return }
        MXMetricManager.shared.add(self)
        logger.info("MetricKit subscriber registered")
    }

    public func stop() {
        lock.lock()
        let shouldStop = started
        started = false
        lock.unlock()

        guard shouldStop else { return }
        MXMetricManager.shared.remove(self)
        logger.info("MetricKit subscriber removed")
    }

    public func summary() -> Summary {
        lock.lock()
        defer { lock.unlock() }
        return Summary(
            isActive: started,
            metricPayloadCount: metricPayloadCount,
            diagnosticPayloadCount: diagnosticPayloadCount,
            lastDeliveryDate: lastDeliveryDate
        )
    }

    #if os(iOS)
    public func didReceive(_ payloads: [MXMetricPayload]) {
        lock.lock()
        metricPayloadCount += payloads.count
        lastDeliveryDate = Date()
        lock.unlock()

        for payload in payloads {
            let begin = payload.timeStampBegin.ISO8601Format()
            let end = payload.timeStampEnd.ISO8601Format()
            logger.info("Received MetricKit metric payload (\(begin, privacy: .public) .. \(end, privacy: .public))")
        }
    }
    #endif

    public func didReceive(_ payloads: [MXDiagnosticPayload]) {
        lock.lock()
        diagnosticPayloadCount += payloads.count
        lastDeliveryDate = Date()
        lock.unlock()

        for payload in payloads {
            let crashes = payload.crashDiagnostics?.count ?? 0
            let hangs = payload.hangDiagnostics?.count ?? 0
            logger.notice("Received MetricKit diagnostic payload (crashes: \(crashes), hangs: \(hangs))")
        }
    }
}
