import XCTest

@MainActor
final class ProviderSettingsWriteOrderingTests: XCTestCase {
    func testSecretQueuedBehindSlowSettingsSaveAppliesBothInOrder() async {
        let descriptor = makeDescriptor(
            id: "libretranslate",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")],
            secretFields: [makeSecretField()]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                libretranslate: makeLibreSettings(enabled: true, endpoint: "http://zero")
            ),
            activeId: "libretranslate"
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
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
                enabled: ["libretranslate": true],
                active: makeSelection(providerId: "libretranslate")
            )
            snapshot.app.debounceMs = 700
            return snapshot
        }
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        bridge.session.secretSwitchQuietNanoseconds = 1_000_000
        let slowSave = Task {
            await viewModel.changeText(
                providerId: "libretranslate",
                field: descriptor.settingsFields[0],
                text: "http://one"
            )
        }
        for await _ in arrivedStream {
            break
        }
        await viewModel.changeSecret(
            providerId: "libretranslate",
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
        XCTAssertEqual(bridge.vaultEphemeral["libretranslate"], true)
        XCTAssertEqual(core.switchCalls, ["libretranslate", "libretranslate", "libretranslate"])
        XCTAssertEqual(bridge.session.debounceNanoseconds, 700_000_000)
    }

    func testFailingSaveBetweenTwoGoodSavesAppliesOnlyTheGoodOnes() async {
        let descriptor = makeDescriptor(
            id: "libretranslate",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                libretranslate: makeLibreSettings(enabled: true, endpoint: "http://zero")
            ),
            activeId: "libretranslate"
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        await bridge.session.bootstrap()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        core.snapshotValue.app.debounceMs = 100
        await viewModel.changeText(
            providerId: "libretranslate",
            field: descriptor.settingsFields[0],
            text: "http://one"
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(bridge.session.debounceNanoseconds, 100_000_000)
        XCTAssertEqual(core.switchCalls, ["libretranslate", "libretranslate"])
        core.settingsUpdateError = makeBlockError(unreadable: true)
        core.snapshotValue.app.debounceMs = 999
        await viewModel.changeText(
            providerId: "libretranslate",
            field: descriptor.settingsFields[0],
            text: "http://two"
        )
        XCTAssertEqual(core.switchCalls, ["libretranslate", "libretranslate"])
        XCTAssertEqual(bridge.session.debounceNanoseconds, 100_000_000)
        XCTAssertTrue(bridge.isReadOnly)
        XCTAssertTrue(bridge.saveMessage?.hasPrefix("Error:") ?? false)
        core.settingsUpdateError = nil
        core.snapshotValue.app.debounceMs = 300
        await viewModel.changeText(
            providerId: "libretranslate",
            field: descriptor.settingsFields[0],
            text: "http://three"
        )
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["libretranslate", "libretranslate", "libretranslate"])
        XCTAssertEqual(bridge.session.debounceNanoseconds, 300_000_000)
        XCTAssertFalse(bridge.isReadOnly)
        XCTAssertEqual(bridge.saveMessage, "Saved")
        XCTAssertNil(bridge.session.appError)
        let providersPatch = core.settingsPatches.last { patch in
            !patch.providers.isEmpty
        }
        XCTAssertEqual(
            providersPatch?.providers["libretranslate"]?.values["endpoint"],
            .text(text: "http://three")
        )
    }

    func testSlowProviderSwitchDoesNotDelayTheNextSave() async {
        let descriptor = makeDescriptor(
            id: "libretranslate",
            settingsFields: [makeField(key: "endpoint", label: "Endpoint URL")]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                libretranslate: makeLibreSettings(enabled: true, endpoint: "http://zero")
            ),
            activeId: "libretranslate"
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        await bridge.session.bootstrap()
        core.switchDelayNanoseconds = 300_000_000
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        await viewModel.changeText(
            providerId: "libretranslate",
            field: descriptor.settingsFields[0],
            text: "http://one"
        )
        XCTAssertTrue(bridge.session.providerLoading)
        await viewModel.changeText(
            providerId: "libretranslate",
            field: descriptor.settingsFields[0],
            text: "http://two"
        )
        XCTAssertTrue(bridge.session.providerLoading)
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertFalse(bridge.session.providerLoading)
        XCTAssertEqual(core.switchCalls, ["libretranslate", "libretranslate", "libretranslate"])
        XCTAssertEqual(bridge.session.activeProviderId, "libretranslate")
        XCTAssertEqual(bridge.saveMessage, "Saved")
    }

    func testLateSwitchResultIsDroppedByNewerSwitch() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "google"), makeDescriptor(id: "libretranslate")]
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "b-lang")]),
        ]
        let session = ProviderSessionModel(core: core)
        core.switchDelayNanoseconds = 300_000_000
        let staleSwitch = Task {
            await session.switchProvider("google")
        }
        await waitUntil("the stale switch reached the core") {
            session.inFlightSwitchProviderId == "google"
        }
        core.switchErrors["google"] = makeCoreError(message: "provider a late failure")
        core.switchDelayNanoseconds = 0
        await session.switchProvider("libretranslate")
        XCTAssertEqual(session.activeProviderId, "libretranslate")
        await staleSwitch.value
        XCTAssertEqual(session.activeProviderId, "libretranslate")
        XCTAssertEqual(session.languages.map { language in language.code }, ["b-lang"])
        XCTAssertNil(session.providerError)
    }

    func testSupersededSwitchKeepsNewerLoadingStateUntilNewerFinishes() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "google"), makeDescriptor(id: "libretranslate")]
        core.switchResponses = [
            "google": makeSwitchResponse(languages: [makeLanguage(code: "a-lang")]),
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "b-lang")]),
        ]
        core.settingsUpdateResponder = { patch in
            if patch.app?.activeProvider?.targetLanguage == .set(text: "a-lang") {
                try? await Task.sleep(nanoseconds: 60_000_000)
            } else {
                try? await Task.sleep(nanoseconds: 300_000_000)
            }
            return makeSnapshot(enabled: ["google": true, "libretranslate": true])
        }
        let session = ProviderSessionModel(core: core)
        let staleSwitch = Task {
            await session.switchProvider("google")
        }
        await waitUntil("the stale switch parked in its selection write") {
            session.activeProviderId == "google" && session.providerLoading
        }
        let newerSwitch = Task {
            await session.switchProvider("libretranslate")
        }
        await waitUntil("the newer switch took over before finishing") {
            session.activeProviderId == "libretranslate" && session.providerLoading
        }
        XCTAssertTrue(session.providerLoading)
        await staleSwitch.value
        XCTAssertTrue(session.providerLoading)
        await newerSwitch.value
        XCTAssertFalse(session.providerLoading)
        XCTAssertEqual(session.activeProviderId, "libretranslate")
        XCTAssertEqual(session.languages.map { language in language.code }, ["b-lang"])
    }
}
