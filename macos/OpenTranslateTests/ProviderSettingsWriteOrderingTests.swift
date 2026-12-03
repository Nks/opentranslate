import XCTest

@MainActor
final class ProviderSettingsWriteOrderingTests: XCTestCase {
    func testSecretQueuedBehindSlowSettingsSaveAppliesBothInOrder() async {
        let descriptor = makeDescriptor(
            id: "libre",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")],
            secretFields: [makeSecretField()]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"libre\":{\"enabled\":true,\"endpoint\":\"http://zero\"}}",
            activeId: "libre"
        )
        core.switchResponses = [
            "libre": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        await bridge.session.bootstrap()
        core.secretsSetResponse = SecretsSetResponse(stored: true, ephemeral: true)
        let (arrivedStream, arrived) = AsyncStream<Void>.makeStream()
        let (probeStream, probe) = AsyncStream<Bool>.makeStream()
        core.settingsUpdateResponder = { _ in
            arrived.yield(())
            try? await Task.sleep(nanoseconds: 150_000_000)
            probe.yield(!core.secretsSetCalls.isEmpty)
            var snapshot = makeSnapshot(
                enabled: ["libre": true],
                active: makeSelection(providerId: "libre")
            )
            snapshot.app.debounceMs = 700
            return snapshot
        }
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        bridge.session.secretSwitchQuietNanoseconds = 1_000_000
        let slowSave = Task {
            await viewModel.changeText(
                providerId: "libre",
                field: descriptor.settingsFields[0],
                text: "http://one"
            )
        }
        for await _ in arrivedStream {
            break
        }
        await viewModel.changeSecret(
            providerId: "libre",
            field: descriptor.secretFields[0],
            text: "k"
        )
        await slowSave.value
        await bridge.session.pendingSettingsSwitch?.value
        var sawSecretStartTooEarly: Bool?
        for await observed in probeStream {
            sawSecretStartTooEarly = observed
            break
        }
        XCTAssertEqual(sawSecretStartTooEarly, false)
        XCTAssertEqual(core.secretsSetCalls.count, 1)
        XCTAssertEqual(bridge.vaultEphemeral["libre"], true)
        XCTAssertEqual(core.switchCalls, ["libre", "libre", "libre"])
        XCTAssertEqual(bridge.session.debounceNanoseconds, 700_000_000)
    }

    func testFailingSaveBetweenTwoGoodSavesAppliesOnlyTheGoodOnes() async {
        let descriptor = makeDescriptor(
            id: "libre",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"libre\":{\"enabled\":true,\"endpoint\":\"http://zero\"}}",
            activeId: "libre"
        )
        core.switchResponses = [
            "libre": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        await bridge.session.bootstrap()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.snapshotValue.app.debounceMs = 100
        await viewModel.changeText(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            text: "http://one"
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(bridge.session.debounceNanoseconds, 100_000_000)
        XCTAssertEqual(core.switchCalls, ["libre", "libre"])
        core.settingsUpdateError = makeBlockError(unreadable: true)
        core.snapshotValue.app.debounceMs = 999
        await viewModel.changeText(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            text: "http://two"
        )
        XCTAssertEqual(core.switchCalls, ["libre", "libre"])
        XCTAssertEqual(bridge.session.debounceNanoseconds, 100_000_000)
        XCTAssertTrue(bridge.isReadOnly)
        XCTAssertTrue(bridge.saveMessage?.hasPrefix("Error:") ?? false)
        core.settingsUpdateError = nil
        core.snapshotValue.app.debounceMs = 300
        await viewModel.changeText(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            text: "http://three"
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["libre", "libre", "libre"])
        XCTAssertEqual(bridge.session.debounceNanoseconds, 300_000_000)
        XCTAssertFalse(bridge.isReadOnly)
        XCTAssertEqual(bridge.saveMessage, "Saved")
        XCTAssertNil(bridge.session.appError)
        let providersPatch = core.settingsPatches.last { patch in
            patch.providers != nil
        }
        let providers = providersPatch?.providers.flatMap { text in
            SettingsSliceJSON.decodedObject(from: text)
        }
        let slice = providers?["libre"] as? [String: Any]
        XCTAssertEqual(slice?["endpoint"] as? String, "http://three")
    }

    func testSlowProviderSwitchDoesNotDelayTheNextSave() async {
        let descriptor = makeDescriptor(
            id: "libre",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providersJSON: "{\"libre\":{\"enabled\":true,\"endpoint\":\"http://zero\"}}",
            activeId: "libre"
        )
        core.switchResponses = [
            "libre": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        await bridge.session.bootstrap()
        core.switchDelayNanoseconds = 300_000_000
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeText(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            text: "http://one"
        )
        XCTAssertTrue(bridge.session.providerLoading)
        await viewModel.changeText(
            providerId: "libre",
            field: descriptor.settingsFields[0],
            text: "http://two"
        )
        XCTAssertTrue(bridge.session.providerLoading)
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertFalse(bridge.session.providerLoading)
        XCTAssertEqual(core.switchCalls, ["libre", "libre", "libre"])
        XCTAssertEqual(bridge.session.activeProviderId, "libre")
        XCTAssertEqual(bridge.saveMessage, "Saved")
    }

    func testLateSwitchResultIsDroppedByNewerSwitch() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "a"), makeDescriptor(id: "b")]
        core.switchResponses = [
            "b": makeSwitchResponse(languages: [makeLanguage(code: "b-lang")]),
        ]
        let session = ProviderSessionModel(core: core)
        core.switchDelayNanoseconds = 300_000_000
        let staleSwitch = Task {
            await session.switchProvider("a")
        }
        await waitUntil("the stale switch reached the core") {
            session.inFlightSwitchProviderId == "a"
        }
        core.switchErrors["a"] = makeCoreError(message: "provider a late failure")
        core.switchDelayNanoseconds = 0
        await session.switchProvider("b")
        XCTAssertEqual(session.activeProviderId, "b")
        await staleSwitch.value
        XCTAssertEqual(session.activeProviderId, "b")
        XCTAssertEqual(session.languages.map { language in language.code }, ["b-lang"])
        XCTAssertNil(session.providerError)
    }

    func testSupersededSwitchKeepsNewerLoadingStateUntilNewerFinishes() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "a"), makeDescriptor(id: "b")]
        core.switchResponses = [
            "a": makeSwitchResponse(languages: [makeLanguage(code: "a-lang")]),
            "b": makeSwitchResponse(languages: [makeLanguage(code: "b-lang")]),
        ]
        core.settingsUpdateResponder = { patch in
            if (patch.app ?? "").contains("a-lang") {
                try? await Task.sleep(nanoseconds: 60_000_000)
            } else {
                try? await Task.sleep(nanoseconds: 300_000_000)
            }
            return makeSnapshot(enabled: ["a": true, "b": true])
        }
        let session = ProviderSessionModel(core: core)
        let staleSwitch = Task {
            await session.switchProvider("a")
        }
        await waitUntil("the stale switch parked in its selection write") {
            session.activeProviderId == "a" && session.providerLoading
        }
        let newerSwitch = Task {
            await session.switchProvider("b")
        }
        await waitUntil("the newer switch took over before finishing") {
            session.activeProviderId == "b" && session.providerLoading
        }
        XCTAssertTrue(session.providerLoading)
        await staleSwitch.value
        XCTAssertTrue(session.providerLoading)
        await newerSwitch.value
        XCTAssertFalse(session.providerLoading)
        XCTAssertEqual(session.activeProviderId, "b")
        XCTAssertEqual(session.languages.map { language in language.code }, ["b-lang"])
    }
}
