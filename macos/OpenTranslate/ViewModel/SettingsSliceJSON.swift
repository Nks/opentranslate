import Foundation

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

    static func appSliceJSON(_ app: AppSettings) -> String {
        var shortcuts: [String: Any] = [
            "quickTranslate": app.shortcuts.quickTranslate,
            "openMain": app.shortcuts.openMain,
            "quickTranslateEnabled": app.shortcuts.quickTranslateEnabled,
        ]
        mergeUnknown(into: &shortcuts, from: app.shortcuts.unknown)
        var advanced: [String: Any] = [
            "requestTimeoutMs": app.advanced.requestTimeoutMs,
        ]
        mergeUnknown(into: &advanced, from: app.advanced.unknown)
        var activeProvider: [String: Any] = [
            "providerId": app.activeProvider.providerId ?? NSNull(),
            "sourceSelection": sourceSelectionObject(app.activeProvider.sourceSelection),
            "targetLanguage": app.activeProvider.targetLanguage ?? NSNull(),
        ]
        mergeUnknown(into: &activeProvider, from: app.activeProvider.unknown)
        var slice: [String: Any] = [
            "launchAtStartup": app.launchAtStartup,
            "theme": themeText(app.theme),
            "defaultTargetLanguage": app.defaultTargetLanguage ?? NSNull(),
            "debounceMs": app.debounceMs,
            "historyEnabled": app.historyEnabled,
            "historyRetentionMode": retentionText(app.historyRetentionMode),
            "showTray": app.showTray,
            "closeBehavior": closeBehaviorText(app.closeBehavior),
            "shortcuts": shortcuts,
            "advanced": advanced,
            "activeProvider": activeProvider,
            "targetHistory": app.targetHistory,
        ]
        mergeUnknown(into: &slice, from: app.unknown)
        return renderJSON(slice)
    }

    static func providersPatchJSON(providerId: String, slice: [String: Any]) -> String {
        renderJSON([providerId: slice])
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

    private static func sourceSelectionObject(_ selection: SourceLanguageSelection) -> [String: Any] {
        switch selection {
        case .auto:
            return ["mode": "auto"]
        case .explicit(let code):
            return ["mode": "explicit", "code": code]
        }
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
