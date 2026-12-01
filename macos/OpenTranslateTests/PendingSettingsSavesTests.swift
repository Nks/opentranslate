import XCTest

@MainActor
final class PendingSettingsSavesTests: XCTestCase {
    private func makeBridge(core: FakeCore) -> SettingsDataBridge {
        SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: ProviderSessionModel(core: core)
        )
    }

    private func decodedApp(of patch: SettingsPatch?) -> [String: Any] {
        guard let app = patch?.app else {
            return [:]
        }
        return SettingsSliceJSON.decodedObject(from: app) ?? [:]
    }

    private func decodedProviders(of patch: SettingsPatch?) -> [String: Any] {
        guard let providers = patch?.providers else {
            return [:]
        }
        return SettingsSliceJSON.decodedObject(from: providers) ?? [:]
    }

    func testRefusedThemeIsResentWithTheNextSave() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        let bridge = makeBridge(core: core)
        await bridge.saveAppKeys([.theme])
        core.settingsUpdateError = nil
        await bridge.saveAppKeys([.debounceMs])

        XCTAssertEqual(Set(decodedApp(of: core.settingsPatches.first).keys), ["theme"])
        XCTAssertEqual(Set(decodedApp(of: core.settingsPatches.last).keys), ["theme", "debounceMs"])
        XCTAssertNil(core.settingsPatches.last?.providers)
        XCTAssertNil(bridge.readOnlyNote)
    }

    func testSuccessiveRefusalsAccumulateUntilOneSaveCarriesThemAll() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        let bridge = makeBridge(core: core)
        await bridge.saveAppKeys([.theme])
        await bridge.saveAppKeys([.historyEnabled])
        core.settingsUpdateError = nil
        await bridge.saveAppKeys([.debounceMs])

        let finalSlice = decodedApp(of: core.settingsPatches.last)
        XCTAssertEqual(Set(finalSlice.keys), ["theme", "historyEnabled", "debounceMs"])
        XCTAssertEqual(finalSlice["theme"] as? String, "system")
        XCTAssertEqual(core.settingsPatches.count, 3)
    }

    func testRefusedKeysAreSentWithTheirLatestLocalValues() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        let bridge = makeBridge(core: core)
        await bridge.saveAppKeys([.theme])
        var updated = bridge.app
        updated.theme = .dark
        bridge.replaceApp(updated)
        core.settingsUpdateError = nil
        await bridge.saveAppKeys([.debounceMs])

        XCTAssertEqual(decodedApp(of: core.settingsPatches.last)["theme"] as? String, "dark")
    }

    func testReloadFromTheCoreDropsTheRefusedKeys() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        let bridge = makeBridge(core: core)
        await bridge.saveAppKeys([.theme])
        core.settingsUpdateError = nil
        bridge.markStale()
        await bridge.loadIfNeeded()
        await bridge.saveAppKeys([.debounceMs])

        XCTAssertEqual(Set(decodedApp(of: core.settingsPatches.last).keys), ["debounceMs"])
    }

    func testValidationFailureKeepsOlderRefusedKeysWithoutAddingItsOwn() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        let bridge = makeBridge(core: core)
        await bridge.saveAppKeys([.theme])
        core.settingsUpdateError = CoreError.Unknown(ErrorParts(
            name: "AppError",
            message: "Invalid settings update at app.debounceMs: ",
            appText: "Invalid settings update at app.debounceMs: ",
            detail: "Expected type `integer`."
        ))
        await bridge.saveAppKeys([.debounceMs])
        core.settingsUpdateError = nil
        await bridge.saveAppKeys([.historyEnabled])

        XCTAssertEqual(Set(decodedApp(of: core.settingsPatches.last).keys), ["theme", "historyEnabled"])
        XCTAssertEqual(core.settingsPatches.count, 3)
    }

    func testRefusedProviderSliceIsResentWithTheNextSave() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        let bridge = makeBridge(core: core)
        bridge.storeProviderSlice(providerId: "libre", slice: ["enabled": true])
        await bridge.saveProviderSlice(providerId: "libre")

        core.settingsUpdateError = nil
        await bridge.saveAppKeys([.theme])
        let providers = decodedProviders(of: core.settingsPatches.last)
        XCTAssertEqual((providers["libre"] as? [String: Any])?["enabled"] as? Bool, true)
        XCTAssertEqual(Set(decodedApp(of: core.settingsPatches.last).keys), ["theme"])
    }

    func testRefusedAppKeysAreResentWithTheNextProviderSliceSave() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        let bridge = makeBridge(core: core)
        await bridge.saveAppKeys([.theme])

        core.settingsUpdateError = nil
        bridge.storeProviderSlice(providerId: "libre", slice: ["endpoint": "http://host"])
        await bridge.saveProviderSlice(providerId: "libre")
        XCTAssertEqual(Set(decodedApp(of: core.settingsPatches.last).keys), ["theme"])
        let providers = decodedProviders(of: core.settingsPatches.last)
        XCTAssertEqual((providers["libre"] as? [String: Any])?["endpoint"] as? String, "http://host")
    }

    func testTwoRefusedProviderSlicesAreBothCarriedIntoOnePatch() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        let bridge = makeBridge(core: core)
        bridge.storeProviderSlice(providerId: "google", slice: ["enabled": true])
        bridge.storeProviderSlice(providerId: "libre", slice: ["enabled": false])
        await bridge.saveProviderSlice(providerId: "google")
        await bridge.saveProviderSlice(providerId: "libre")

        core.settingsUpdateError = nil
        bridge.storeProviderSlice(providerId: "libre", slice: ["enabled": true])
        await bridge.saveProviderSlice(providerId: "libre")
        let providers = decodedProviders(of: core.settingsPatches.last)
        XCTAssertEqual(Set(providers.keys), ["google", "libre"])
        XCTAssertEqual((providers["libre"] as? [String: Any])?["enabled"] as? Bool, true)
    }

    func testRefusedSaveSurvivesALaterSaveThatSucceededFirst() async {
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
        await savedTheme

        core.settingsUpdateResponder = nil
        await bridge.saveAppKeys([.historyEnabled])

        XCTAssertEqual(Set(decodedApp(of: core.settingsPatches.first).keys), ["theme"])
        XCTAssertEqual(Set(decodedApp(of: core.settingsPatches[1]).keys), ["debounceMs"])
        XCTAssertEqual(
            Set(decodedApp(of: core.settingsPatches[2]).keys),
            ["historyEnabled", "theme"]
        )
        XCTAssertNil(bridge.readOnlyNote)
    }

    func testPlainSavesSendNoProvidersWhenNothingIsPending() async {
        let core = FakeCore()
        let bridge = makeBridge(core: core)
        await bridge.saveAppKeys([.theme])
        XCTAssertNil(core.settingsPatches.last?.providers)
        bridge.storeProviderSlice(providerId: "libre", slice: ["enabled": true])
        await bridge.saveProviderSlice(providerId: "libre")
        XCTAssertNil(core.settingsPatches.last?.app)
    }

    func testCloseBehaviorPersistUsesTheCoreWireValues() async {
        let core = FakeCore()
        let bridge = makeBridge(core: core)
        await bridge.persistCloseBehavior(.hide)
        XCTAssertEqual(decodedApp(of: core.settingsPatches.last)["closeBehavior"] as? String, "hide")
        XCTAssertEqual(bridge.app.closeBehavior, .hide)
        await bridge.persistCloseBehavior(.quit)
        XCTAssertEqual(decodedApp(of: core.settingsPatches.last)["closeBehavior"] as? String, "quit")
    }

    func testRememberedCloseChoiceRefusedByTheBlockIsResentLater() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        let bridge = makeBridge(core: core)
        await bridge.persistCloseBehavior(.hide)
        core.settingsUpdateError = nil
        await bridge.saveAppKeys([.theme])

        let finalSlice = decodedApp(of: core.settingsPatches.last)
        XCTAssertEqual(finalSlice["closeBehavior"] as? String, "hide")
        XCTAssertEqual(Set(finalSlice.keys), ["closeBehavior", "theme"])
    }
}
