import XCTest

@MainActor
final class BootstrapAndSwitchTests: XCTestCase {
    private func makeCore(
        descriptors: [ProviderDescriptorDto],
        snapshot: SettingsSnapshot,
        responses: [String: ProviderSwitchResponse] = [:]
    ) -> FakeCore {
        let core = FakeCore()
        core.descriptorsValue = descriptors
        core.snapshotValue = snapshot
        core.switchResponses = responses
        return core
    }

    func testBootSwitchesToRestoredKnownProviderEvenWhenDisabled() async {
        let core = makeCore(
            descriptors: [makeDescriptor(id: "google"), makeDescriptor(id: "libretranslate")],
            snapshot: makeSnapshot(
                enabled: ["google": false, "libretranslate": true],
                active: makeSelection(providerId: "google")
            )
        )
        let viewModel = MainViewModel(core: core)
        await viewModel.bootstrap()
        XCTAssertEqual(core.switchCalls, ["google"])
        XCTAssertEqual(viewModel.activeProviderId, "google")
    }

    func testBootFallsBackToFirstEnabledDescriptor() async {
        let core = makeCore(
            descriptors: [makeDescriptor(id: "google"), makeDescriptor(id: "libretranslate")],
            snapshot: makeSnapshot(
                enabled: ["google": false, "libretranslate": true],
                active: makeSelection(providerId: "google")
            )
        )
        core.snapshotValue.app.activeProvider = makeSelection(providerId: "ghost")
        let viewModel = MainViewModel(core: core)
        await viewModel.bootstrap()
        XCTAssertEqual(core.switchCalls, ["libretranslate"])
    }

    func testBootWithNoEnabledProviderShowsNoSwitchAndNoPanes() async {
        let core = makeCore(
            descriptors: [makeDescriptor(id: "google")],
            snapshot: makeSnapshot(enabled: ["google": false])
        )
        let viewModel = MainViewModel(core: core)
        await viewModel.bootstrap()
        XCTAssertEqual(core.switchCalls, [])
        XCTAssertFalse(viewModel.hasConfiguredProvider)
        XCTAssertFalse(viewModel.canTranslate)
    }

    func testBootRestoresSavedSelectionAndReconcilesAgainstCatalog() async {
        let languages = [makeLanguage(code: "fr"), makeLanguage(code: "de")]
        let core = makeCore(
            descriptors: [makeDescriptor(id: "libretranslate")],
            snapshot: makeSnapshot(
                enabled: ["libretranslate": true],
                active: makeSelection(
                    providerId: "libretranslate",
                    source: .explicit(code: "fr"),
                    target: "de"
                )
            ),
            responses: ["libretranslate": makeSwitchResponse(languages: languages)]
        )
        let viewModel = MainViewModel(core: core)
        await viewModel.bootstrap()
        XCTAssertEqual(viewModel.selectedSourceCode, "fr")
        XCTAssertEqual(viewModel.targetLanguage, "de")
        XCTAssertTrue(viewModel.canTranslate)
    }

    func testBootSettingsFailureSurfacesErrorAndLeavesEmptyCatalog() async {
        let core = makeCore(
            descriptors: [makeDescriptor(id: "libretranslate")],
            snapshot: makeSnapshot(enabled: ["libretranslate": true])
        )
        core.settingsGetError = makeCoreError(message: "settings read failed")
        let viewModel = MainViewModel(core: core)
        await viewModel.bootstrap()
        XCTAssertEqual(core.switchCalls, [])
        XCTAssertFalse(viewModel.hasConfiguredProvider)
        XCTAssertEqual(viewModel.surfacedFailures.count, 1)
    }

    func testSwitchKeepsPairStillSupportedByNewCatalog() async {
        let core = makeCore(
            descriptors: [makeDescriptor(id: "a"), makeDescriptor(id: "b")],
            snapshot: makeSnapshot(
                enabled: ["a": true, "b": true],
                active: makeSelection(
                    providerId: "a",
                    source: .explicit(code: "en"),
                    target: "es"
                )
            ),
            responses: [
                "a": makeSwitchResponse(
                    languages: [makeLanguage(code: "en"), makeLanguage(code: "es")]
                ),
                "b": makeSwitchResponse(
                    languages: [makeLanguage(code: "en"), makeLanguage(code: "es")]
                ),
            ]
        )
        let viewModel = MainViewModel(core: core)
        await viewModel.bootstrap()
        await viewModel.switchProvider("b")
        XCTAssertEqual(viewModel.selectedSourceCode, "en")
        XCTAssertEqual(viewModel.targetLanguage, "es")
    }

