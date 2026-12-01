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
        await viewModel.changeEnum(providerId: "google", field: authMode, value: "api-key")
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

    func testReSwitchFailureBecomesToast() async {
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
        core.switchErrors["libre"] = makeCoreError(message: "endpoint must use http or https")
        await viewModel.changeText(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            text: "ftp://nope"
        )
        XCTAssertEqual(bridge.toasts.count, 1)
        XCTAssertTrue(
            bridge.toasts.first?.description.contains("endpoint must use http or https") ?? false
        )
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
        core.switchResponses["libre"] = makeSwitchResponse(
            languages: [makeLanguage(code: "en"), makeLanguage(code: "es")]
        )
        await viewModel.testConnection(providerId: "libre")
        XCTAssertEqual(viewModel.testResult("libre"), "OK \u{2014} 2 languages loaded")
        await viewModel.changeSecret(
            providerId: "libre",
            field: descriptor.secretFields[0],
            text: "k"
        )
        XCTAssertEqual(core.secretsSetCalls.count, 1)
    }

    func testActiveProviderFieldEditPostsChange() async {
        let descriptor = makeDescriptor(
            id: "libre",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (_, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"libre\":{\"endpoint\":\"https://libretranslate.com\"}}",
            activeId: "libre"
        )
        let counter = NotificationCenterCounter()
        let token = NotificationCenter.default.addObserver(
            forName: .opentranslateSettingsChanged,
            object: nil,
            queue: nil
        ) { _ in
            counter.bump()
        }
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeText(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            text: "http://localhost:5000"
        )
        XCTAssertEqual(counter.count, 1)
        NotificationCenter.default.removeObserver(token)
    }

    func testInactiveProviderFieldEditDoesNotPost() async {
        let descriptor = makeDescriptor(
            id: "libre",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (_, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"libre\":{\"endpoint\":\"https://libretranslate.com\"}}",
            activeId: "other"
        )
        let counter = NotificationCenterCounter()
        let token = NotificationCenter.default.addObserver(
            forName: .opentranslateSettingsChanged,
            object: nil,
            queue: nil
        ) { _ in
            counter.bump()
        }
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeText(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            text: "http://localhost:5000"
        )
        XCTAssertEqual(counter.count, 0)
        NotificationCenter.default.removeObserver(token)
    }

    func testEnabledTogglePostsEvenOnInactiveProvider() async {
        let descriptor = makeDescriptor(
            id: "libre",
            settingsFields: [
                makeField(key: "enabled", label: "Enable LibreTranslate", type: .boolean)
            ]
        )
        let (_, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"libre\":{\"enabled\":false}}",
            activeId: "other"
        )
        let counter = NotificationCenterCounter()
        let token = NotificationCenter.default.addObserver(
            forName: .opentranslateSettingsChanged,
            object: nil,
            queue: nil
        ) { _ in
            counter.bump()
        }
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeBoolean(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            value: true
        )
        XCTAssertEqual(counter.count, 1)
        NotificationCenter.default.removeObserver(token)
    }
}
