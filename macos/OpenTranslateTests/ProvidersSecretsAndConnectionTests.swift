import XCTest

@MainActor
final class ProvidersSecretsAndConnectionTests: XCTestCase {
    func testConnectionSuccessShowsGreenOkText() async {
        let descriptor = makeDescriptor(id: "libre")
        let (core, bridge) = makeProvidersSetup(descriptors: [descriptor], providersJSON: "{}")
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.providerChecks.responses["libre"] = makeProviderCheckResponse(languageCount: 2)
        await viewModel.testConnection(providerId: "libre")
        XCTAssertEqual(
            viewModel.testResult("libre"),
            "OK \u{2014} 2 languages loaded"
        )
        XCTAssertTrue(viewModel.isTestResultGreen(providerId: "libre"))
        XCTAssertNil(viewModel.testingProviderId)
        XCTAssertEqual(core.providerChecks.calls, ["libre"])
        XCTAssertEqual(core.switchCalls, [])
    }

    func testConnectionInBandErrorShowsRawTextInRed() async {
        let descriptor = makeDescriptor(id: "libre")
        let (core, bridge) = makeProvidersSetup(descriptors: [descriptor], providersJSON: "{}")
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.providerChecks.responses["libre"] = makeProviderCheckResponse(
            error: "could not reach the endpoint"
        )
        await viewModel.testConnection(providerId: "libre")
        XCTAssertEqual(viewModel.testResult("libre"), "could not reach the endpoint")
        XCTAssertFalse(viewModel.isTestResultGreen(providerId: "libre"))
    }

    func testConnectionRejectionShowsThrownMessage() async {
        let descriptor = makeDescriptor(id: "libre")
        let (core, bridge) = makeProvidersSetup(descriptors: [descriptor], providersJSON: "{}")
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.providerChecks.errors["libre"] = makeCoreError(message: "unknown provider \"ghost\"")
        await viewModel.testConnection(providerId: "libre")
        XCTAssertEqual(viewModel.testResult("libre"), "unknown provider \"ghost\"")
        XCTAssertNil(viewModel.testingProviderId)
    }

    func testEverySecretKeystrokeSetsTheWholeValue() async {
        let descriptor = makeDescriptor(id: "libre", secretFields: [makeSecretField()])
        let secret = descriptor.secretFields[0]
        let (core, bridge) = makeProvidersSetup(descriptors: [descriptor], providersJSON: "{}")
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeSecret(providerId: "libre", field: secret, text: "a")
        await viewModel.changeSecret(providerId: "libre", field: secret, text: "ab")
        await viewModel.changeSecret(providerId: "libre", field: secret, text: "abc")
        XCTAssertEqual(core.secretsSetCalls.map { request in request.secret }, ["a", "ab", "abc"])
        XCTAssertEqual(viewModel.secretText(providerId: "libre", field: secret), "abc")
    }

    func testEmptySecretSavesRemoveTheStoredKey() async {
        let descriptor = makeDescriptor(id: "libre", secretFields: [makeSecretField()])
        let secret = descriptor.secretFields[0]
        let (core, bridge) = makeProvidersSetup(descriptors: [descriptor], providersJSON: "{}")
        core.secretPresenceOverrides["libre"] = true
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        XCTAssertEqual(viewModel.secretStored(descriptor), true)
        await viewModel.changeSecret(providerId: "libre", field: secret, text: "abc")
        await viewModel.changeSecret(providerId: "libre", field: secret, text: "")
        XCTAssertEqual(core.secretsSetCalls.last?.secret, "")
        XCTAssertEqual(core.secretsSetCalls.count, 2)
    }

    func testEphemeralVaultShowsTheSessionNote() async {
        let descriptor = makeDescriptor(id: "libre", secretFields: [makeSecretField()])
        let (core, bridge) = makeProvidersSetup(descriptors: [descriptor], providersJSON: "{}")
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.secretsSetResponse = SecretsSetResponse(stored: true, ephemeral: true)
        await viewModel.changeSecret(
            providerId: "libre",
            field: descriptor.secretFields[0],
            text: "k"
        )
        XCTAssertTrue(viewModel.vaultNoteVisible(providerId: "libre"))
    }

