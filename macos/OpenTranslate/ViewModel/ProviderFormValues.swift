import Foundation

enum ProviderFormValues {
    static let googleId = "google"
    static let libretranslateId = "libretranslate"
}

extension ProvidersFile {
    func sliceValues() -> [String: [String: ProviderValue]] {
        [
            ProviderFormValues.googleId: google.sliceValues(),
            ProviderFormValues.libretranslateId: libretranslate.sliceValues(),
        ]
    }

    func enabledProviderIds() -> Set<String> {
        var ids: Set<String> = []
        if google.enabled {
            ids.insert(ProviderFormValues.googleId)
        }
        if libretranslate.enabled {
            ids.insert(ProviderFormValues.libretranslateId)
        }
        return ids
    }
}

extension GoogleSettings {
    func sliceValues() -> [String: ProviderValue] {
        var values: [String: ProviderValue] = [
            "enabled": .boolean(value: enabled),
            "authMode": .text(text: authMode.storageText),
            "projectId": .text(text: projectId),
            "credentialsJsonPath": .text(text: credentialsJsonPath),
            "edition": .text(text: edition.storageText),
            "requestTimeoutMs": .number(value: requestTimeoutMs),
        ]
        if let location {
            values["location"] = .text(text: location)
        }
        return values
    }
}

extension LibreSettings {
    func sliceValues() -> [String: ProviderValue] {
        [
            "enabled": .boolean(value: enabled),
            "endpoint": .text(text: endpoint),
            "requestTimeoutMs": .number(value: requestTimeoutMs),
            "allowSelfSignedTls": .boolean(value: allowSelfSignedTls),
        ]
    }
}

extension GoogleAuthMode {
    var storageText: String {
        switch self {
        case .serviceAccount:
            return "service-account"
        case .apiKey:
            return "api-key"
        }
    }
}

extension GoogleEdition {
    var storageText: String {
        switch self {
        case .basic:
            return "basic"
        case .advanced:
            return "advanced"
        }
    }
}

extension ProviderValue {
    var displayText: String {
        switch self {
        case .text(let text):
            return text
        case .number(let value):
            return String(value)
        case .boolean:
            return ""
        case .clear:
            return ""
        }
    }

    var numberValue: UInt32? {
        if case .number(let value) = self {
            return value
        }
        return nil
    }

    var booleanValue: Bool {
        if case .boolean(let value) = self {
            return value
        }
        return false
    }
}
