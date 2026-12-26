#if os(macOS) && !APP_STORE && canImport(Sparkle)
import Foundation
import Observation
import Sparkle

/// Direct-distribution Sparkle 2 updater controller.
/// Completely excluded from Mac App Store (`APP_STORE`) and iOS targets.
/// Note: `isConfigured` verifies that `SUFeedURL` and `SUPublicEDKey` are present;
/// live appcast reachability & update-install verification occur during release publication.
@MainActor
@Observable
final class TonusUpdater {
    static let shared = TonusUpdater()

    @ObservationIgnored private let controller: SPUStandardUpdaterController?
    @ObservationIgnored private var canCheckObservation: NSKeyValueObservation?
    @ObservationIgnored private var autoCheckObservation: NSKeyValueObservation?

    private(set) var canCheckForUpdates = false
    private(set) var isConfigured = false
    private(set) var automaticallyChecksForUpdates = false

    private init() {
        let info = Bundle.main.infoDictionary ?? [:]
        let feedURL = (info["SUFeedURL"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        let publicKey = (info["SUPublicEDKey"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        guard !feedURL.isEmpty, !publicKey.isEmpty else {
            self.controller = nil
            return
        }

        let isUnitTestHost = ProcessInfo.processInfo.environment["XCTestConfigurationFilePath"] != nil
        let ctrl = SPUStandardUpdaterController(
            startingUpdater: !isUnitTestHost,
            updaterDelegate: nil,
            userDriverDelegate: nil
        )
        self.controller = ctrl
        self.isConfigured = true
        self.canCheckForUpdates = ctrl.updater.canCheckForUpdates
        self.automaticallyChecksForUpdates = ctrl.updater.automaticallyChecksForUpdates

        self.canCheckObservation = ctrl.updater.observe(\.canCheckForUpdates, options: [.new]) { [weak self] _, change in
            guard let allowed = change.newValue else { return }
            Task { @MainActor in
                self?.canCheckForUpdates = allowed
            }
        }
        self.autoCheckObservation = ctrl.updater.observe(\.automaticallyChecksForUpdates, options: [.new]) { [weak self] _, change in
            guard let enabled = change.newValue else { return }
            Task { @MainActor in
                self?.automaticallyChecksForUpdates = enabled
            }
        }
    }

    func setAutomaticallyChecksForUpdates(_ enabled: Bool) {
        guard let controller else { return }
        controller.updater.automaticallyChecksForUpdates = enabled
        automaticallyChecksForUpdates = enabled
    }

    func checkForUpdates() {
        controller?.checkForUpdates(nil)
    }
}
#endif
