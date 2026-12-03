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

extension AppSettings {
    static func defaults() -> AppSettings {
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
                quickTranslateEnabled: true
            ),
            advanced: AdvancedSettings(requestTimeoutMs: 15_000),
            activeProvider: ActiveProviderSelection(
                providerId: nil,
                sourceSelection: .auto,
                targetLanguage: nil
            ),
            targetHistory: []
        )
    }
}

extension AppSettingsPatch {
    static func noChanges() -> AppSettingsPatch {
        AppSettingsPatch(
            launchAtStartup: nil,
            theme: nil,
            defaultTargetLanguage: .keep,
            debounceMs: nil,
            historyEnabled: nil,
            historyRetentionMode: nil,
            showTray: nil,
            closeBehavior: nil,
            shortcuts: nil,
            advanced: nil,
            activeProvider: nil,
            targetHistory: nil
        )
    }

    static func keyed(from app: AppSettings, keys: [AppSettingKey]) -> AppSettingsPatch {
        var patch = AppSettingsPatch.noChanges()
        for key in keys {
            switch key {
            case .theme:
                patch.theme = app.theme
            case .debounceMs:
                patch.debounceMs = app.debounceMs
            case .historyEnabled:
                patch.historyEnabled = app.historyEnabled
            case .historyRetentionMode:
                patch.historyRetentionMode = app.historyRetentionMode
            case .closeBehavior:
                patch.closeBehavior = app.closeBehavior
            case .shortcuts:
                patch.shortcuts = ShortcutsPatch(
                    quickTranslate: app.shortcuts.quickTranslate,
                    openMain: app.shortcuts.openMain,
                    quickTranslateEnabled: app.shortcuts.quickTranslateEnabled
                )
            case .advanced:
                patch.advanced = AdvancedPatch(requestTimeoutMs: app.advanced.requestTimeoutMs)
            }
        }
        return patch
    }

    static func selection(
        providerId: String?,
        source: SourceLanguageSelection,
        target: String?
    ) -> AppSettingsPatch {
        var patch = AppSettingsPatch.noChanges()
        patch.activeProvider = ActiveProviderPatch(
            providerId: ClearableText(textValue: providerId),
            sourceSelection: source,
            targetLanguage: ClearableText(textValue: target)
        )
        return patch
    }

    static func targetHistory(_ history: [String]) -> AppSettingsPatch {
        var patch = AppSettingsPatch.noChanges()
        patch.targetHistory = history
        return patch
    }
}

extension ClearableText {
    init(textValue: String?) {
        if let textValue {
            self = .set(text: textValue)
        } else {
            self = .clear
        }
    }
}
