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
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        XCTAssertEqual(core.switchCalls, ["google"])
        XCTAssertEqual(session.activeProviderId, "google")
    }

    func testBootFallsBackToFirstEnabledDescriptor() async {
        let core = makeCore(
            descriptors: [makeDescriptor(id: "google"), makeDescriptor(id: "libretranslate")],
            snapshot: makeSnapshot(
                enabled: ["google": false, "libretranslate": true],
                active: makeSelection(providerId: "ghost")
            )
        )
        let (viewModel, _) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        XCTAssertEqual(core.switchCalls, ["libretranslate"])
    }

    func testBootWithNoEnabledProviderShowsNoSwitchAndNoPanes() async {
        let core = makeCore(
            descriptors: [makeDescriptor(id: "google")],
            snapshot: makeSnapshot(enabled: ["google": false])
        )
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        XCTAssertEqual(core.switchCalls, [])
        XCTAssertFalse(session.hasConfiguredProvider)
        XCTAssertFalse(session.canTranslate)
    }

    func testSelectedProviderDisplayNameTracksActiveAndUnsetSession() async {
        let core = makeCore(
            descriptors: [makeDescriptor(id: "libretranslate", displayName: "LibreTranslate")],
            snapshot: makeSnapshot(
                enabled: ["libretranslate": true],
                active: makeSelection(providerId: "libretranslate")
            ),
            responses: [
                "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            ]
        )
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        XCTAssertEqual(session.selectedProviderDisplayName, "LibreTranslate")

        let unsetCore = makeCore(
            descriptors: [makeDescriptor(id: "google", displayName: "Google Cloud Translation")],
            snapshot: makeSnapshot(enabled: ["google": false])
        )
        let (unsetViewModel, unsetSession) = makeMainFlow(core: unsetCore)
        await unsetViewModel.bootstrap()
        XCTAssertNil(unsetSession.selectedProviderDisplayName)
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
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        XCTAssertEqual(session.selectedSourceCode, "fr")
        XCTAssertEqual(session.targetLanguage, "de")
        XCTAssertTrue(session.canTranslate)
    }

    func testBootSettingsFailureSurfacesErrorAndLeavesEmptyCatalog() async {
        let core = makeCore(
            descriptors: [makeDescriptor(id: "libretranslate")],
            snapshot: makeSnapshot(enabled: ["libretranslate": true])
        )
        core.settingsGetError = makeCoreError(message: "settings read failed")
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        XCTAssertEqual(core.switchCalls, [])
        XCTAssertFalse(session.hasConfiguredProvider)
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
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        await viewModel.switchProvider("b")
        XCTAssertEqual(session.selectedSourceCode, "en")
        XCTAssertEqual(session.targetLanguage, "es")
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
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        await viewModel.switchProvider("b")
        XCTAssertEqual(session.sourceSelection, .auto)
        XCTAssertEqual(session.targetLanguage, "en")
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
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        XCTAssertEqual(session.targetLanguage, "es")
    }

    func testSwitchThrowClearsCapabilitiesLanguagesAndShowsShortError() async {
        let core = makeCore(
            descriptors: [makeDescriptor(id: "a")],
            snapshot: makeSnapshot(enabled: ["a": true]),
            responses: [
                "a": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            ]
        )
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        core.switchErrors["a"] = makeCoreError(message: "libretranslate: http 429 \u{2014} Too Many Requests")
        await viewModel.switchProvider("a")
        XCTAssertNil(session.capabilities)
        XCTAssertEqual(session.languages, [])
        XCTAssertFalse(session.canTranslate)
        XCTAssertEqual(
            session.providerError,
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
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        XCTAssertEqual(session.providerError, "could not reach the endpoint")
        XCTAssertFalse(session.canTranslate)
        viewModel.dismissProviderError()
        XCTAssertNil(session.providerError)
        XCTAssertFalse(session.canTranslate)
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
        let (viewModel, _) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        await viewModel.switchProvider("b")
        XCTAssertEqual(core.translateCalls.count, 0)

        viewModel.onSourceInput("Hi")
        await viewModel.switchProvider("a")
        await viewModel.scheduledTask?.value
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
        let (viewModel, _) = makeMainFlow(core: core)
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
