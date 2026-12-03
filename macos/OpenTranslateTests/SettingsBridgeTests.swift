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
                id: "libre",
                secretFields: [makeSecretField()]
            ),
        ]
        core.snapshotValue.providers =
            "{\"libre\":{\"enabled\":true,\"endpoint\":\"http://localhost:5000\"}}"
        core.secretPresenceOverrides = ["libre": true]
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        XCTAssertEqual(bridge.descriptors.count, 1)
        XCTAssertTrue(bridge.app.historyEnabled)
        XCTAssertEqual(
            bridge.providerSlices["libre"]?["endpoint"] as? String,
            "http://localhost:5000"
        )
        XCTAssertEqual(core.secretsTestCalls, ["libre"])
        XCTAssertEqual(bridge.secretPresence["libre"], true)
    }

    func testSecretProbeFailureIsSwallowed() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libre", secretFields: [makeSecretField()])]
        core.secretsTestError = makeCoreError(message: "secrets file unreadable")
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        XCTAssertNil(bridge.alertNotice)
        XCTAssertEqual(bridge.secretPresence["libre"], nil)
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
        core.settingsUpdateError = CoreError.Unknown(ErrorParts(
            name: "AppError",
            message:
                "Invalid settings update at app.debounceMs: Expected type `integer`. Received type `float`.",
            appText: "Invalid settings update at app.debounceMs: ",
            detail: "Expected type `integer`. Received type `float`."
        ))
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
        core.descriptorsValue = [makeDescriptor(id: "libre")]
        core.snapshotValue = makeSnapshot(
            enabled: ["libre": true],
            active: makeSelection(providerId: "libre"),
            debounceMs: 700
        )
        core.switchResponses = [
            "libre": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        let bridge = makeBridge(core: core)
        await bridge.saveAppKeys([.debounceMs])
        XCTAssertEqual(bridge.session.debounceNanoseconds, 700_000_000)
        XCTAssertEqual(bridge.session.enabledProviderIds, ["libre"])
        XCTAssertEqual(core.switchCalls, [])
        XCTAssertEqual(core.settingsGetCalls, 0)
    }

    func testThemeSaveCarriesARefusedProviderSliceIntoTheSession() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "a"), makeDescriptor(id: "b")]
        core.snapshotValue = makeSnapshot(
            enabled: ["a": true, "b": false],
            active: makeSelection(providerId: "a")
        )
        core.switchResponses = [
            "a": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            "b": makeSwitchResponse(languages: [makeLanguage(code: "es")]),
        ]
        let bridge = makeBridge(core: core)
        await bridge.session.bootstrap()
        bridge.storeProviderSlice(providerId: "b", slice: ["enabled": true])
        core.settingsUpdateError = makeBlockError(unreadable: true)
        await bridge.saveProviderSlice(providerId: "b")
        XCTAssertFalse(bridge.session.enabledProviderIds.contains("b"))
        core.settingsUpdateError = nil
        core.snapshotValue = makeSnapshot(
            enabled: ["a": true, "b": true],
            active: makeSelection(providerId: "a")
        )
        await bridge.saveAppKeys([.theme])
        XCTAssertTrue(bridge.session.enabledProviderIds.contains("b"))
        XCTAssertEqual(bridge.session.activeProviderId, "a")
        XCTAssertEqual(core.switchCalls, ["a"])
    }

    func testQueuedSuccessKeepsTheWriteBlockNoteWhileRefusedKeysWait() async {
        let core = FakeCore()
        let (themeArrivedStream, themeArrived) = AsyncStream<Void>.makeStream()
        core.settingsUpdateResponder = { patch in
            if (patch.app ?? "").contains("\"theme\"") {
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
            makeDescriptor(id: "libre", secretFields: [makeSecretField()]),
        ]
        core.snapshotValue = makeSnapshot(enabled: ["libre": true])
        core.switchResponses = [
            "libre": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        let bridge = makeBridge(core: core)
        await bridge.loadIfNeeded()
        XCTAssertNil(bridge.session.activeProviderId)
        bridge.session.secretSwitchQuietNanoseconds = 1_000_000
        await bridge.setSecret(providerId: "libre", value: "k")
        XCTAssertEqual(core.settingsGetCalls, 1)
        await bridge.session.pendingSettingsSwitch?.value
        XCTAssertEqual(core.switchCalls, ["libre"])
        XCTAssertEqual(bridge.session.activeProviderId, "libre")
    }

    func testResetAdoptsThePostResetSnapshotAndClearsProviderState() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libre")]
        core.snapshotValue = makeSnapshot(
            enabled: ["libre": true],
            active: makeSelection(providerId: "libre")
        )
        core.switchResponses = [
            "libre": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        let bridge = makeBridge(core: core)
        await bridge.session.bootstrap()
        XCTAssertEqual(bridge.session.activeProviderId, "libre")
        core.snapshotValue = makeSnapshot()
        let result = await bridge.resetSavedSettings()
        XCTAssertEqual(result, .applied)
        XCTAssertNil(bridge.session.activeProviderId)
        XCTAssertEqual(bridge.session.enabledProviderIds, [])
        XCTAssertEqual(bridge.session.languages, [])
        XCTAssertEqual(core.switchCalls, ["libre"])
    }

    func testRefusedResetReportsTheCoreMessage() async {
        let core = FakeCore()
        let failure = makeCoreError(message: "settings reset rejected by the core")
        core.settingsResetError = failure
        let bridge = makeBridge(core: core)
        let result = await bridge.resetSavedSettings()
        XCTAssertEqual(result, .refused(errorParts(of: failure).message))
    }

    func testKeyedPatchCarriesOnlyAskedKeys() {
        var app = SettingsSliceJSON.defaultAppSettings()
        app.theme = .dark
        app.activeProvider = makeSelection(providerId: "libre", target: "es")
        app.targetHistory = ["es", "fr"]
        let decoded = SettingsSliceJSON.decodedObject(
            from: SettingsSliceJSON.appPatchJSON(app, keys: [.theme, .historyEnabled])
        )
        XCTAssertEqual(Set((decoded ?? [:]).keys), ["theme", "historyEnabled"])
        XCTAssertEqual(decoded?["theme"] as? String, "dark")
        XCTAssertEqual(decoded?["historyEnabled"] as? Bool, true)
        XCTAssertNil(decoded?["activeProvider"])
        XCTAssertNil(decoded?["targetHistory"])
        XCTAssertNil(decoded?["shortcuts"])
    }
}

struct StubPicker: CredentialsFilePicking {
    let path: String?

    @MainActor
    func pickJSONPath() -> String? {
        path
    }
}
