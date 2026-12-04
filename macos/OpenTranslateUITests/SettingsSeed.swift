import Foundation

struct SettingsSeed: Encodable {
    struct App: Encodable {
        var activeProvider: ActiveProvider?
        var targetHistory: [String]?
        var shortcuts: Shortcuts?
    }

    struct Shortcuts: Encodable {
        var quickTranslateEnabled: Bool
    }

    struct ActiveProvider: Encodable {
        var providerId: String?
        var sourceSelection: SourceSelection
        var targetLanguage: String?
    }

    enum SourceSelection: Encodable {
        case auto
        case explicit(code: String)

        func encode(to encoder: Encoder) throws {
            var container = encoder.container(keyedBy: SourceSelectionKey.self)
            switch self {
            case .auto:
                try container.encode("auto", forKey: .mode)
            case let .explicit(code):
                try container.encode("explicit", forKey: .mode)
                try container.encode(code, forKey: .code)
            }
        }

        private enum SourceSelectionKey: String, CodingKey {
            case mode
            case code
        }
    }

    struct Providers: Encodable {
        var libretranslate: LibreTranslate?
    }

    struct LibreTranslate: Encodable {
        var enabled: Bool
        var endpoint: String?
    }

    var schemaVersion: Int
    var app: App?
    var providers: Providers?

    static let quickTranslateDisabled = Shortcuts(quickTranslateEnabled: false)

    static func noProviders() -> SettingsSeed {
        SettingsSeed(
            schemaVersion: 1,
            app: App(activeProvider: nil, targetHistory: nil, shortcuts: quickTranslateDisabled),
            providers: nil
        )
    }

    static func libreTranslateEnabled(endpoint: String) -> SettingsSeed {
        SettingsSeed(
            schemaVersion: 1,
            app: App(activeProvider: nil, targetHistory: nil, shortcuts: quickTranslateDisabled),
            providers: Providers(
                libretranslate: LibreTranslate(enabled: true, endpoint: endpoint)
            )
        )
    }

    static func libreTranslateDisabled(endpoint: String) -> SettingsSeed {
        SettingsSeed(
            schemaVersion: 1,
            app: App(activeProvider: nil, targetHistory: nil, shortcuts: quickTranslateDisabled),
            providers: Providers(
                libretranslate: LibreTranslate(enabled: false, endpoint: endpoint)
            )
        )
    }

    static func libreTranslateActive(
        endpoint: String,
        providerId: String,
        sourceSelection: SourceSelection,
        targetLanguage: String?,
        targetHistory: [String]? = nil
    ) -> SettingsSeed {
        SettingsSeed(
            schemaVersion: 1,
            app: App(
                activeProvider: ActiveProvider(
                    providerId: providerId,
                    sourceSelection: sourceSelection,
                    targetLanguage: targetLanguage
                ),
                targetHistory: targetHistory,
                shortcuts: quickTranslateDisabled
            ),
            providers: Providers(
                libretranslate: LibreTranslate(enabled: true, endpoint: endpoint)
            )
        )
    }

    static func libreHistorySession(endpoint: String, sourceSelection: SourceSelection) -> SettingsSeed {
        libreTranslateActive(
            endpoint: endpoint,
            providerId: "libretranslate",
            sourceSelection: sourceSelection,
            targetLanguage: "ru"
        )
    }
}
