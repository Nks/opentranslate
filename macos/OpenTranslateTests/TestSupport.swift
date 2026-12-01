import Foundation

func makeLanguage(
    code: String,
    name: String? = nil,
    supportsSource: Bool = true,
    supportsTarget: Bool = true
) -> Language {
    Language(
        code: code,
        name: name ?? code.uppercased(),
        providerCode: code,
        supportsSource: supportsSource,
        supportsTarget: supportsTarget
    )
}

func makeDescriptor(id: String, displayName: String? = nil) -> ProviderDescriptorDto {
    ProviderDescriptorDto(
        id: id,
        displayName: displayName ?? id.capitalized,
        description: "descriptor \(id)",
        settingsFields: [],
        secretFields: []
    )
}

func makeCapabilities(textTranslation: Bool = true) -> ProviderCapabilities {
    ProviderCapabilities(
        textTranslation: textTranslation,
        languageDetection: true,
        supportedLanguagesDiscovery: true,
        documentTranslation: false
    )
}

func makeSwitchResponse(
    languages: [Language] = [],
    capabilities: ProviderCapabilities = makeCapabilities(),
    source: SourceLanguageSelection = .auto,
    target: String? = nil,
    error: String? = nil
) -> ProviderSwitchResponse {
    ProviderSwitchResponse(
        languages: languages,
        capabilities: capabilities,
        selection: Selection(source: source, target: target),
        error: error
    )
}

func makeSelection(
    providerId: String?,
    source: SourceLanguageSelection = .auto,
    target: String? = nil
) -> ActiveProviderSelection {
    ActiveProviderSelection(
        providerId: providerId,
        sourceSelection: source,
        targetLanguage: target,
        unknown: "{}"
    )
}

func makeSnapshot(
    enabled: [String: Bool] = [:],
    active: ActiveProviderSelection = makeSelection(providerId: nil),
    targetHistory: [String] = [],
    debounceMs: Double = 40
) -> SettingsSnapshot {
    var entries: [String] = []
    for (providerId, isProviderEnabled) in enabled.sorted(by: { first, second in
        first.key < second.key
    }) {
        entries.append(
            "\"\(providerId)\":{\"enabled\":\(isProviderEnabled ? "true" : "false")}"
        )
    }
    return SettingsSnapshot(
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
                quickTranslateEnabled: true,
                unknown: "{}"
            ),
            advanced: AdvancedSettings(requestTimeoutMs: 30_000, unknown: "{}"),
            activeProvider: active,
            targetHistory: targetHistory,
            unknown: "{}"
        ),
        providers: "{\(entries.joined(separator: ","))}"
    )
}

func makeOutput(
    translatedText: String,
    detected: String? = nil,
    provider: String = "libretranslate"
) -> TranslationOutput {
    TranslationOutput(
        translatedText: translatedText,
        detectedSourceLanguage: detected,
        provider: provider,
        rawMetadata: nil
    )
}

func makeCoreError(message: String) -> CoreError {
    CoreError.RateLimited(ErrorParts(
        name: "AppError",
        message: message,
        appText: message,
        detail: nil
    ))
}

func waitForPendingWork(nanoseconds: UInt64 = 400_000_000) async {
    try? await Task.sleep(nanoseconds: nanoseconds)
}
