import Foundation

struct SettingsSaveItems: Equatable, Sendable {
    var appKeys: [AppSettingKey] = []
    var providerIds: Set<String> = []
}

struct SettingsNotice: Equatable {
    var title: String
    var message: String
}

enum SettingsResetResult: Equatable, Sendable {
    case applied
    case refused(String)
}

enum SettingsSaveOutcome: Equatable, Sendable {
    case saved
    case refused(message: String)
    case readOnly(message: String)
    case skipped
}

struct SettingsPendingSaves {
    private(set) var appKeys: [AppSettingKey] = []
    private(set) var providerIds: Set<String> = []

    var hasWaiting: Bool {
        !appKeys.isEmpty || !providerIds.isEmpty
    }

    func mergedAppKeys(_ keys: [AppSettingKey]) -> [AppSettingKey] {
        var merged: [AppSettingKey] = []
        for key in keys + appKeys where !merged.contains(key) {
            merged.append(key)
        }
        return merged
    }

    mutating func clear() {
        appKeys = []
        providerIds = []
    }

    mutating func settle(sent: SettingsSaveItems) {
        appKeys.removeAll { sentKey in
            sent.appKeys.contains(sentKey)
        }
        providerIds.subtract(sent.providerIds)
    }

    mutating func retain(sent: SettingsSaveItems) {
        for key in sent.appKeys where !appKeys.contains(key) {
            appKeys.append(key)
        }
        providerIds.formUnion(sent.providerIds)
    }
}

@MainActor
final class SettingsWriteChain {
    private var lastWrite: Task<Void, Never>?

    func run<Result: Sendable>(
        _ write: @escaping @Sendable @MainActor () async -> Result
    ) async -> Result {
        let previous = lastWrite
        let link = Task { @MainActor in
            await previous?.value
            return await write()
        }
        lastWrite = Task { _ = await link.value }
        return await link.value
    }
}
