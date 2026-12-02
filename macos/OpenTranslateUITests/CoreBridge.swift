import Foundation

final class NoopCoreEvents: CoreEvents, @unchecked Sendable {
    func applyShortcuts(accelerator: String, enabled: Bool) {}

    func applyTray(showTray: Bool) {}

    func applyCloseBehavior(behavior: String) {}
}

final class CoreBridge: Sendable {
    let dataDirectory: URL

    init(dataDirectory: URL) {
        self.dataDirectory = dataDirectory
    }

    private func openCore() throws -> CoreObject {
        try FileManager.default.createDirectory(
            at: dataDirectory,
            withIntermediateDirectories: true
        )
        #if UITEST_VAULT
        return try CoreObject.newWithTestVault(dataDir: dataDirectory.path, events: NoopCoreEvents())
        #else
        throw ScenarioFailure.gap(
            "runner gap: this UI test build has no in-memory vault core (UITEST_VAULT not compiled)"
        )
        #endif
    }

    func applyProviderPatch(payload: JSONValue, fakeOrigin: String) async throws {
        let binding = BindingFile()
        let patched = binding.rewriteProviderPayload(payload, fakeOrigin: fakeOrigin)
        try await applyRawPatch(patched)
    }

    func applyRawPatch(_ payload: JSONValue) async throws {
        let core = try openCore()
        let appText = payload.object?["app"]?.jsonText
        let providersText = payload.object?["providers"]?.jsonText
        do {
            _ = try await core.settingsUpdate(
                patch: SettingsPatch(app: appText, providers: providersText)
            )
        } catch let failure as CoreError {
            throw ScenarioFailure.appFinding(
                "configure-provider: core rejected the patch (category=\(failure.categoryLabel))"
            )
        }
    }

    func applyEndpoint(origin: String) async throws {
        let payload: JSONValue = .object([
            "providers": .object([
                "libretranslate": .object(["endpoint": .string(origin)]),
            ]),
        ])
        try await applyRawPatch(payload)
    }

    func historyRowCount() async throws -> Int {
        let core = try openCore()
        do {
            let entries = try await core.historyList(
                request: HistoryListRequest(limit: nil, offset: nil)
            )
            return entries.count
        } catch let failure as CoreError {
            throw ScenarioFailure.appFinding(
                "history rows: core read failed (category=\(failure.categoryLabel))"
            )
        }
    }
}

extension CoreError {
    var categoryLabel: String {
        switch self {
        case .NetworkUnavailable:
            return "network-unavailable"
        case .EndpointUnreachable:
            return "endpoint-unreachable"
        case .TlsError:
            return "tls"
        case .AuthenticationFailure:
            return "auth"
        case .UnsupportedLanguage:
            return "unsupported-language"
        case .UnsupportedDocumentType:
            return "unsupported-document-type"
        case .QuotaExceeded:
            return "quota-exceeded"
        case .RateLimited:
            return "rate-limited"
        case .InvalidProviderResponse:
            return "invalid-provider-response"
        case .InternalAppError:
            return "internal-app-error"
        case .Unknown:
            return "unknown"
        }
    }
}
