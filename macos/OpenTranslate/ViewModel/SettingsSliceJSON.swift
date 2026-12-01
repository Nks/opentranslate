import Foundation

enum AppSettingKey: String {
    case theme
    case debounceMs
    case historyEnabled
    case historyRetentionMode
    case closeBehavior
    case shortcuts
    case advanced
}

enum SettingsFieldValue: Equatable {
    case string(String)
    case number(Double)
    case bool(Bool)

    var jsonObject: Any {
        switch self {
        case .string(let text):
            return text
        case .number(let value):
            return NSNumber(value: value)
        case .bool(let value):
            return NSNumber(value: value)
        }
    }
}

enum SettingsSliceJSON {
    static func defaultAppSettings() -> AppSettings {
        AppSettings(
            launchAtStartup: false,
            theme: .system,
            defaultTargetLanguage: nil,
            debounceMs: 350,
            historyEnabled: true,
            historyRetentionMode: .forever,
            showTray: true,
            closeBehavior: .ask,
            shortcuts: ShortcutsSettings(
                quickTranslate: "CommandOrControl+C+C",
                openMain: "CommandOrControl+Shift+T",
                quickTranslateEnabled: true,
                unknown: "{}"
            ),
            advanced: AdvancedSettings(requestTimeoutMs: 15_000, unknown: "{}"),
            activeProvider: ActiveProviderSelection(
                providerId: nil,
                sourceSelection: .auto,
                targetLanguage: nil,
                unknown: "{}"
            ),
            targetHistory: [],
            unknown: "{}"
        )
    }

    static func themeText(_ theme: Theme) -> String {
        switch theme {
        case .system:
            return "system"
        case .light:
            return "light"
        case .dark:
            return "dark"
        }
    }

    static func retentionText(_ mode: HistoryRetentionMode) -> String {
        switch mode {
        case .forever:
            return "forever"
        case .last30Days:
            return "last-30-days"
        case .last100Entries:
            return "last-100-entries"
        }
    }

    static func closeBehaviorText(_ behavior: CloseBehavior) -> String {
        switch behavior {
        case .ask:
            return "ask"
        case .hide:
            return "hide"
        case .quit:
            return "quit"
        }
    }

    static func appPatchJSON(_ app: AppSettings, keys: [AppSettingKey]) -> String {
        var patch: [String: Any] = [:]
        for key in keys {
            patch[key.rawValue] = patchValue(for: key, in: app)
        }
        return renderJSON(patch)
    }

    private static func patchValue(for key: AppSettingKey, in app: AppSettings) -> Any {
        switch key {
        case .theme:
            return themeText(app.theme)
        case .debounceMs:
            return app.debounceMs
        case .historyEnabled:
            return app.historyEnabled
        case .historyRetentionMode:
            return retentionText(app.historyRetentionMode)
        case .closeBehavior:
            return closeBehaviorText(app.closeBehavior)
        case .shortcuts:
            return shortcutsObject(app.shortcuts)
        case .advanced:
            return advancedObject(app.advanced)
        }
    }

    private static func shortcutsObject(_ shortcuts: ShortcutsSettings) -> [String: Any] {
        var object: [String: Any] = [
            "quickTranslate": shortcuts.quickTranslate,
            "openMain": shortcuts.openMain,
            "quickTranslateEnabled": shortcuts.quickTranslateEnabled,
        ]
        mergeUnknown(into: &object, from: shortcuts.unknown)
        return object
    }

    private static func advancedObject(_ advanced: AdvancedSettings) -> [String: Any] {
        var object: [String: Any] = [
            "requestTimeoutMs": advanced.requestTimeoutMs,
        ]
        mergeUnknown(into: &object, from: advanced.unknown)
        return object
    }

    static func providersPatchJSON(providerId: String, slice: [String: Any]) -> String {
        providersPatchJSON(for: [providerId: slice])
    }

    static func providersPatchJSON(for slices: [String: [String: Any]]) -> String {
        renderJSON(slices.mapValues { slice in slice as Any })
    }

    static func parseProviderSlices(from providersJSON: String) -> [String: [String: Any]] {
        guard let object = decodedObject(from: providersJSON) else {
            return [:]
        }
        var slices: [String: [String: Any]] = [:]
        for (providerId, value) in object {
            if let slice = value as? [String: Any] {
                slices[providerId] = slice
            } else if value is NSNull {
                slices[providerId] = [:]
            }
        }
        return slices
    }

    static func decodedObject(from json: String) -> [String: Any]? {
        guard let data = json.data(using: .utf8),
              let object = try? JSONSerialization.jsonObject(with: data)
        else {
            return nil
        }
        return object as? [String: Any]
    }

    static func displayText(_ value: Any?) -> String {
        if let text = value as? String {
            return text
        }
        if let number = value as? NSNumber {
            return number.stringValue
        }
        return ""
    }

    static func booleanValue(_ value: Any?) -> Bool {
        (value as? NSNumber)?.boolValue ?? false
    }

    static func dependsOnMatches(
        storedValue: Any?,
        dependency: ProviderFieldDependency
    ) -> Bool {
        guard let storedValue,
              let equals = try? JSONSerialization.jsonObject(
                  with: Data(dependency.equals.utf8),
                  options: [.allowFragments]
              )
        else {
            return false
        }
        return canonicalText(storedValue) == canonicalText(equals)
    }

    private static func canonicalText(_ value: Any) -> String {
        guard JSONSerialization.isValidJSONObject([value]),
              let data = try? JSONSerialization.data(
                  withJSONObject: [value],
                  options: [.sortedKeys]
              ),
              let text = String(data: data, encoding: .utf8)
        else {
            return ""
        }
        return text
    }

    private static func mergeUnknown(into slice: inout [String: Any], from unknown: String) {
        guard let object = decodedObject(from: unknown) else {
            return
        }
        for (key, value) in object where slice[key] == nil {
            slice[key] = value
        }
    }

    private static func renderJSON(_ object: Any) -> String {
        let data = try? JSONSerialization.data(
            withJSONObject: object,
            options: [.sortedKeys]
        )
        guard let data else {
            return "{}"
        }
        return String(data: data, encoding: .utf8) ?? "{}"
    }
}
