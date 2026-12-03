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

    func testRefusedThemeIsResentWithTheNextSave() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        let bridge = makeBridge(core: core)
        await bridge.saveAppKeys([.theme])
        core.settingsUpdateError = nil
        await bridge.saveAppKeys([.debounceMs])

        XCTAssertEqual(sentAppKeys(of: core.settingsPatches.first?.app), [.theme])
        XCTAssertEqual(
            sentAppKeys(of: core.settingsPatches.last?.app),
            [.theme, .debounceMs]
        )
        XCTAssertTrue(core.settingsPatches.last?.providers.isEmpty ?? false)
        XCTAssertNil(bridge.readOnlyNote)
    }

    func testCloseBehaviorRefusedByTheBlockIsResentLater() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        let bridge = makeBridge(core: core)
        let viewModel = GeneralSettingsViewModel(bridge: bridge)
        await viewModel.changeCloseBehavior(to: .hide)
        core.settingsUpdateError = nil
        await viewModel.changeTheme(to: .dark)

        let finalPatch = core.settingsPatches.last?.app
        XCTAssertEqual(finalPatch?.closeBehavior, .hide)
        XCTAssertEqual(sentAppKeys(of: finalPatch), [.closeBehavior, .theme])
    }

    func testSuccessiveRefusalsAccumulateUntilOneSaveCarriesThemAll() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        let bridge = makeBridge(core: core)
        await bridge.saveAppKeys([.theme])
        await bridge.saveAppKeys([.historyEnabled])
        core.settingsUpdateError = nil
        await bridge.saveAppKeys([.debounceMs])

        let finalPatch = core.settingsPatches.last?.app
        XCTAssertEqual(
            sentAppKeys(of: finalPatch),
            [.theme, .historyEnabled, .debounceMs]
        )
        XCTAssertEqual(finalPatch?.theme, .system)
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

        XCTAssertEqual(core.settingsPatches.last?.app?.theme, .dark)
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

        XCTAssertEqual(sentAppKeys(of: core.settingsPatches.last?.app), [.debounceMs])
    }

    func testValidationFailureKeepsOlderRefusedKeysWithoutAddingItsOwn() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        let bridge = makeBridge(core: core)
        await bridge.saveAppKeys([.theme])
        core.settingsUpdateError = CoreError.InternalAppError(
            message: "Invalid settings update at app.debounceMs: "
        )
        await bridge.saveAppKeys([.debounceMs])
        core.settingsUpdateError = nil
        await bridge.saveAppKeys([.historyEnabled])

        XCTAssertEqual(
            sentAppKeys(of: core.settingsPatches.last?.app),
            [.theme, .historyEnabled]
        )
        XCTAssertEqual(core.settingsPatches.count, 3)
    }

    func testRefusedProviderSliceIsResentWithTheNextSave() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        let bridge = makeBridge(core: core)
        bridge.storeProviderSlice(
            providerId: "libretranslate",
            slice: ["enabled": .boolean(value: true)]
        )
        await bridge.saveProviderSlice(providerId: "libretranslate")

        core.settingsUpdateError = nil
        await bridge.saveAppKeys([.theme])
        XCTAssertEqual(
            core.settingsPatches.last?.providers["libretranslate"]?.values["enabled"],
            .boolean(value: true)
        )
        XCTAssertEqual(sentAppKeys(of: core.settingsPatches.last?.app), [.theme])
    }

    func testRefusedAppKeysAreResentWithTheNextProviderSliceSave() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        let bridge = makeBridge(core: core)
        await bridge.saveAppKeys([.theme])

        core.settingsUpdateError = nil
        bridge.storeProviderSlice(
            providerId: "libretranslate",
            slice: ["endpoint": .text(text: "http://host")]
        )
        await bridge.saveProviderSlice(providerId: "libretranslate")
        XCTAssertEqual(sentAppKeys(of: core.settingsPatches.last?.app), [.theme])
        XCTAssertEqual(
            core.settingsPatches.last?.providers["libretranslate"]?.values["endpoint"],
            .text(text: "http://host")
        )
    }

    func testTwoRefusedProviderSlicesAreBothCarriedIntoOnePatch() async {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: true)
        let bridge = makeBridge(core: core)
        bridge.storeProviderSlice(
            providerId: "google",
            slice: ["enabled": .boolean(value: true)]
        )
        bridge.storeProviderSlice(
            providerId: "libretranslate",
            slice: ["enabled": .boolean(value: false)]
        )
        await bridge.saveProviderSlice(providerId: "google")
        await bridge.saveProviderSlice(providerId: "libretranslate")

        core.settingsUpdateError = nil
        bridge.storeProviderSlice(
            providerId: "libretranslate",
            slice: ["enabled": .boolean(value: true)]
        )
        await bridge.saveProviderSlice(providerId: "libretranslate")
        let patch = core.settingsPatches.last?.providers
        XCTAssertEqual(Set((patch ?? [:]).keys), ["google", "libretranslate"])
        XCTAssertEqual(
            patch?["libretranslate"]?.values["enabled"],
            .boolean(value: true)
        )
    }

    func testRefusedSaveSurvivesALaterSaveThatSucceededFirst() async {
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
        await savedTheme

        core.settingsUpdateResponder = nil
        await bridge.saveAppKeys([.historyEnabled])

        XCTAssertEqual(sentAppKeys(of: core.settingsPatches.first?.app), [.theme])
        XCTAssertEqual(sentAppKeys(of: core.settingsPatches[1].app), [.debounceMs])
        XCTAssertEqual(
            sentAppKeys(of: core.settingsPatches[2].app),
            [.historyEnabled, .theme]
        )
        XCTAssertNil(bridge.readOnlyNote)
    }

    func testPlainSavesSendNoProvidersWhenNothingIsPending() async {
        let core = FakeCore()
        let bridge = makeBridge(core: core)
        await bridge.saveAppKeys([.theme])
        XCTAssertTrue(core.settingsPatches.last?.providers.isEmpty ?? false)
        bridge.storeProviderSlice(
            providerId: "libretranslate",
            slice: ["enabled": .boolean(value: true)]
        )
        await bridge.saveProviderSlice(providerId: "libretranslate")
        XCTAssertNil(core.settingsPatches.last?.app)
    }

}
