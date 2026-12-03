import XCTest

@MainActor
final class SettingsBridgeTests: XCTestCase {
    private func makeBridge(
        core: FakeCore = FakeCore()
    ) -> SettingsDataBridge {
        SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: ProviderSessionModel(core: core)
        )
    }

    func testLoadFillsDescriptorsSlicesAndProbesSecrets() async {
        let core = FakeCore()
        core.descriptorsValue = [
            makeDescriptor(
                id: "libretranslate",
                secretFields: [makeSecretField()]
            ),
        ]
        core.snapshotValue.providers = makeProvidersFile(
            libretranslate: makeLibreSettings(
                enabled: true,
                endpoint: "http://localhost:5000"
            )
        )
        core.secretPresenceOverrides = ["libretranslate": true]
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        XCTAssertEqual(bridge.descriptors.count, 1)
        XCTAssertTrue(bridge.app.historyEnabled)
        XCTAssertEqual(
            bridge.providerSlices["libretranslate"]?["endpoint"],
            .text(text: "http://localhost:5000")
        )
        XCTAssertEqual(core.secretsTestCalls, ["libretranslate"])
        XCTAssertEqual(bridge.secretPresence["libretranslate"], true)
    }

    func testSecretProbeFailureIsSwallowed() async {
        let core = FakeCore()
        core.descriptorsValue = [
            makeDescriptor(id: "libretranslate", secretFields: [makeSecretField()]),
        ]
        core.secretsTestError = makeCoreError(message: "secrets file unreadable")
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        XCTAssertNil(bridge.alertNotice)
        XCTAssertEqual(bridge.secretPresence["libretranslate"], nil)
    }

    func testSettingsLoadFailureSurfacesAlert() async {
        let core = FakeCore()
        core.settingsGetError = makeCoreError(message: "settings read failed")
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        XCTAssertEqual(bridge.alertNotice?.title, "Error")
        XCTAssertTrue(
            bridge.alertNotice?.message.contains("settings read failed") ?? false
        )
        XCTAssertEqual(bridge.session.surfacedFailures.count, 1)
        XCTAssertNil(bridge.session.providerError)
        XCTAssertNil(bridge.session.appError)
    }

    func testMarkStaleReloadsOnNextAppear() async {
        let core = FakeCore()
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        await bridge.loadIfNeeded()
        XCTAssertEqual(core.settingsGetCalls, 1)
        bridge.markStale()
        await bridge.loadIfNeeded()
        XCTAssertEqual(core.settingsGetCalls, 2)
    }

    func testSaveMessageShowsSavedThenClears() async {
        let bridge = makeBridge()
        await bridge.saveAppKeys([.theme])
        XCTAssertEqual(bridge.saveMessage, "Saved")
        try? await Task.sleep(nanoseconds: 2_300_000_000)
        XCTAssertNil(bridge.saveMessage)
    }

    func testValidationErrorIsShownVerbatimWithNoAlert() async {
        let core = FakeCore()
        core.settingsUpdateError = CoreError.InternalAppError(
            message:
                "Invalid settings update at app.debounceMs: Expected type `integer`. Received type `float`."
        )
        let bridge = makeBridge(core: core)
        await bridge.saveAppKeys([.theme])
        XCTAssertEqual(
            bridge.saveMessage,
            "Error: Invalid settings update at app.debounceMs: "
                + "Expected type `integer`. Received type `float`."
        )
        XCTAssertNil(bridge.alertNotice)
        XCTAssertNil(bridge.statusNotice)
        XCTAssertFalse(bridge.isReadOnly)
    }

    func testRefusedSaveShowsCoreNoteAndSuccessClearsIt() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        let bridge = makeBridge(core: core)
        await bridge.saveAppKeys([.theme])
        XCTAssertTrue(bridge.isReadOnly)
        XCTAssertEqual(
            bridge.readOnlyNote,
            "Settings can't be saved: the settings file could not be read. "
                + "/data/settings.json: PermissionDenied"
        )
        core.settingsUpdateError = nil
        await bridge.saveAppKeys([.theme])
        XCTAssertNil(bridge.readOnlyNote)
        XCTAssertFalse(bridge.isReadOnly)
        XCTAssertEqual(bridge.saveMessage, "Saved")
        XCTAssertEqual(core.settingsPatches.count, 2)
    }

    func testNewerVersionBlockShowsNoteWithoutBlockingNextSave() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: false)
        let bridge = makeBridge(core: core)
        await bridge.saveAppKeys([.theme])
        XCTAssertTrue(bridge.isReadOnly)
        XCTAssertTrue(
            bridge.readOnlyNote?
                .hasPrefix(
                    "Settings can't be saved: they were written by a newer version of OpenTranslate."
                ) ?? false
        )
        core.settingsUpdateError = nil
        await bridge.saveAppKeys([.theme])
        XCTAssertNil(bridge.readOnlyNote)
        XCTAssertEqual(core.settingsPatches.count, 2)
    }

    func testAppKeysSaveAdoptsSavedValuesWithoutSwitching() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(
            enabled: ["libretranslate": true],
            active: makeSelection(providerId: "libretranslate"),
            debounceMs: 700
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        let bridge = makeBridge(core: core)
        await bridge.saveAppKeys([.debounceMs])
        XCTAssertEqual(bridge.session.debounceNanoseconds, 700_000_000)
        XCTAssertEqual(bridge.session.enabledProviderIds, ["libretranslate"])
        XCTAssertEqual(core.switchCalls, [])
        XCTAssertEqual(core.settingsGetCalls, 0)
    }

    func testThemeSaveCarriesARefusedProviderSliceIntoTheSession() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "google"), makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(
            enabled: ["google": true, "libretranslate": false],
            active: makeSelection(providerId: "google")
        )
        core.switchResponses = [
            "google": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "es")]),
        ]
        let bridge = makeBridge(core: core)
        await bridge.session.bootstrap()
        bridge.storeProviderSlice(
            providerId: "libretranslate",
            slice: ["enabled": .boolean(value: true)]
        )
        core.settingsUpdateError = makeBlockError(unreadable: true)
        await bridge.saveProviderSlice(providerId: "libretranslate")
        XCTAssertFalse(bridge.session.enabledProviderIds.contains("libretranslate"))
        core.settingsUpdateError = nil
        core.snapshotValue = makeSnapshot(
            enabled: ["google": true, "libretranslate": true],
            active: makeSelection(providerId: "google")
        )
        await bridge.saveAppKeys([.theme])
        XCTAssertTrue(bridge.session.enabledProviderIds.contains("libretranslate"))
        XCTAssertEqual(bridge.session.activeProviderId, "google")
        XCTAssertEqual(core.switchCalls, ["google"])
    }

    func testQueuedSuccessKeepsTheWriteBlockNoteWhileRefusedKeysWait() async {
        let core = FakeCore()
        let (themeArrivedStream, themeArrived) = AsyncStream<Void>.makeStream()
        core.settingsUpdateResponder = { patch in
            if patch.app?.theme != nil {
                themeArrived.yield(())
                try? await Task.sleep(nanoseconds: 150_000_000)
                throw makeBlockError(unreadable: true)
            }
            return makeSnapshot()
        }
        let bridge = makeBridge(core: core)
        async let savedTheme: Void = bridge.saveAppKeys([.theme])
        for await _ in themeArrivedStream {
            break
        }
        await bridge.saveAppKeys([.debounceMs])
        XCTAssertTrue(bridge.isReadOnly)
        XCTAssertEqual(bridge.saveMessage, "Saved")
        await savedTheme
        core.settingsUpdateResponder = nil
        await bridge.saveAppKeys([.historyEnabled])
        XCTAssertFalse(bridge.isReadOnly)
    }

    func testSecretSaveNeverReReadsSettingsAndSwitchesToFirstEnabled() async {
        let core = FakeCore()
        core.descriptorsValue = [
            makeDescriptor(id: "libretranslate", secretFields: [makeSecretField()]),
        ]
        core.snapshotValue = makeSnapshot(enabled: ["libretranslate": true])
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        XCTAssertNil(bridge.session.activeProviderId)
        bridge.session.secretSwitchQuietNanoseconds = 1_000_000
        await bridge.setSecret(providerId: "libretranslate", value: "k")
        XCTAssertEqual(core.settingsGetCalls, 1)
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["libretranslate"])
        XCTAssertEqual(bridge.session.activeProviderId, "libretranslate")
    }

    func testResetAdoptsThePostResetSnapshotAndClearsProviderState() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(
            enabled: ["libretranslate": true],
            active: makeSelection(providerId: "libretranslate")
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        let bridge = makeBridge(core: core)
        await bridge.session.bootstrap()
        XCTAssertEqual(bridge.session.activeProviderId, "libretranslate")
        core.snapshotValue = makeSnapshot()
        let result = await bridge.resetSavedSettings()
        XCTAssertEqual(result, .applied)
        XCTAssertNil(bridge.session.activeProviderId)
        XCTAssertEqual(bridge.session.enabledProviderIds, [])
        XCTAssertEqual(bridge.session.languages, [])
        XCTAssertEqual(core.switchCalls, ["libretranslate"])
    }

    func testRefusedResetReportsTheCoreMessage() async {
        let core = FakeCore()
        let failure = makeCoreError(message: "settings reset rejected by the core")
        core.settingsResetError = failure
        let bridge = makeBridge(core: core)
        let result = await bridge.resetSavedSettings()
        XCTAssertEqual(result, .refused("settings reset rejected by the core"))
    }

    func testKeyedPatchCarriesOnlyAskedKeys() {
        var app = AppSettings.defaults()
        app.theme = .dark
        app.activeProvider = makeSelection(providerId: "libretranslate", target: "es")
        app.targetHistory = ["es", "fr"]
        let patch = AppSettingsPatch.keyed(from: app, keys: [.theme, .historyEnabled])
        XCTAssertEqual(sentAppKeys(of: patch), [.theme, .historyEnabled])
        XCTAssertEqual(patch.theme, .dark)
        XCTAssertEqual(patch.historyEnabled, true)
        XCTAssertNil(patch.activeProvider)
        XCTAssertNil(patch.targetHistory)
        XCTAssertNil(patch.shortcuts)
    }
}

struct StubPicker: CredentialsFilePicking {
    let path: String?

    @MainActor
    func pickJSONPath() -> String? {
        path
    }
}
