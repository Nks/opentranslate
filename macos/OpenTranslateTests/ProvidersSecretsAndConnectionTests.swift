import XCTest

@MainActor
final class ProvidersSecretsAndConnectionTests: XCTestCase {
    func testConnectionSuccessShowsGreenOkText() async {
        let descriptor = makeDescriptor(id: "libretranslate")
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile()
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.providerChecks.responses["libretranslate"] = makeProviderCheckResponse(
            languageCount: 2
        )
        await viewModel.testConnection(providerId: "libretranslate")
        XCTAssertEqual(
            viewModel.testResult("libretranslate"),
            "OK \u{2014} 2 languages loaded"
        )
        XCTAssertTrue(viewModel.isTestResultGreen(providerId: "libretranslate"))
        XCTAssertNil(viewModel.testingProviderId)
        XCTAssertEqual(core.providerChecks.calls, ["libretranslate"])
        XCTAssertEqual(core.switchCalls, [])
    }

    func testConnectionInBandErrorShowsRawTextInRed() async {
        let descriptor = makeDescriptor(id: "libretranslate")
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile()
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.providerChecks.responses["libretranslate"] = makeProviderCheckResponse(
            error: "could not reach the endpoint"
        )
        await viewModel.testConnection(providerId: "libretranslate")
        XCTAssertEqual(viewModel.testResult("libretranslate"), "could not reach the endpoint")
        XCTAssertFalse(viewModel.isTestResultGreen(providerId: "libretranslate"))
    }

    func testConnectionRejectionShowsThrownMessage() async {
        let descriptor = makeDescriptor(id: "libretranslate")
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile()
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.providerChecks.errors["libretranslate"] = makeCoreError(
            message: "unknown provider \"ghost\""
        )
        await viewModel.testConnection(providerId: "libretranslate")
        XCTAssertEqual(viewModel.testResult("libretranslate"), "unknown provider \"ghost\"")
        XCTAssertNil(viewModel.testingProviderId)
    }

    func testEverySecretKeystrokeSetsTheWholeValue() async {
        let descriptor = makeDescriptor(id: "libretranslate", secretFields: [makeSecretField()])
        let secret = descriptor.secretFields[0]
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile()
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeSecret(providerId: "libretranslate", field: secret, text: "a")
        await viewModel.changeSecret(providerId: "libretranslate", field: secret, text: "ab")
        await viewModel.changeSecret(providerId: "libretranslate", field: secret, text: "abc")
        XCTAssertEqual(core.secretsSetCalls.map { request in request.secret }, ["a", "ab", "abc"])
        XCTAssertEqual(viewModel.secretText(providerId: "libretranslate", field: secret), "abc")
    }

