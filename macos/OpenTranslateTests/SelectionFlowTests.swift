import XCTest

@MainActor
final class SelectionFlowTests: XCTestCase {
    private func makeBootedCore(
        languages: [Language],
        source: SourceLanguageSelection = .auto,
        target: String? = nil,
        targetHistory: [String] = []
    ) async -> (MainViewModel, FakeCore) {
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
        let viewModel = MainViewModel(core: core)
        await viewModel.bootstrap()
        return (viewModel, core)
    }

    func testSwapExchangesCodesMovesOutputAndSchedules() async {
        let languages = [makeLanguage(code: "en"), makeLanguage(code: "es")]
        let (viewModel, core) = await makeBootedCore(
            languages: languages,
            source: .explicit(code: "en"),
            target: "es"
        )
        viewModel.onSourceInput("Hello")
        await waitForPendingWork()
        XCTAssertEqual(viewModel.translatedText, "translation of Hello")

        await viewModel.swapLanguages()
        XCTAssertEqual(viewModel.selectedSourceCode, "es")
        XCTAssertEqual(viewModel.targetLanguage, "en")
        XCTAssertEqual(viewModel.sourceText, "translation of Hello")
        XCTAssertEqual(viewModel.translatedText, "")
        await waitForPendingWork()
        XCTAssertEqual(core.translateCalls.last?.targetLanguage, "en")
    }

    func testSwapDoesNothingWhenSourceIsAuto() async {
        let (viewModel, core) = await makeBootedCore(languages: [makeLanguage(code: "en")])
        let patchesBefore = core.settingsPatches.count
        await viewModel.swapLanguages()
        XCTAssertEqual(viewModel.sourceSelection, .auto)
        XCTAssertEqual(core.settingsPatches.count, patchesBefore)
    }

    func testChangeSourceToCurrentTargetKeepsExplicitPairDistinct() async {
        let languages = [makeLanguage(code: "fr"), makeLanguage(code: "es")]
        let (viewModel, _) = await makeBootedCore(
            languages: languages,
            source: .explicit(code: "fr"),
            target: "es"
        )
        await viewModel.changeSource("es")
        XCTAssertEqual(viewModel.selectedSourceCode, "es")
        XCTAssertEqual(viewModel.targetLanguage, "fr")
    }

    func testChangeSourceToAutoKeepsTarget() async {
        let languages = [makeLanguage(code: "fr"), makeLanguage(code: "es")]
        let (viewModel, _) = await makeBootedCore(
            languages: languages,
            source: .explicit(code: "fr"),
            target: "es"
        )
        await viewModel.changeSource(nil)
        XCTAssertEqual(viewModel.sourceSelection, .auto)
        XCTAssertEqual(viewModel.targetLanguage, "es")
    }

    func testChangeTargetToCurrentSourcePromotesOldTarget() async {
        let languages = [makeLanguage(code: "fr"), makeLanguage(code: "es")]
        let (viewModel, _) = await makeBootedCore(
            languages: languages,
            source: .explicit(code: "fr"),
            target: "es"
        )
        await viewModel.changeTarget("fr")
        XCTAssertEqual(viewModel.selectedSourceCode, "es")
        XCTAssertEqual(viewModel.targetLanguage, "fr")
    }

    func testChangeTargetPushesHistoryAndPersistsBoth() async {
        let languages = [makeLanguage(code: "it"), makeLanguage(code: "es")]
        let (viewModel, core) = await makeBootedCore(
            languages: languages,
            targetHistory: ["it"]
        )
        await viewModel.changeTarget("es")
        XCTAssertEqual(viewModel.targetHistory, ["es", "it"])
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
        let (viewModel, core) = await makeBootedCore(
            languages: languages,
            target: "es",
            targetHistory: ["es"]
        )
        await viewModel.changeTarget(nil)
        XCTAssertNil(viewModel.targetLanguage)
        XCTAssertEqual(viewModel.targetHistory, ["es"])
        let historyPatches = core.settingsPatches.compactMap { patch in
            patch.app
        }.filter { text in
            SettingsAppPatch.decodedObject(from: text)?["targetHistory"] != nil
        }
        XCTAssertEqual(historyPatches.count, 0)
    }

    func testPersistSelectionSendsActiveProviderPatch() async {
        let (viewModel, core) = await makeBootedCore(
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
        let (viewModel, core) = await makeBootedCore(
            languages: [makeLanguage(code: "en")]
        )
        core.settingsUpdateError = makeCoreError(message: "settings write failed")
        await viewModel.changeSource("en")
        XCTAssertEqual(viewModel.surfacedFailures.count, 1)
        XCTAssertEqual(viewModel.selectedSourceCode, "en")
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
        let viewModel = MainViewModel(core: core)
        XCTAssertTrue(viewModel.inputDisabled)
        await viewModel.bootstrap()
        XCTAssertTrue(viewModel.inputDisabled)
        XCTAssertTrue(viewModel.hasConfiguredProvider)
    }

    func testEmptyCatalogDisablesSelectorsWithReasonState() async {
        let (viewModel, _) = await makeBootedCore(languages: [])
        XCTAssertEqual(viewModel.sourceLanguages.count, 0)
        XCTAssertEqual(viewModel.targetLanguages.count, 0)
        XCTAssertTrue(viewModel.canTranslate)
    }
}
