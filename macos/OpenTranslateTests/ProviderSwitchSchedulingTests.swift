import XCTest

@MainActor
final class ProviderSwitchSchedulingTests: XCTestCase {
    func testSaveOfOtherProviderWhilePickIsInFlightKeepsThePick() async {
        let descriptor = makeDescriptor(
            id: "a",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor, makeDescriptor(id: "b")],
            providersJSON: """
            {"a":{"enabled":true,"endpoint":"http://zero"},"b":{"enabled":true}}
            """,
            activeId: "a"
        )
        core.switchResponses = [
            "a": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            "b": makeSwitchResponse(languages: [makeLanguage(code: "es")]),
        ]
        await bridge.session.bootstrap()
        core.switchDelayNanoseconds = 120_000_000
        let pick = Task {
            await bridge.session.switchProvider("b")
        }
        await waitUntil("the pick reached the core") {
            bridge.session.inFlightSwitchProviderId == "b"
        }
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeText(
            providerId: "a",
            field: descriptor.settingsFields[0],
            text: "http://one"
        )
        await pick.value
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["a", "b"])
        XCTAssertEqual(bridge.session.activeProviderId, "b")
    }

    func testSaveOfSameProviderAsInFlightPickSwitchesItOnceMore() async {
        let descriptor = makeDescriptor(
            id: "b",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [makeDescriptor(id: "a"), descriptor],
            providersJSON: """
            {"a":{"enabled":true},"b":{"enabled":true,"endpoint":"http://zero"}}
            """,
            activeId: "a"
        )
        core.switchResponses = [
            "a": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            "b": makeSwitchResponse(languages: [makeLanguage(code: "es")]),
        ]
        await bridge.session.bootstrap()
        core.switchDelayNanoseconds = 120_000_000
        let pick = Task {
            await bridge.session.switchProvider("b")
        }
        await waitUntil("the pick reached the core") {
            bridge.session.inFlightSwitchProviderId == "b"
        }
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeText(
            providerId: "b",
            field: descriptor.settingsFields[0],
            text: "http://one"
        )
        await pick.value
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["a", "b", "b"])
        XCTAssertEqual(bridge.session.activeProviderId, "b")
    }

    func testQuickSecretKeystrokesSwitchProviderOnlyOnce() async {
        let descriptor = makeDescriptor(id: "libre", secretFields: [makeSecretField()])
        let secret = descriptor.secretFields[0]
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"libre\":{\"enabled\":true}}",
            activeId: "libre"
        )
        core.switchResponses = [
            "libre": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        await bridge.session.bootstrap()
        bridge.session.secretSwitchQuietNanoseconds = 40_000_000
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeSecret(providerId: "libre", field: secret, text: "a")
        await viewModel.changeSecret(providerId: "libre", field: secret, text: "ab")
        await viewModel.changeSecret(providerId: "libre", field: secret, text: "abc")
        XCTAssertEqual(core.secretsSetCalls.count, 3)
        XCTAssertEqual(core.switchCalls, ["libre"])
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["libre", "libre"])
        XCTAssertEqual(bridge.session.activeProviderId, "libre")
    }

    func testResetSupersedesSwitchInFlightAndLeavesNothingActive() async {
        let (core, bridge) = makeProvidersSetup(
            descriptors: [makeDescriptor(id: "a"), makeDescriptor(id: "b")],
            providersJSON: "{\"a\":{\"enabled\":true},\"b\":{\"enabled\":true}}",
            activeId: "a"
        )
        core.switchResponses = [
            "a": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            "b": makeSwitchResponse(languages: [makeLanguage(code: "es")]),
        ]
        await bridge.session.bootstrap()
        core.switchDelayNanoseconds = 120_000_000
        let pick = Task {
            await bridge.session.switchProvider("b")
        }
        await waitUntil("the pick reached the core") {
            bridge.session.inFlightSwitchProviderId == "b"
        }
        core.snapshotValue = makeSnapshot()
        let result = await bridge.resetSavedSettings()
        XCTAssertEqual(result, .applied)
        await pick.value
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["a", "b"])
        XCTAssertNil(bridge.session.activeProviderId)
        XCTAssertEqual(bridge.session.enabledProviderIds, [])
        XCTAssertEqual(bridge.session.languages, [])
        XCTAssertNil(bridge.session.capabilities)
        XCTAssertFalse(bridge.session.providerLoading)
    }

    func testResetClearsAStaleProviderNotice() async {
        let (core, bridge) = makeProvidersSetup(
            descriptors: [makeDescriptor(id: "libre")],
            providersJSON: "{\"libre\":{\"enabled\":true}}",
            activeId: "libre"
        )
        core.switchErrors["libre"] = makeCoreError(message: "libretranslate: endpoint refused")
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
            descriptors: [makeDescriptor(id: "libre", secretFields: [makeSecretField()])],
            providersJSON: "{\"libre\":{\"enabled\":true}}",
            activeId: "libre"
        )
        core.switchResponses = [
            "libre": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        await bridge.session.bootstrap()
        bridge.session.secretSwitchQuietNanoseconds = 4_000_000_000
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeSecret(
            providerId: "libre",
            field: makeSecretField(),
            text: "k"
        )
        XCTAssertEqual(core.switchCalls, ["libre"])
        guard let secretTimer = bridge.session.pendingSecretSwitches["libre"] else {
            XCTFail("the secret save must expose its pending quiet switch task")
            return
        }
        core.snapshotValue = makeSnapshot(
            enabled: ["libre": true],
            active: makeSelection(providerId: "libre")
        )
        let result = await bridge.resetSavedSettings()
        XCTAssertEqual(result, .applied)
        XCTAssertTrue(secretTimer.isCancelled)
        XCTAssertEqual(bridge.session.pendingSecretSwitches.count, 0)
        await bridge.session.pendingSettingsSwitch?.value
        await secretTimer.value
        XCTAssertEqual(core.switchCalls, ["libre", "libre"])
        XCTAssertEqual(bridge.session.activeProviderId, "libre")
    }
}
