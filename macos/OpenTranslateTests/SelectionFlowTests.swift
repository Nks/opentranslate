import XCTest

@MainActor
final class SelectionFlowTests: XCTestCase {
    private func makeBootedCore(
        languages: [Language],
        source: SourceLanguageSelection = .auto,
        target: String? = nil,
        targetHistory: [String] = []
    ) async -> (MainViewModel, ProviderSessionModel, FakeCore) {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(
            enabled: ["libretranslate": true],
            active: makeSelection(
                providerId: "libretranslate",
                source: source,
                target: target
            ),
            targetHistory: targetHistory
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: languages),
        ]
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        return (viewModel, session, core)
    }

    func testSwapExchangesCodesMovesOutputAndSchedules() async {
        let languages = [makeLanguage(code: "en"), makeLanguage(code: "es")]
        let (viewModel, session, core) = await makeBootedCore(
            languages: languages,
            source: .explicit(code: "en"),
            target: "es"
        )
        viewModel.onSourceInput("Hello")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(viewModel.translatedText, "translation of Hello")

        await viewModel.swapLanguages()
        XCTAssertEqual(session.selectedSourceCode, "es")
        XCTAssertEqual(session.targetLanguage, "en")
        XCTAssertEqual(viewModel.sourceText, "translation of Hello")
        XCTAssertEqual(viewModel.translatedText, "")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(core.translateCalls.last?.targetLanguage, "en")
    }

    func testSwapDoesNothingWhenSourceIsAuto() async {
        let (viewModel, session, core) = await makeBootedCore(languages: [makeLanguage(code: "en")])
        let patchesBefore = core.settingsPatches.count
        await viewModel.swapLanguages()
        XCTAssertEqual(session.sourceSelection, .auto)
        XCTAssertEqual(core.settingsPatches.count, patchesBefore)
    }

    func testChangeSourceToCurrentTargetKeepsExplicitPairDistinct() async {
        let languages = [makeLanguage(code: "fr"), makeLanguage(code: "es")]
        let (viewModel, session, _) = await makeBootedCore(
            languages: languages,
            source: .explicit(code: "fr"),
            target: "es"
        )
        await viewModel.changeSource("es")
        XCTAssertEqual(session.selectedSourceCode, "es")
        XCTAssertEqual(session.targetLanguage, "fr")
    }

    func testChangeSourceToAutoKeepsTarget() async {
        let languages = [makeLanguage(code: "fr"), makeLanguage(code: "es")]
        let (viewModel, session, _) = await makeBootedCore(
            languages: languages,
            source: .explicit(code: "fr"),
            target: "es"
        )
        await viewModel.changeSource(nil)
        XCTAssertEqual(session.sourceSelection, .auto)
        XCTAssertEqual(session.targetLanguage, "es")
    }

    func testChangeTargetToCurrentSourcePromotesOldTarget() async {
        let languages = [makeLanguage(code: "fr"), makeLanguage(code: "es")]
        let (viewModel, session, _) = await makeBootedCore(
            languages: languages,
            source: .explicit(code: "fr"),
            target: "es"
        )
        await viewModel.changeTarget("fr")
        XCTAssertEqual(session.selectedSourceCode, "es")
        XCTAssertEqual(session.targetLanguage, "fr")
    }

    func testChangeTargetPushesHistoryAndPersistsBoth() async {
        let languages = [makeLanguage(code: "it"), makeLanguage(code: "es")]
        let (viewModel, session, core) = await makeBootedCore(
            languages: languages,
            targetHistory: ["it"]
        )
        await viewModel.changeTarget("es")
        XCTAssertEqual(session.targetHistory, ["es", "it"])
        let historyPatches = core.settingsPatches.compactMap { patch in
            patch.app
        }.filter { text in
            SettingsAppPatch.decodedObject(from: text)?["targetHistory"] != nil
        }
        XCTAssertEqual(historyPatches.count, 1)
        XCTAssertEqual(
            SettingsAppPatch.decodedObject(from: historyPatches.first ?? "")?["targetHistory"]
                as? [String],
            ["es", "it"]
        )
    }

    func testClearingTargetPersistsNullWithoutHistoryPush() async {
        let languages = [makeLanguage(code: "es")]
        let (viewModel, session, core) = await makeBootedCore(
            languages: languages,
            target: "es",
            targetHistory: ["es"]
        )
        await viewModel.changeTarget(nil)
        XCTAssertNil(session.targetLanguage)
        XCTAssertEqual(session.targetHistory, ["es"])
        let historyPatches = core.settingsPatches.compactMap { patch in
            patch.app
        }.filter { text in
            SettingsAppPatch.decodedObject(from: text)?["targetHistory"] != nil
        }
        XCTAssertEqual(historyPatches.count, 0)
    }

    func testPersistSelectionSendsActiveProviderPatch() async {
        let (viewModel, _, core) = await makeBootedCore(
            languages: [makeLanguage(code: "en")]
        )
        let patch = core.settingsPatches.first?.app ?? ""
        let selection = SettingsAppPatch.decodedObject(from: patch)?["activeProvider"]
            as? [String: Any]
        XCTAssertEqual(selection?["providerId"] as? String, "libretranslate")
        let sourceSelection = selection?["sourceSelection"] as? [String: Any]
        XCTAssertEqual(sourceSelection?["mode"] as? String, "auto")
    }

    func testSettingsUpdateFailureSurfaces() async {
        let (viewModel, session, core) = await makeBootedCore(
            languages: [makeLanguage(code: "en")]
        )
        core.settingsUpdateError = makeCoreError(message: "settings write failed")
        await viewModel.changeSource("en")
        XCTAssertEqual(viewModel.surfacedFailures.count, 1)
        XCTAssertEqual(session.selectedSourceCode, "en")
    }

    func testInputDisabledUntilCapabilitiesArrive() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(enabled: ["libretranslate": true])
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(
                languages: [makeLanguage(code: "en")],
                capabilities: makeCapabilities(textTranslation: false)
            ),
        ]
        let (viewModel, session) = makeMainFlow(core: core)
        XCTAssertTrue(viewModel.inputDisabled)
        await viewModel.bootstrap()
        XCTAssertTrue(viewModel.inputDisabled)
        XCTAssertTrue(session.hasConfiguredProvider)
    }

    func testEmptyCatalogDisablesSelectorsWithReasonState() async {
        let (viewModel, session, _) = await makeBootedCore(languages: [])
        XCTAssertEqual(session.sourceLanguages.count, 0)
        XCTAssertEqual(session.targetLanguages.count, 0)
        XCTAssertTrue(session.canTranslate)
    }
}
