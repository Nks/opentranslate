import XCTest

@MainActor
final class SettingsPendingEditsTests: XCTestCase {
    private func makeSetup() async -> (
        FakeCore,
        SettingsDataBridge,
        SettingsWindowModel,
        ProviderSettingsField
    ) {
        let descriptor = makeDescriptor(
            id: "libretranslate",
            settingsFields: [
                makeField(
                    key: "requestTimeoutMs",
                    label: "Request timeout (milliseconds)",
                    type: .number,
                    group: .advanced
                ),
            ]
        )
        let (core, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: makeProvidersFile(
                libretranslate: makeLibreSettings(requestTimeoutMs: 15_000)
            )
        )
        let model = SettingsWindowModel(bridge: bridge, keyMonitor: StubKeyMonitor())
        await model.reloadAllTabs()
        return (core, bridge, model, descriptor.settingsFields[0])
    }

    func testCommitPendingEditsSavesDraftsTypedOnEveryTab() async {
        let (core, bridge, model, field) = await makeSetup()
        model.general.beginDebounceEdit(value: 500)
        model.advanced.beginTimeoutEdit(value: 1234)
        model.providers.beginNumberEdit(providerId: "libretranslate", field: field, value: 2000)
        await model.commitPendingEdits()
        let debouncePatches = core.settingsPatches.filter { patch in
            patch.app?.debounceMs != nil
        }
        XCTAssertEqual(debouncePatches.count, 1)
        XCTAssertEqual(debouncePatches.first?.app?.debounceMs, 500)
        let timeoutPatches = core.settingsPatches.filter { patch in
            patch.app?.advanced != nil
        }
        XCTAssertEqual(timeoutPatches.count, 1)
        XCTAssertEqual(timeoutPatches.first?.app?.advanced?.requestTimeoutMs, 1234)
        let providerPatches = core.settingsPatches.filter { patch in
            !patch.providers.isEmpty
        }
        XCTAssertEqual(providerPatches.count, 1)
        XCTAssertEqual(
            providerPatches.first?.providers["libretranslate"]?.values[field.key],
            .number(value: 2000)
        )
        XCTAssertEqual(bridge.app.debounceMs, 500)
        XCTAssertEqual(bridge.app.advanced.requestTimeoutMs, 1234)
        XCTAssertEqual(
            model.providers.numberValue(providerId: "libretranslate", field: field),
            2000
        )
    }

    func testCommitPendingEditsWithoutDraftsSavesNothing() async {
        let (core, _, model, _) = await makeSetup()
        await model.commitPendingEdits()
        XCTAssertTrue(core.settingsPatches.isEmpty)
    }

    func testAWritebackOfACommittedValueDoesNotResurfaceAfterAReset() async {
        let (core, bridge, model, _) = await makeSetup()
        model.general.beginDebounceEdit(value: 5)
        model.general.beginDebounceEdit(value: 500)
        await model.commitPendingEdits()
        let patchesAfterTheCommittedEdit = core.settingsPatches.count
        model.general.beginDebounceEdit(value: 500)
        var resetSnapshot = core.snapshotValue
        resetSnapshot.app.debounceMs = 40
        core.snapshotValue = resetSnapshot
        await model.advanced.confirmReset()
        XCTAssertEqual(model.general.theme, .system)
        XCTAssertEqual(model.general.debounceValue, 40)
        XCTAssertNil(bridge.alertNotice)
        XCTAssertFalse(model.advanced.resetting)
        await model.commitPendingEdits()
        XCTAssertEqual(core.settingsPatches.count, patchesAfterTheCommittedEdit)
        XCTAssertEqual(model.general.displayedDebounceValue, 40)
    }

    func testCommitPendingEditsTwiceSavesEachDraftOnce() async {
        let (core, _, model, _) = await makeSetup()
        model.general.beginDebounceEdit(value: 500)
        await model.commitPendingEdits()
        let patchesAfterFirstCommit = core.settingsPatches.count
        await model.commitPendingEdits()
        XCTAssertEqual(core.settingsPatches.count, patchesAfterFirstCommit)
    }
}
