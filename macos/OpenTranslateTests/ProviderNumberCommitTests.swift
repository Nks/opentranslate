import XCTest

@MainActor
final class ProviderNumberCommitTests: XCTestCase {
    private func makeSetup() async -> (
        FakeCore,
        SettingsDataBridge,
        ProvidersSettingsViewModel,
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
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        return (core, bridge, viewModel, descriptor.settingsFields[0])
    }

    private func lastProviderValue(
        _ core: FakeCore,
        fieldKey: String
    ) -> ProviderValue? {
        core.settingsPatches.last?.providers["libretranslate"]?.values[fieldKey]
    }

    func testTypingProviderNumberDoesNotSave() async {
        let (core, _, viewModel, field) = await makeSetup()
        viewModel.beginNumberEdit(providerId: "libretranslate", field: field, value: 2)
        viewModel.beginNumberEdit(providerId: "libretranslate", field: field, value: 2000)
        XCTAssertTrue(core.settingsPatches.isEmpty)
        XCTAssertEqual(
            viewModel.displayedNumberValue(providerId: "libretranslate", field: field),
            2000
        )
        XCTAssertEqual(viewModel.numberValue(providerId: "libretranslate", field: field), 15_000)
    }

    func testCommittingProviderNumberSavesOnce() async {
        let (core, _, viewModel, field) = await makeSetup()
        viewModel.beginNumberEdit(providerId: "libretranslate", field: field, value: 2)
        viewModel.beginNumberEdit(providerId: "libretranslate", field: field, value: 2000)
        await viewModel.commitNumberEdit(providerId: "libretranslate", field: field)
        let patches = core.settingsPatches.filter { patch in
            !patch.providers.isEmpty
        }
        XCTAssertEqual(patches.count, 1)
        XCTAssertEqual(lastProviderValue(core, fieldKey: field.key), .number(value: 2000))
        XCTAssertEqual(viewModel.numberValue(providerId: "libretranslate", field: field), 2000)
    }

    func testCommittingEmptyProviderNumberKeepsStoredValue() async {
        let (core, _, viewModel, field) = await makeSetup()
        viewModel.beginNumberEdit(providerId: "libretranslate", field: field, value: nil)
        await viewModel.commitNumberEdit(providerId: "libretranslate", field: field)
        XCTAssertTrue(core.settingsPatches.isEmpty)
        XCTAssertEqual(
            viewModel.displayedNumberValue(providerId: "libretranslate", field: field),
            15_000
        )
    }

    func testStepperChangeClearsPendingNumberDraft() async {
        let (core, _, viewModel, field) = await makeSetup()
        viewModel.beginNumberEdit(providerId: "libretranslate", field: field, value: 2000)
        await viewModel.changeNumber(providerId: "libretranslate", field: field, value: 2001)
        let patches = core.settingsPatches.filter { patch in
            !patch.providers.isEmpty
        }
        XCTAssertEqual(patches.count, 1)
        XCTAssertEqual(lastProviderValue(core, fieldKey: field.key), .number(value: 2001))
        await viewModel.commitNumberEdit(providerId: "libretranslate", field: field)
        let patchesAfterCommit = core.settingsPatches.filter { patch in
            !patch.providers.isEmpty
        }
        XCTAssertEqual(patchesAfterCommit.count, 1)
        XCTAssertEqual(
            viewModel.displayedNumberValue(providerId: "libretranslate", field: field),
            2001
        )
    }

    func testCommittingUnchangedProviderNumberSavesNothing() async {
        let (core, _, viewModel, field) = await makeSetup()
        viewModel.beginNumberEdit(providerId: "libretranslate", field: field, value: 15_000)
        await viewModel.commitNumberEdit(providerId: "libretranslate", field: field)
        XCTAssertTrue(core.settingsPatches.isEmpty)
    }

    func testFieldFocusedBeforeTheSnapshotLoadsShowsTheLoadedValueAndSavesNothing() async {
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
                libretranslate: makeLibreSettings(requestTimeoutMs: 25_000)
            )
        )
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        let field = descriptor.settingsFields[0]
        viewModel.beginNumberEdit(providerId: "libretranslate", field: field, value: nil)
        await viewModel.reload()
        XCTAssertEqual(
            viewModel.displayedNumberValue(providerId: "libretranslate", field: field),
            25_000
        )
        await viewModel.commitNumberEdit(providerId: "libretranslate", field: field)
        XCTAssertTrue(core.settingsPatches.isEmpty)
    }

    func testCommittingRefusedProviderNumberShowsCoreMessageAndKeepsStoredValue() async {
        let (core, bridge, viewModel, field) = await makeSetup()
        core.settingsUpdateError = makeCoreError(
            message: "Invalid settings patch for provider libretranslate: requestTimeoutMs"
        )
        viewModel.beginNumberEdit(providerId: "libretranslate", field: field, value: 0)
        await viewModel.commitNumberEdit(providerId: "libretranslate", field: field)
        let patches = core.settingsPatches.filter { patch in
            !patch.providers.isEmpty
        }
        XCTAssertEqual(patches.count, 1)
        XCTAssertEqual(
            bridge.saveMessage,
            "Error: Invalid settings patch for provider libretranslate: requestTimeoutMs"
        )
        XCTAssertEqual(
            viewModel.numberValue(providerId: "libretranslate", field: field),
            15_000
        )
        XCTAssertEqual(
            viewModel.displayedNumberValue(providerId: "libretranslate", field: field),
            15_000
        )
    }
}