    func testEmptySecretSavesRemoveTheStoredKey() async {
        let descriptor = makeDescriptor(id: "libretranslate", secretFields: [makeSecretField()])
        let secret = descriptor.secretFields[0]
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile()
        )
        core.secretPresenceOverrides["libretranslate"] = true
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        XCTAssertEqual(viewModel.secretStored(descriptor), true)
        await viewModel.changeSecret(providerId: "libretranslate", field: secret, text: "abc")
        await viewModel.changeSecret(providerId: "libretranslate", field: secret, text: "")
        XCTAssertEqual(core.secretsSetCalls.last?.secret, "")
        XCTAssertEqual(core.secretsSetCalls.count, 2)
    }

    func testEphemeralVaultShowsTheSessionNote() async {
        let descriptor = makeDescriptor(id: "libretranslate", secretFields: [makeSecretField()])
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile()
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.secretsSetResponse = SecretsSetResponse(stored: true, ephemeral: true)
        await viewModel.changeSecret(
            providerId: "libretranslate",
            field: descriptor.secretFields[0],
            text: "k"
        )
        XCTAssertTrue(viewModel.vaultNoteVisible(providerId: "libretranslate"))
    }

    func testEphemeralVaultNoteMatchesTheOwnerStatement() {
        XCTAssertEqual(
            ProvidersSettingsViewModel.ephemeralVaultNote,
            "The key is kept only until you quit, because no system keychain was found."
        )
    }

    func testSecretFailureBecomesAlert() async {
        let descriptor = makeDescriptor(id: "libretranslate", secretFields: [makeSecretField()])
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile()
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.secretsSetError = makeCoreError(message: "vault encrypt failed")
        await viewModel.changeSecret(
            providerId: "libretranslate",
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
        let descriptor = makeDescriptor(id: "libretranslate", secretFields: [makeSecretField()])
        let secret = descriptor.secretFields[0]
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile()
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.secretsSetError = makeCoreError(message: "vault encrypt failed")
        await viewModel.changeSecret(providerId: "libretranslate", field: secret, text: "k")
        XCTAssertEqual(bridge.alertPresentations, 1)
        XCTAssertEqual(bridge.alertNotice?.message, "vault encrypt failed")
        core.secretsSetError = makeCoreError(message: "vault locked")
        await viewModel.changeSecret(providerId: "libretranslate", field: secret, text: "kk")
        XCTAssertEqual(bridge.alertPresentations, 1)
        XCTAssertEqual(bridge.alertNotice?.message, "vault locked")
        XCTAssertEqual(bridge.session.surfacedFailures.count, 2)
        bridge.dismissAlert()
        XCTAssertNil(bridge.alertNotice)
        core.secretsSetError = makeCoreError(message: "vault gone")
        await viewModel.changeSecret(providerId: "libretranslate", field: secret, text: "kkk")
        XCTAssertEqual(bridge.alertPresentations, 2)
        XCTAssertEqual(bridge.alertNotice?.message, "vault gone")
    }

    func testInBandErrorTextStartingWithOKIsNotGreen() async {
        let descriptor = makeDescriptor(id: "libretranslate")
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile()
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.providerChecks.responses["libretranslate"] = makeProviderCheckResponse(
            error: "OK but the endpoint refuses"
        )
        await viewModel.testConnection(providerId: "libretranslate")
        XCTAssertEqual(viewModel.testResult("libretranslate"), "OK but the endpoint refuses")
        XCTAssertFalse(viewModel.isTestResultGreen(providerId: "libretranslate"))
    }

    func testThrownErrorTextStartingWithOKIsNotGreen() async {
        let descriptor = makeDescriptor(id: "libretranslate")
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile()
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.providerChecks.errors["libretranslate"] = makeCoreError(message: "OK-ish failure")
        await viewModel.testConnection(providerId: "libretranslate")
        XCTAssertEqual(viewModel.testResult("libretranslate"), "OK-ish failure")
        XCTAssertFalse(viewModel.isTestResultGreen(providerId: "libretranslate"))
    }

    func testTypedSecretClearedOnReload() async {
        let descriptor = makeDescriptor(id: "libretranslate", secretFields: [makeSecretField()])
        let secret = descriptor.secretFields[0]
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile()
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeSecret(providerId: "libretranslate", field: secret, text: "abc")
        XCTAssertEqual(viewModel.secretText(providerId: "libretranslate", field: secret), "abc")
        bridge.markStale()
        await viewModel.reload()
        XCTAssertEqual(viewModel.secretText(providerId: "libretranslate", field: secret), "")
        XCTAssertEqual(core.settingsGetCalls, 2)
    }

    func testClearTypedSecretsDropsTextWithoutNewCoreCalls() async {
        let descriptor = makeDescriptor(id: "libretranslate", secretFields: [makeSecretField()])
        let secret = descriptor.secretFields[0]
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile()
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeSecret(providerId: "libretranslate", field: secret, text: "abc")
        viewModel.clearTypedSecrets()
        XCTAssertEqual(viewModel.secretText(providerId: "libretranslate", field: secret), "")
        XCTAssertEqual(core.secretsSetCalls.count, 1)
    }

}