    func testEphemeralVaultNoteMatchesTheOwnerStatement() {
        XCTAssertEqual(
            ProvidersSettingsViewModel.ephemeralVaultNote,
            "The key is kept only until you quit, because no system keychain was found."
        )
    }

    func testSecretFailureBecomesAlert() async {
        let descriptor = makeDescriptor(id: "libre", secretFields: [makeSecretField()])
        let (core, bridge) = makeProvidersSetup(descriptors: [descriptor], providersJSON: "{}")
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.secretsSetError = makeCoreError(message: "vault encrypt failed")
        await viewModel.changeSecret(
            providerId: "libre",
            field: descriptor.secretFields[0],
            text: "k"
        )
        XCTAssertEqual(bridge.alertNotice?.title, "Error")
        XCTAssertTrue(
            bridge.alertNotice?.message.contains("vault encrypt failed") ?? false
        )
        XCTAssertEqual(bridge.session.surfacedFailures.count, 1)
        XCTAssertNil(bridge.session.providerError)
    }

    func testRepeatedSecretFailuresShowOneAlertWithTheNewestText() async {
        let descriptor = makeDescriptor(id: "libre", secretFields: [makeSecretField()])
        let secret = descriptor.secretFields[0]
        let (core, bridge) = makeProvidersSetup(descriptors: [descriptor], providersJSON: "{}")
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.secretsSetError = makeCoreError(message: "vault encrypt failed")
        await viewModel.changeSecret(providerId: "libre", field: secret, text: "k")
        XCTAssertEqual(bridge.alertPresentations, 1)
        XCTAssertEqual(
            bridge.alertNotice?.message,
            "[rate_limited] AppError: vault encrypt failed"
        )
        core.secretsSetError = makeCoreError(message: "vault locked")
        await viewModel.changeSecret(providerId: "libre", field: secret, text: "kk")
        XCTAssertEqual(bridge.alertPresentations, 1)
        XCTAssertEqual(bridge.alertNotice?.message, "[rate_limited] AppError: vault locked")
        XCTAssertEqual(bridge.session.surfacedFailures.count, 2)
        bridge.dismissAlert()
        XCTAssertNil(bridge.alertNotice)
        core.secretsSetError = makeCoreError(message: "vault gone")
        await viewModel.changeSecret(providerId: "libre", field: secret, text: "kkk")
        XCTAssertEqual(bridge.alertPresentations, 2)
        XCTAssertEqual(bridge.alertNotice?.message, "[rate_limited] AppError: vault gone")
    }

    func testInBandErrorTextStartingWithOKIsNotGreen() async {
        let descriptor = makeDescriptor(id: "libre")
        let (core, bridge) = makeProvidersSetup(descriptors: [descriptor], providersJSON: "{}")
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.providerChecks.responses["libre"] = makeProviderCheckResponse(
            error: "OK but the endpoint refuses"
        )
        await viewModel.testConnection(providerId: "libre")
        XCTAssertEqual(viewModel.testResult("libre"), "OK but the endpoint refuses")
        XCTAssertFalse(viewModel.isTestResultGreen(providerId: "libre"))
    }

    func testThrownErrorTextStartingWithOKIsNotGreen() async {
        let descriptor = makeDescriptor(id: "libre")
        let (core, bridge) = makeProvidersSetup(descriptors: [descriptor], providersJSON: "{}")
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.providerChecks.errors["libre"] = makeCoreError(message: "OK-ish failure")
        await viewModel.testConnection(providerId: "libre")
        XCTAssertEqual(viewModel.testResult("libre"), "OK-ish failure")
        XCTAssertFalse(viewModel.isTestResultGreen(providerId: "libre"))
    }

