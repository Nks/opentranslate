import Foundation

enum SettingsAppPatch {
    static func activeProviderJSON(
        providerId: String?,
        source: SourceLanguageSelection,
        target: String?
    ) -> String {
        var sourceObject: [String: Any]
        if case .explicit(let code) = source {
            sourceObject = ["mode": "explicit", "code": code]
        } else {
            sourceObject = ["mode": "auto"]
        }
        var selectionObject: [String: Any] = [
            "sourceSelection": sourceObject,
            "targetLanguage": target ?? NSNull(),
        ]
        selectionObject["providerId"] = providerId ?? NSNull()
        let patch: [String: Any] = ["activeProvider": selectionObject]
        return renderJSONObject(patch)
    }

    static func targetHistoryJSON(_ history: [String]) -> String {
        renderJSONObject(["targetHistory": history])
    }

    static func enabledProviderIds(fromProvidersJSON text: String) -> Set<String> {
        guard let data = text.data(using: .utf8) else {
            return []
        }
        guard
            let object = try? JSONSerialization.jsonObject(with: data),
            let map = object as? [String: Any]
        else {
            return []
        }
        var enabled: Set<String> = []
        for (providerId, slice) in map {
            if let settings = slice as? [String: Any], settings["enabled"] as? Bool == true {
                enabled.insert(providerId)
            }
        }
        return enabled
    }

    static func decodedObject(from json: String) -> [String: Any]? {
        guard let data = json.data(using: .utf8) else {
            return nil
        }
        return (try? JSONSerialization.jsonObject(with: data)) as? [String: Any]
    }

    private static func renderJSONObject(_ object: [String: Any]) -> String {
        let data = try? JSONSerialization.data(
            withJSONObject: object,
            options: [.sortedKeys, .fragmentsAllowed]
        )
        guard let data else {
            return "{}"
        }
        return String(data: data, encoding: .utf8) ?? "{}"
    }
}
