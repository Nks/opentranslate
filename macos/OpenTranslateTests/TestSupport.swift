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

func makeDescriptor(
    id: String,
    displayName: String? = nil,
    settingsFields: [ProviderSettingsField] = [],
    secretFields: [ProviderSecretField] = []
) -> ProviderDescriptorDto {
    ProviderDescriptorDto(
        id: id,
        displayName: displayName ?? id.capitalized,
        description: "descriptor \(id)",
        settingsFields: settingsFields,
        secretFields: secretFields
    )
}

func makeField(
    key: String,
    label: String? = nil,
    type: ProviderFieldType = .string,
    group: ProviderFieldGroup = .general,
    description: String? = nil,
    placeholder: String? = nil,
    enumOptions: [ProviderFieldEnumOption]? = nil,
    dependsOn: ProviderFieldDependency? = nil,
    validate: CredentialProfile? = nil
) -> ProviderSettingsField {
    ProviderSettingsField(
        key: key,
        label: label ?? key,
        description: description,
        placeholder: placeholder,
        type: type,
        enumOptions: enumOptions,
        required: false,
        group: group,
        dependsOn: dependsOn,
        validate: validate
    )
}

func makeSecretField(
    key: String = "apiKey",
    label: String = "API key",
    description: String? = nil,
    placeholder: String? = nil
) -> ProviderSecretField {
    ProviderSecretField(
        key: key,
        label: label,
        description: description,
        placeholder: placeholder,
        required: false
    )
}

func makeEnumOption(value: String, label: String) -> ProviderFieldEnumOption {
    ProviderFieldEnumOption(value: value, label: label)
}

func makeDependency(key: String, equals: String) -> ProviderFieldDependency {
    ProviderFieldDependency(key: key, equals: "\"\(equals)\"")
}

func makeGoogleLikeDescriptor() -> ProviderDescriptorDto {
    makeDescriptor(
        id: "google",
        displayName: "Google Cloud Translation",
        settingsFields: [
            makeField(key: "enabled", label: "Enable Google Cloud Translation", type: .boolean),
            makeField(
                key: "authMode",
                label: "Authentication",
                type: .enum,
                enumOptions: [
                    makeEnumOption(value: "service-account", label: "Service account JSON"),
                    makeEnumOption(value: "api-key", label: "API key (Basic / v2 only)"),
                ]
            ),
            makeField(
                key: "credentialsJsonPath",
                label: "Service account credentials (JSON file)",
                type: .filePath,
                dependsOn: makeDependency(key: "authMode", equals: "service-account"),
                validate: .googleServiceAccount
            ),
            makeField(
                key: "edition",
                label: "API edition",
                type: .enum,
                enumOptions: [
                    makeEnumOption(value: "basic", label: "Basic (v2)"),
                    makeEnumOption(
                        value: "advanced",
                        label: "Advanced (v3) \u{2014} required for documents"
                    ),
                ],
                dependsOn: makeDependency(key: "authMode", equals: "service-account")
            ),
            makeField(
                key: "location",
                label: "Location (Advanced only)",
                dependsOn: makeDependency(key: "edition", equals: "advanced")
            ),
            makeField(
                key: "requestTimeoutMs",
                label: "Request timeout (milliseconds)",
                type: .number,
                group: .advanced
            ),
        ],
        secretFields: [
            makeSecretField(label: "Google Cloud API key", placeholder: "AIza\u{2026}")
        ]
    )
}

@MainActor
func makeProvidersSetup(
    descriptors: [ProviderDescriptorDto],
    providersJSON: String,
    activeId: String? = nil,
    pickerPath: String? = nil
) -> (FakeCore, SettingsDataBridge) {
    let core = FakeCore()
    core.descriptorsValue = descriptors
    core.snapshotValue.providers = providersJSON
    if let activeId {
        core.snapshotValue.app.activeProvider = makeSelection(providerId: activeId)
    }
    let session = ProviderSessionModel(core: core)
    let bridge = SettingsDataBridge(
        core: core,
        picker: StubPicker(path: pickerPath),
        session: session
    )
    return (core, bridge)
}

@MainActor
func makeMainFlow(core: FakeCore) -> (MainViewModel, ProviderSessionModel) {
    let session = ProviderSessionModel(core: core)
    return (MainViewModel(session: session), session)
}

func makeBlockError(unreadable: Bool) -> CoreError {
    let appText = unreadable
        ? "Settings can't be saved: the settings file could not be read."
        : "Settings can't be saved: they were written by a newer version of OpenTranslate."
    let detail = unreadable
        ? "/data/settings.json: PermissionDenied"
        : "schemaVersion 2"
    return CoreError.InternalAppError(ErrorParts(
        name: "AppError",
        message: "\(appText) \(detail)",
        appText: appText,
        detail: detail
    ))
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

func makeProviderCheckResponse(
    languageCount: UInt32 = 0,
    capabilities: ProviderCapabilities = makeCapabilities(),
    error: String? = nil
) -> ProviderCheckResponse {
    ProviderCheckResponse(
        languageCount: languageCount,
        capabilities: capabilities,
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
