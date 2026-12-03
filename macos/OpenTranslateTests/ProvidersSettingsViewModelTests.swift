import XCTest

@MainActor
final class ProvidersSettingsViewModelTests: XCTestCase {
    func testDependsOnHidesFieldsUntilTheStoredValueMatches() async {
        let descriptor = makeGoogleLikeDescriptor()
        let (_, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"google\":{\"authMode\":\"service-account\",\"edition\":\"basic\"}}"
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
            providersJSON: "{\"google\":{\"authMode\":\"api-key\",\"edition\":\"advanced\"}}"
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
            providersJSON: "{\"google\":{\"authMode\":\"service-account\"}}"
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
            providersJSON: "{\"google\":{\"enabled\":true,\"authMode\":\"service-account\"}}",
            activeId: "google"
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.snapshotValue.providers =
            "{\"google\":{\"enabled\":true,\"authMode\":\"api-key\"}}"
        await viewModel.changeEnum(providerId: "google", field: authMode, value: "api-key")
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["google"])
        let patch = core.settingsPatches.first { candidate in
            candidate.providers != nil
        }
        let providers = patch?.providers.flatMap { text in
            SettingsSliceJSON.decodedObject(from: text)
        }
        let slice = providers?["google"] as? [String: Any]
        XCTAssertEqual(slice?["authMode"] as? String, "api-key")
        XCTAssertEqual(slice?["enabled"] as? Bool, true)
        XCTAssertNil(patch?.app)
        let selectionPatch = core.settingsPatches.last
        XCTAssertNil(selectionPatch?.providers)
        XCTAssertEqual(core.settingsPatches.count, 2)
    }

    func testInactiveProviderChangeDoesNotSwitch() async {
        let descriptor = makeDescriptor(
            id: "libre",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"libre\":{\"endpoint\":\"https://libretranslate.com\"}}",
            activeId: "other"
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeText(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            text: "http://localhost:5000"
        )
        XCTAssertEqual(core.switchCalls, [])
        XCTAssertEqual(core.settingsPatches.count, 1)
    }

    func testReSwitchFailureShowsProviderBanner() async {
        let descriptor = makeDescriptor(
            id: "libre",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"libre\":{\"endpoint\":\"https://libretranslate.com\"}}",
            activeId: "libre"
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        let failure = makeCoreError(message: "endpoint must use http or https")
        core.switchErrors["libre"] = failure
        core.snapshotValue.providers = "{\"libre\":{\"endpoint\":\"ftp://nope\"}}"
        await viewModel.changeText(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            text: "ftp://nope"
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(bridge.session.providerError, formattedError(failure).short)
        XCTAssertEqual(bridge.session.providerErrorDetail, formattedError(failure).detail)
        XCTAssertNil(bridge.alertNotice)
    }

    func testNumberValueAndChangeUseDoubles() async {
        let descriptor = makeDescriptor(
            id: "libre",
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
            providersJSON: "{\"libre\":{\"requestTimeoutMs\":15000}}"
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        XCTAssertEqual(viewModel.numberValue(providerId: "libre", field: field), 15000)
        await viewModel.changeNumber(providerId: "libre", field: field, value: 2000)
        let providers = core.settingsPatches.last?.providers.flatMap { text in
            SettingsSliceJSON.decodedObject(from: text)
        }
        let slice = providers?["libre"] as? [String: Any]
        XCTAssertEqual(slice?["requestTimeoutMs"] as? Double, 2000)
    }

    func testProviderSaveRetryReachesCoreAndSuccessClearsNote() async {
        let descriptor = makeDescriptor(
            id: "libre",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"libre\":{\"endpoint\":\"https://libretranslate.com\"}}"
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.settingsUpdateError = makeBlockError(unreadable: false)
        await viewModel.changeText(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            text: "https://other"
        )
        XCTAssertTrue(bridge.isReadOnly)
        core.settingsUpdateError = nil
        await viewModel.changeText(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            text: "https://fixed"
        )
        XCTAssertNil(bridge.readOnlyNote)
        XCTAssertEqual(core.settingsPatches.count, 2)
    }

    func testConnectionAndSecretsRunWhileTheCoreRefusesWrites() async {
        let descriptor = makeDescriptor(
            id: "libre",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")],
            secretFields: [makeSecretField()]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"libre\":{\"endpoint\":\"https://libretranslate.com\"}}"
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.settingsUpdateError = makeBlockError(unreadable: true)
        await viewModel.changeText(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            text: "https://other"
        )
        XCTAssertTrue(bridge.isReadOnly)
        core.providerChecks.responses["libre"] = makeProviderCheckResponse(languageCount: 2)
        await viewModel.testConnection(providerId: "libre")
        XCTAssertEqual(viewModel.testResult("libre"), "OK \u{2014} 2 languages loaded")
        await viewModel.changeSecret(
            providerId: "libre",
            field: descriptor.secretFields[0],
            text: "k"
        )
        XCTAssertEqual(core.secretsSetCalls.count, 1)
    }

    func testActiveProviderFieldEditReloadsSession() async {
        let descriptor = makeDescriptor(
            id: "libre",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"libre\":{\"endpoint\":\"https://libretranslate.com\"}}",
            activeId: "libre"
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.snapshotValue.app.debounceMs = 900
        await viewModel.changeText(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            text: "http://localhost:5000"
        )
        XCTAssertEqual(bridge.session.debounceNanoseconds, 900_000_000)
    }

    func testInactiveProviderFieldEditAdoptsSnapshotButNeverSwitches() async {
        let descriptor = makeDescriptor(
            id: "libre",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"libre\":{\"endpoint\":\"https://libretranslate.com\"}}",
            activeId: "other"
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.snapshotValue.app.debounceMs = 900
        await viewModel.changeText(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            text: "http://localhost:5000"
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(bridge.session.debounceNanoseconds, 900_000_000)
        XCTAssertEqual(core.switchCalls, [])
    }

    func testEnabledToggleReloadsProviderListEvenOnInactiveProvider() async {
        let descriptor = makeDescriptor(
            id: "libre",
            settingsFields: [
                makeField(key: "enabled", label: "Enable LibreTranslate", type: .boolean)
            ]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"libre\":{\"enabled\":false}}",
            activeId: "other"
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        XCTAssertFalse(bridge.session.enabledProviderIds.contains("libre"))
        core.snapshotValue.providers = "{\"libre\":{\"enabled\":true}}"
        await viewModel.changeBoolean(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            value: true
        )
        XCTAssertTrue(bridge.session.enabledProviderIds.contains("libre"))
    }
}
