import XCTest

@MainActor
final class ProviderSwitchSchedulingTests: XCTestCase {
    func testSaveOfOtherProviderWhilePickIsInFlightKeepsThePick() async {
        let descriptor = makeDescriptor(
            id: "google",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor, makeDescriptor(id: "libretranslate")],
            providers: makeProvidersFile(
                google: makeGoogleSettings(enabled: true),
                libretranslate: makeLibreSettings(enabled: true)
            ),
            activeId: "google"
        )
        core.switchResponses = [
            "google": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "es")]),
        ]
        await bridge.session.bootstrap()
        core.switchDelayNanoseconds = 120_000_000
        let pick = Task {
            await bridge.session.switchProvider("libretranslate")
        }
        await waitUntil("the pick reached the core") {
            bridge.session.inFlightSwitchProviderId == "libretranslate"
        }
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeText(
            providerId: "google",
            field: descriptor.settingsFields[0],
            text: "http://one"
        )
        await pick.value
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["google", "libretranslate"])
        XCTAssertEqual(bridge.session.activeProviderId, "libretranslate")
    }

    func testSaveOfSameProviderAsInFlightPickSwitchesItOnceMore() async {
        let descriptor = makeDescriptor(
            id: "libretranslate",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [makeDescriptor(id: "google"), descriptor],
            providers: makeProvidersFile(
                google: makeGoogleSettings(enabled: true),
                libretranslate: makeLibreSettings(enabled: true)
            ),
            activeId: "google"
        )
        core.switchResponses = [
            "google": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "es")]),
        ]
        await bridge.session.bootstrap()
        core.switchDelayNanoseconds = 120_000_000
        let pick = Task {
            await bridge.session.switchProvider("libretranslate")
        }
        await waitUntil("the pick reached the core") {
            bridge.session.inFlightSwitchProviderId == "libretranslate"
        }
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeText(
            providerId: "libretranslate",
            field: descriptor.settingsFields[0],
            text: "http://one"
        )
        await pick.value
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["google", "libretranslate", "libretranslate"])
        XCTAssertEqual(bridge.session.activeProviderId, "libretranslate")
    }

    func testQuickSecretKeystrokesSwitchProviderOnlyOnce() async {
        let descriptor = makeDescriptor(id: "libretranslate", secretFields: [makeSecretField()])
        let secret = descriptor.secretFields[0]
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                libretranslate: makeLibreSettings(enabled: true)
            ),
            activeId: "libretranslate"
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        await bridge.session.bootstrap()
        bridge.session.secretSwitchQuietNanoseconds = 40_000_000
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeSecret(providerId: "libretranslate", field: secret, text: "a")
        await viewModel.changeSecret(providerId: "libretranslate", field: secret, text: "ab")
        await viewModel.changeSecret(providerId: "libretranslate", field: secret, text: "abc")
        XCTAssertEqual(core.secretsSetCalls.count, 3)
        XCTAssertEqual(core.switchCalls, ["libretranslate"])
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["libretranslate", "libretranslate"])
        XCTAssertEqual(bridge.session.activeProviderId, "libretranslate")
    }

    func testResetSupersedesSwitchInFlightAndLeavesNothingActive() async {
        let (core, bridge) = makeProvidersSetup(
            descriptors: [makeDescriptor(id: "google"), makeDescriptor(id: "libretranslate")],
            providers: makeProvidersFile(
                google: makeGoogleSettings(enabled: true),
                libretranslate: makeLibreSettings(enabled: true)
            ),
            activeId: "google"
        )
        core.switchResponses = [
            "google": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "es")]),
        ]
        await bridge.session.bootstrap()
        core.switchDelayNanoseconds = 120_000_000
        let pick = Task {
            await bridge.session.switchProvider("libretranslate")
        }
        await waitUntil("the pick reached the core") {
            bridge.session.inFlightSwitchProviderId == "libretranslate"
        }
        core.snapshotValue = makeSnapshot()
        let result = await bridge.resetSavedSettings()
        XCTAssertEqual(result, .applied)
        await pick.value
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["google", "libretranslate"])
        XCTAssertNil(bridge.session.activeProviderId)
        XCTAssertEqual(bridge.session.enabledProviderIds, [])
        XCTAssertEqual(bridge.session.languages, [])
        XCTAssertNil(bridge.session.capabilities)
        XCTAssertFalse(bridge.session.providerLoading)
    }

    func testResetClearsAStaleProviderNotice() async {
        let (core, bridge) = makeProvidersSetup(
            descriptors: [makeDescriptor(id: "libretranslate")],
            providers: makeProvidersFile(
                libretranslate: makeLibreSettings(enabled: true)
            ),
            activeId: "libretranslate"
        )
        core.switchErrors["libretranslate"] = makeCoreError(message: "libretranslate: endpoint refused")
        await bridge.session.bootstrap()
        XCTAssertNotNil(bridge.session.providerError)
        core.snapshotValue = makeSnapshot()
        _ = await bridge.resetSavedSettings()
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertNil(bridge.session.providerError)
        XCTAssertNil(bridge.session.providerErrorDetail)
    }

    func testResetCancelsThePendingSecretSwitch() async {
        let (core, bridge) = makeProvidersSetup(
            descriptors: [makeDescriptor(id: "libretranslate", secretFields: [makeSecretField()])],
            providers: makeProvidersFile(
                libretranslate: makeLibreSettings(enabled: true)
            ),
            activeId: "libretranslate"
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        await bridge.session.bootstrap()
        bridge.session.secretSwitchQuietNanoseconds = 4_000_000_000
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeSecret(
            providerId: "libretranslate",
            field: makeSecretField(),
            text: "k"
        )
        XCTAssertEqual(core.switchCalls, ["libretranslate"])
        guard let secretTimer = bridge.session.pendingSecretSwitches["libretranslate"] else {
            XCTFail("the secret save must expose its pending quiet switch task")
            return
        }
        core.snapshotValue = makeSnapshot(
            enabled: ["libretranslate": true],
            active: makeSelection(providerId: "libretranslate")
        )
        let result = await bridge.resetSavedSettings()
        XCTAssertEqual(result, .applied)
        XCTAssertTrue(secretTimer.isCancelled)
        XCTAssertEqual(bridge.session.pendingSecretSwitches.count, 0)
        await bridge.session.pendingSettingsSwitch?.value
        await secretTimer.value
        XCTAssertEqual(core.switchCalls, ["libretranslate", "libretranslate"])
        XCTAssertEqual(bridge.session.activeProviderId, "libretranslate")
    }
}