    func testSwitchFallsBackToCoreSelectionWhenExplicitSourceLost() async {
        let core = makeCore(
            descriptors: [makeDescriptor(id: "a"), makeDescriptor(id: "b")],
            snapshot: makeSnapshot(
                enabled: ["a": true, "b": true],
                active: makeSelection(
                    providerId: "a",
                    source: .explicit(code: "zz"),
                    target: "en"
                )
            ),
            responses: [
                "a": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
                "b": makeSwitchResponse(
                    languages: [makeLanguage(code: "en")],
                    source: .auto,
                    target: "en"
                ),
            ]
        )
        let viewModel = MainViewModel(core: core)
        await viewModel.bootstrap()
        await viewModel.switchProvider("b")
        XCTAssertEqual(viewModel.sourceSelection, .auto)
        XCTAssertEqual(viewModel.targetLanguage, "en")
    }

    func testSwitchPicksFirstSupportedTargetWhenNothingSurvives() async {
        let core = makeCore(
            descriptors: [makeDescriptor(id: "a")],
            snapshot: makeSnapshot(enabled: ["a": true]),
            responses: [
                "a": makeSwitchResponse(
                    languages: [
                        makeLanguage(code: "eo", supportsTarget: false),
                        makeLanguage(code: "es"),
                    ]
                ),
            ]
        )
        let viewModel = MainViewModel(core: core)
        await viewModel.bootstrap()
        XCTAssertEqual(viewModel.targetLanguage, "es")
    }

    func testSwitchThrowClearsCapabilitiesLanguagesAndShowsShortError() async {
        let core = makeCore(
            descriptors: [makeDescriptor(id: "a")],
            snapshot: makeSnapshot(enabled: ["a": true]),
            responses: [
                "a": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            ]
        )
        let viewModel = MainViewModel(core: core)
        await viewModel.bootstrap()
        core.switchErrors["a"] = makeCoreError(message: "libretranslate: http 429 \u{2014} Too Many Requests")
        await viewModel.switchProvider("a")
        XCTAssertNil(viewModel.capabilities)
        XCTAssertEqual(viewModel.languages, [])
        XCTAssertFalse(viewModel.canTranslate)
        XCTAssertEqual(
            viewModel.providerError,
            "Provider rate-limited the request. Wait a moment and retry. Too Many Requests"
        )
    }

    func testSwitchWithInBandErrorShowsRawBannerAndDisabledPanes() async {
        let core = makeCore(
            descriptors: [makeDescriptor(id: "a")],
            snapshot: makeSnapshot(enabled: ["a": true]),
            responses: [
                "a": makeSwitchResponse(
                    capabilities: makeCapabilities(textTranslation: false),
                    error: "could not reach the endpoint"
                ),
            ]
        )
        let viewModel = MainViewModel(core: core)
        await viewModel.bootstrap()
        XCTAssertEqual(viewModel.providerError, "could not reach the endpoint")
        XCTAssertFalse(viewModel.canTranslate)
        viewModel.dismissProviderError()
        XCTAssertNil(viewModel.providerError)
        XCTAssertFalse(viewModel.canTranslate)
    }

    func testSwitchReschedulesOnlyWithNonBlankInput() async {
        let core = makeCore(
            descriptors: [makeDescriptor(id: "a"), makeDescriptor(id: "b")],
            snapshot: makeSnapshot(
                enabled: ["a": true, "b": true],
                active: makeSelection(providerId: "a")
            ),
            responses: [
                "a": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
                "b": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            ]
        )
        let viewModel = MainViewModel(core: core)
        await viewModel.bootstrap()
        await viewModel.switchProvider("b")
        XCTAssertEqual(core.translateCalls.count, 0)

        viewModel.onSourceInput("Hi")
        await viewModel.switchProvider("a")
        await waitForPendingWork()
        XCTAssertEqual(core.translateCalls.map { input in input.text }, ["Hi"])
    }

    func testSwitchPersistsReconciledSelection() async {
        let core = makeCore(
            descriptors: [makeDescriptor(id: "a")],
            snapshot: makeSnapshot(enabled: ["a": true]),
            responses: [
                "a": makeSwitchResponse(
                    languages: [makeLanguage(code: "en")],
                    target: "en"
                ),
            ]
        )
        let viewModel = MainViewModel(core: core)
        await viewModel.bootstrap()
        let lastPatch = core.settingsPatches.last
        let decoded = lastPatch.flatMap { patch in
            patch.app.flatMap { text in SettingsAppPatch.decodedObject(from: text) }
        }
        let selection = decoded?["activeProvider"] as? [String: Any]
        XCTAssertEqual(selection?["providerId"] as? String, "a")
        XCTAssertEqual(selection?["targetLanguage"] as? String, "en")
    }
}