    func testBrowseStoresAcceptedPathAfterCoreValidation() async {
        let descriptor = makeGoogleLikeDescriptor()
        let fileField = descriptor.settingsFields[2]
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"google\":{\"authMode\":\"service-account\"}}",
            pickerPath: "/tmp/key.json"
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.pickFileResponder = { path, _ in
            .success(PickFileResponse(
                filePath: path,
                validation: PickFileValidation(ok: true, error: nil)
            ))
        }
        await viewModel.browse(providerId: "google", field: fileField)
        XCTAssertEqual(core.pickFileCalls, ["/tmp/key.json"])
        XCTAssertEqual(core.pickFileProfiles, [.googleServiceAccount])
        let providers = core.settingsPatches.last?.providers.flatMap { text in
            SettingsSliceJSON.decodedObject(from: text)
        }
        let slice = providers?["google"] as? [String: Any]
        XCTAssertEqual(slice?["credentialsJsonPath"] as? String, "/tmp/key.json")
    }

    func testRejectedFileShowsFieldErrorAndStoresNothing() async {
        let descriptor = makeGoogleLikeDescriptor()
        let fileField = descriptor.settingsFields[2]
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"google\":{\"authMode\":\"service-account\"}}",
            pickerPath: "/tmp/not-json.txt"
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.pickFileResponder = { path, _ in
            .success(PickFileResponse(
                filePath: path,
                validation: PickFileValidation(ok: false, error: "File is not valid JSON.")
            ))
        }
        await viewModel.browse(providerId: "google", field: fileField)
        XCTAssertEqual(
            viewModel.fileError(providerId: "google", field: fileField),
            "File is not valid JSON."
        )
        XCTAssertEqual(core.settingsPatches.count, 0)
    }

    func testMissingValidationErrorFallsBackToGenericText() async {
        let descriptor = makeGoogleLikeDescriptor()
        let fileField = descriptor.settingsFields[2]
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"google\":{\"authMode\":\"service-account\"}}",
            pickerPath: "/tmp/broken.json"
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.pickFileResponder = { path, _ in
            .success(PickFileResponse(
                filePath: path,
                validation: PickFileValidation(ok: false, error: nil)
            ))
        }
        await viewModel.browse(providerId: "google", field: fileField)
        XCTAssertEqual(
            viewModel.fileError(providerId: "google", field: fileField),
            "File validation failed."
        )
    }

    func testTypedSecretClearedOnReload() async {
        let descriptor = makeDescriptor(id: "libre", secretFields: [makeSecretField()])
        let secret = descriptor.secretFields[0]
        let (core, bridge) = makeProvidersSetup(descriptors: [descriptor], providersJSON: "{}")
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeSecret(providerId: "libre", field: secret, text: "abc")
        XCTAssertEqual(viewModel.secretText(providerId: "libre", field: secret), "abc")
        bridge.markStale()
        await viewModel.reload()
        XCTAssertEqual(viewModel.secretText(providerId: "libre", field: secret), "")
        XCTAssertEqual(core.settingsGetCalls, 2)
    }

    func testClearTypedSecretsDropsTextWithoutNewCoreCalls() async {
        let descriptor = makeDescriptor(id: "libre", secretFields: [makeSecretField()])
        let secret = descriptor.secretFields[0]
        let (core, bridge) = makeProvidersSetup(descriptors: [descriptor], providersJSON: "{}")
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeSecret(providerId: "libre", field: secret, text: "abc")
        viewModel.clearTypedSecrets()
        XCTAssertEqual(viewModel.secretText(providerId: "libre", field: secret), "")
        XCTAssertEqual(core.secretsSetCalls.count, 1)
    }

    func testCancelledPanelChangesNothingAndCallsNoCore() async {
        let descriptor = makeGoogleLikeDescriptor()
        let fileField = descriptor.settingsFields[2]
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"google\":{\"authMode\":\"service-account\"}}",
            pickerPath: nil
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.browse(providerId: "google", field: fileField)
        XCTAssertEqual(core.pickFileCalls.count, 0)
        XCTAssertEqual(core.settingsPatches.count, 0)
        XCTAssertNil(viewModel.fileError(providerId: "google", field: fileField))
    }
}
