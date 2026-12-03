import Foundation

func makeSelection(
    providerId: String?,
    source: SourceLanguageSelection = .auto,
    target: String? = nil
) -> ActiveProviderSelection {
    ActiveProviderSelection(
        providerId: providerId,
        sourceSelection: source,
        targetLanguage: target
    )
}

func makeGoogleSettings(
    enabled: Bool = false,
    authMode: GoogleAuthMode = .serviceAccount,
    projectId: String = "",
    credentialsJsonPath: String = "",
    apiKey: String? = nil,
    edition: GoogleEdition = .basic,
    location: String? = nil,
    requestTimeoutMs: UInt32 = 30_000
) -> GoogleSettings {
    GoogleSettings(
        enabled: enabled,
        authMode: authMode,
        projectId: projectId,
        credentialsJsonPath: credentialsJsonPath,
        apiKey: apiKey,
        edition: edition,
        location: location,
        requestTimeoutMs: requestTimeoutMs
    )
}

func makeLibreSettings(
    enabled: Bool = false,
    endpoint: String = "",
    apiKey: String? = nil,
    requestTimeoutMs: UInt32 = 30_000,
    allowSelfSignedTls: Bool = false
) -> LibreSettings {
    LibreSettings(
        enabled: enabled,
        endpoint: endpoint,
        apiKey: apiKey,
        requestTimeoutMs: requestTimeoutMs,
        allowSelfSignedTls: allowSelfSignedTls
    )
}

func makeProvidersFile(
    google: GoogleSettings = makeGoogleSettings(),
    libretranslate: LibreSettings = makeLibreSettings()
) -> ProvidersFile {
    ProvidersFile(google: google, libretranslate: libretranslate)
}

func makeSnapshot(
    enabled: [String: Bool] = [:],
    active: ActiveProviderSelection = makeSelection(providerId: nil),
    targetHistory: [String] = [],
    debounceMs: UInt32 = 40
) -> SettingsSnapshot {
    SettingsSnapshot(
        app: AppSettings(
            launchAtStartup: false,
            theme: .system,
            defaultTargetLanguage: nil,
            debounceMs: debounceMs,
            historyEnabled: true,
            historyRetentionMode: .forever,
            showTray: true,
            closeBehavior: .ask,
            shortcuts: ShortcutsSettings(
                quickTranslate: "CommandOrControl+C+C",
                openMain: "CommandOrControl+Shift+T",
                quickTranslateEnabled: true
            ),
            advanced: AdvancedSettings(requestTimeoutMs: 30_000),
            activeProvider: active,
            targetHistory: targetHistory
        ),
        providers: makeProvidersFile(
            google: makeGoogleSettings(enabled: enabled[ProviderFormValues.googleId] ?? false),
            libretranslate: makeLibreSettings(
                enabled: enabled[ProviderFormValues.libretranslateId] ?? false
            )
        )
    )
}

func sentAppKeys(of patch: AppSettingsPatch?) -> Set<AppSettingKey> {
    guard let patch else {
        return []
    }
    var keys: Set<AppSettingKey> = []
    if patch.theme != nil {
        keys.insert(.theme)
    }
    if patch.debounceMs != nil {
        keys.insert(.debounceMs)
    }
    if patch.historyEnabled != nil {
        keys.insert(.historyEnabled)
    }
    if patch.historyRetentionMode != nil {
        keys.insert(.historyRetentionMode)
    }
    if patch.closeBehavior != nil {
        keys.insert(.closeBehavior)
    }
    if patch.shortcuts != nil {
        keys.insert(.shortcuts)
    }
    if patch.advanced != nil {
        keys.insert(.advanced)
    }
    return keys
}
