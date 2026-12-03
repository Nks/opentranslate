import XCTest

@MainActor
final class ProvidersSettingsViewModelTests: XCTestCase {
    func testDependsOnHidesFieldsUntilTheStoredValueMatches() async {
        let descriptor = makeGoogleLikeDescriptor()
        let (_, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                google: makeGoogleSettings(authMode: .serviceAccount, edition: .basic)
            )
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        let general = viewModel.visibleFields(descriptor, group: .general)
        XCTAssertEqual(
            general.map { field in field.key },
            ["enabled", "authMode", "credentialsJsonPath", "edition"]
        )
    }

    func testApiKeyAuthModeHidesCredentialsAndEditionEvenWhenEditionIsAdvanced() async {
        let descriptor = makeGoogleLikeDescriptor()
        let (_, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                google: makeGoogleSettings(authMode: .apiKey, edition: .advanced)
            )
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        let general = viewModel.visibleFields(descriptor, group: .general)
        XCTAssertEqual(general.map { field in field.key }, ["enabled", "authMode", "location"])
    }

    func testAdvancedFieldsFollowTheirGroup() async {
        let descriptor = makeGoogleLikeDescriptor()
        let (_, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                google: makeGoogleSettings(authMode: .serviceAccount)
            )
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        let advanced = viewModel.visibleFields(descriptor, group: .advanced)
        XCTAssertEqual(advanced.map { field in field.key }, ["requestTimeoutMs"])
    }

    func testTextFieldChangeSavesWholeSliceAndReRunsActiveProvider() async {
        let descriptor = makeGoogleLikeDescriptor()
        let authMode = descriptor.settingsFields[1]
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                google: makeGoogleSettings(enabled: true, authMode: .serviceAccount)
            ),
            activeId: "google"
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.snapshotValue.providers = makeProvidersFile(
            google: makeGoogleSettings(enabled: true, authMode: .apiKey)
        )
        await viewModel.changeEnum(providerId: "google", field: authMode, value: "api-key")
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["google"])
        let patch = core.settingsPatches.first { candidate in
            !candidate.providers.isEmpty
        }
        let values = patch?.providers["google"]?.values
        XCTAssertEqual(values?["authMode"], .text(text: "api-key"))
        XCTAssertEqual(values?["enabled"], .boolean(value: true))
        XCTAssertNil(patch?.app)
        let selectionPatch = core.settingsPatches.last
        XCTAssertTrue(selectionPatch?.providers.isEmpty ?? false)
        XCTAssertEqual(core.settingsPatches.count, 2)
    }

    func testProviderSaveNeverCarriesTheStoredApiKey() async {
        let descriptor = makeGoogleLikeDescriptor()
        let authMode = descriptor.settingsFields[1]
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                google: makeGoogleSettings(
                    enabled: true,
                    authMode: .serviceAccount,
                    apiKey: "test-only-key"
                )
            )
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeEnum(providerId: "google", field: authMode, value: "api-key")
        let values = core.settingsPatches.first?.providers["google"]?.values
        XCTAssertNotNil(values?["authMode"])
        XCTAssertNil(values?["apiKey"])
    }

    func testInactiveProviderChangeDoesNotSwitch() async {
        let descriptor = makeDescriptor(
            id: "libretranslate",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                libretranslate: makeLibreSettings(endpoint: "https://libretranslate.com")
            ),
            activeId: "other"
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeText(
            providerId: "libretranslate",
            field: descriptor.settingsFields[0],
            text: "http://localhost:5000"
        )
        XCTAssertEqual(core.switchCalls, [])
        XCTAssertEqual(core.settingsPatches.count, 1)
    }

    func testReSwitchFailureShowsProviderBanner() async {
        let descriptor = makeDescriptor(
            id: "libretranslate",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                libretranslate: makeLibreSettings(endpoint: "https://libretranslate.com")
            ),
            activeId: "libretranslate"
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        let failure = makeCoreError(message: "endpoint must use http or https")
        core.switchErrors["libretranslate"] = failure
        core.snapshotValue.providers = makeProvidersFile(
            libretranslate: makeLibreSettings(endpoint: "ftp://nope")
        )
        await viewModel.changeText(
            providerId: "libretranslate",
            field: descriptor.settingsFields[0],
            text: "ftp://nope"
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(bridge.session.providerError, formattedError(failure).short)
        XCTAssertEqual(bridge.session.providerErrorDetail, formattedError(failure).detail)
        XCTAssertNil(bridge.alertNotice)
    }

    func testNumberValueAndChangeUseWholeNumbers() async {
        let descriptor = makeDescriptor(
            id: "libretranslate",
            settingsFields: [
                makeField(
                    key: "requestTimeoutMs",
                    label: "Request timeout (milliseconds)",
                    type: .number,
                    group: .advanced
                ),
            ]
        )
        let field = descriptor.settingsFields[0]
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                libretranslate: makeLibreSettings(requestTimeoutMs: 15_000)
            )
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        XCTAssertEqual(viewModel.numberValue(providerId: "libretranslate", field: field), 15_000)
        await viewModel.changeNumber(providerId: "libretranslate", field: field, value: 2000)
        let values = core.settingsPatches.last?.providers["libretranslate"]?.values
        XCTAssertEqual(values?["requestTimeoutMs"], .number(value: 2000))
    }

    func testProviderSaveRetryReachesCoreAndSuccessClearsNote() async {
        let descriptor = makeDescriptor(
            id: "libretranslate",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                libretranslate: makeLibreSettings(endpoint: "https://libretranslate.com")
            )
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.settingsUpdateError = makeBlockError(unreadable: false)
        await viewModel.changeText(
            providerId: "libretranslate",
            field: descriptor.settingsFields[0],
            text: "https://other"
        )
        XCTAssertTrue(bridge.isReadOnly)
        core.settingsUpdateError = nil
        await viewModel.changeText(
            providerId: "libretranslate",
            field: descriptor.settingsFields[0],
            text: "https://fixed"
        )
        XCTAssertNil(bridge.readOnlyNote)
        XCTAssertEqual(core.settingsPatches.count, 2)
    }

    func testConnectionAndSecretsRunWhileTheCoreRefusesWrites() async {
        let descriptor = makeDescriptor(
            id: "libretranslate",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")],
            secretFields: [makeSecretField()]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                libretranslate: makeLibreSettings(endpoint: "https://libretranslate.com")
            )
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.settingsUpdateError = makeBlockError(unreadable: true)
        await viewModel.changeText(
            providerId: "libretranslate",
            field: descriptor.settingsFields[0],
            text: "https://other"
        )
        XCTAssertTrue(bridge.isReadOnly)
        core.providerChecks.responses["libretranslate"] = makeProviderCheckResponse(
            languageCount: 2
        )
        await viewModel.testConnection(providerId: "libretranslate")
        XCTAssertEqual(viewModel.testResult("libretranslate"), "OK \u{2014} 2 languages loaded")
        await viewModel.changeSecret(
            providerId: "libretranslate",
            field: descriptor.secretFields[0],
            text: "k"
        )
        XCTAssertEqual(core.secretsSetCalls.count, 1)
    }

    func testProviderNumberStepperRangeMatchesTheCoreBounds() {
        XCTAssertEqual(ProvidersSettingsViewModel.numberFieldRange.lowerBound, 1)
        XCTAssertEqual(ProvidersSettingsViewModel.numberFieldRange.upperBound, UInt32.max)
        XCTAssertFalse(ProvidersSettingsViewModel.numberFieldRange.contains(0))
        XCTAssertTrue(ProvidersSettingsViewModel.numberFieldRange.contains(1))
    }

}
