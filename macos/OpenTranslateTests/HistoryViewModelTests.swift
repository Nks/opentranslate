import XCTest

@MainActor
final class HistoryViewModelTests: XCTestCase {
    private final class ReopenedBox: @unchecked Sendable {
        var entries: [HistoryEntry] = []
    }

    private func makeViewModel(
        entries: [HistoryEntry] = []
    ) -> (HistoryViewModel, FakeCore, ReopenedBox) {
        let core = FakeCore()
        core.historyOps.entries = entries
        let box = ReopenedBox()
        let viewModel = HistoryViewModel(core: core) { entry in
            box.entries.append(entry)
        }
        return (viewModel, core, box)
    }

    func testLoadEntriesListsAndNeverReadsSettings() async {
        let (viewModel, core, _) = makeViewModel(entries: [makeHistoryEntry()])
        await viewModel.loadEntries()
        XCTAssertEqual(core.historyOps.listCalls.count, 1)
        XCTAssertEqual(viewModel.entries.count, 1)
        XCTAssertFalse(viewModel.loading)
        XCTAssertEqual(core.settingsGetCalls, 0)
    }

    func testListFailureShowsRawMessageWithoutCards() async {
        let (viewModel, core, _) = makeViewModel()
        core.historyOps.listError = makeCoreError(message: "History store is unavailable.")
        await viewModel.loadEntries()
        XCTAssertEqual(viewModel.error, "History store is unavailable.")
        XCTAssertFalse(viewModel.hasEntries)
    }

    func testSearchUsesRawQueryWhenTrimmedNonEmpty() async {
        let (viewModel, core, _) = makeViewModel(entries: [makeHistoryEntry()])
        viewModel.searchQuery = " cat "
        await viewModel.loadEntries()
        XCTAssertEqual(core.historyOps.searchCalls.count, 1)
        XCTAssertEqual(core.historyOps.searchCalls.first?.query, " cat ")
        XCTAssertEqual(core.historyOps.listCalls.count, 0)
    }

    func testWhitespaceOnlyQueryReloadsFullList() async {
        let (viewModel, core, _) = makeViewModel()
        viewModel.searchQuery = " \n "
        await viewModel.loadEntries()
        XCTAssertEqual(core.historyOps.listCalls.count, 1)
        XCTAssertEqual(core.historyOps.searchCalls.count, 0)
    }

    func testDebouncedSearchFiresOnceWithLatestQuery() async {
        let (viewModel, core, _) = makeViewModel(entries: [makeHistoryEntry(sourceText: "cat")])
        viewModel.onSearchInput("c")
        viewModel.onSearchInput("ca")
        viewModel.onSearchInput("cat")
        if let pendingSearch = viewModel.scheduledTask {
            await pendingSearch.value
        }
        XCTAssertEqual(core.historyOps.searchCalls.count, 1)
        XCTAssertEqual(core.historyOps.searchCalls.first?.query, "cat")
        XCTAssertEqual(viewModel.entries.count, 1)
    }

    func testSearchEmptyResultKeepsRawQueryForEmptyState() async {
        let (viewModel, _, _) = makeViewModel(entries: [makeHistoryEntry()])
        viewModel.searchQuery = "zzz"
        await viewModel.loadEntries()
        XCTAssertFalse(viewModel.hasEntries)
        XCTAssertFalse(viewModel.searchQuery.isEmpty)
    }

    func testDeleteRemovesRowAfterCoreSuccess() async {
        let (viewModel, core, _) = makeViewModel(entries: [
            makeHistoryEntry(id: "a"),
            makeHistoryEntry(id: "b"),
        ])
        await viewModel.loadEntries()
        await viewModel.deleteEntry(id: "a")
        XCTAssertEqual(core.historyOps.deleteCalls, ["a"])
        XCTAssertEqual(viewModel.entries.map { entry in entry.id }, ["b"])
        XCTAssertNil(viewModel.error)
    }

    func testDeleteFailureKeepsRowsAndShowsError() async {
        let (viewModel, core, _) = makeViewModel(entries: [makeHistoryEntry(id: "a")])
        await viewModel.loadEntries()
        core.historyOps.deleteError = makeCoreError(message: "history delete failed")
        await viewModel.deleteEntry(id: "a")
        XCTAssertEqual(viewModel.entries.count, 1)
        XCTAssertEqual(viewModel.error, "history delete failed")
    }

    func testClearAllEmptiesRowsWithoutConfirmation() async {
        let (viewModel, core, _) = makeViewModel(entries: [makeHistoryEntry()])
        await viewModel.loadEntries()
        await viewModel.clearAll()
        XCTAssertEqual(core.historyOps.clearCalls, 1)
        XCTAssertTrue(viewModel.entries.isEmpty)
        XCTAssertFalse(viewModel.hasEntries)
    }

    func testClearFailureSetsErrorWithRowsStillInState() async {
        let (viewModel, core, _) = makeViewModel(entries: [makeHistoryEntry()])
        await viewModel.loadEntries()
        core.historyOps.clearError = makeCoreError(message: "history clear failed")
        await viewModel.clearAll()
        XCTAssertEqual(viewModel.entries.count, 1)
        XCTAssertEqual(viewModel.error, "history clear failed")
    }

    func testReopenHandsEntryToInjectedHandler() async {
        let (viewModel, _, box) = makeViewModel(entries: [makeHistoryEntry(id: "a")])
        await viewModel.loadEntries()
        viewModel.reopenEntry(viewModel.entries[0])
        XCTAssertEqual(box.entries.map { entry in entry.id }, ["a"])
    }

    func testReopenLoadsEntryIntoMainEditorAndPersistsPair() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(enabled: ["libretranslate": true])
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(
                languages: [makeLanguage(code: "en"), makeLanguage(code: "es")]
            ),
        ]
        let (main, session) = makeMainFlow(core: core)
        await main.bootstrap()
        let patchesBefore = core.settingsPatches.count

        await main.loadHistoryEntry(makeHistoryEntry(
            sourceText: "Hello",
            translatedText: "Hola",
            sourceLanguageCode: "en",
            targetLanguageCode: "es"
        ))
        XCTAssertEqual(main.sourceText, "Hello")
        XCTAssertEqual(main.translatedText, "Hola")
        XCTAssertEqual(session.selectedSourceCode, "en")
        XCTAssertEqual(session.targetLanguage, "es")
        let patch = core.settingsPatches.last?.app ?? ""
        let selection = SettingsAppPatch.decodedObject(from: patch)?["activeProvider"]
            as? [String: Any]
        XCTAssertEqual(selection?["providerId"] as? String, "libretranslate")
        let sourceSelection = selection?["sourceSelection"] as? [String: Any]
        XCTAssertEqual(sourceSelection?["mode"] as? String, "explicit")
        XCTAssertEqual(sourceSelection?["code"] as? String, "en")
        XCTAssertEqual(selection?["targetLanguage"] as? String, "es")

        await main.loadHistoryEntry(makeHistoryEntry(sourceLanguageCode: ""))
        XCTAssertEqual(session.selectedSourceCode, "en")

        await main.loadHistoryEntry(makeHistoryEntry(sourceLanguageCode: "auto"))
        XCTAssertEqual(session.sourceSelection, .explicit(code: "auto"))
        XCTAssertEqual(core.settingsPatches.count, patchesBefore + 3)
    }

    func testSettingsSaveAfterReopenKeepsReopenedPair() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(
            enabled: ["libretranslate": true],
            active: makeSelection(
                providerId: "libretranslate",
                source: .explicit(code: "de"),
                target: "fr"
            )
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(
                languages: [
                    makeLanguage(code: "de"),
                    makeLanguage(code: "fr"),
                    makeLanguage(code: "en"),
                    makeLanguage(code: "es"),
                ]
            ),
        ]
        let (main, session) = makeMainFlow(core: core)
        await main.bootstrap()
        XCTAssertEqual(session.selectedSourceCode, "de")
        XCTAssertEqual(session.targetLanguage, "fr")

        await main.loadHistoryEntry(makeHistoryEntry(
            sourceLanguageCode: "en",
            targetLanguageCode: "es"
        ))
        let patch = core.settingsPatches.last?.app ?? ""
        let selection = SettingsAppPatch.decodedObject(from: patch)?["activeProvider"]
            as? [String: Any]
        let sourceSelection = selection?["sourceSelection"] as? [String: Any]
        XCTAssertEqual(sourceSelection?["mode"] as? String, "explicit")
        XCTAssertEqual(sourceSelection?["code"] as? String, "en")
        XCTAssertEqual(selection?["targetLanguage"] as? String, "es")

        var savedSnapshot = core.snapshotValue
        savedSnapshot.app.activeProvider = makeSelection(
            providerId: "libretranslate",
            source: .explicit(code: "en"),
            target: "es"
        )
        core.snapshotValue = savedSnapshot
        await main.bootstrap()

        XCTAssertEqual(session.selectedSourceCode, "en")
        XCTAssertEqual(session.targetLanguage, "es")
    }

    func testReopenFromHistoryKeepsQueuedTranslationOutOfCoreUntilTyping() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(enabled: ["libretranslate": true])
        core.switchResponses = ["libretranslate": makeSwitchResponse(
            languages: [makeLanguage(code: "en")]
        )]
        let (main, _) = makeMainFlow(core: core)
        await main.bootstrap()
        await main.loadHistoryEntry(makeHistoryEntry(sourceText: "Hello", translatedText: "Hola"))
        XCTAssertNil(main.scheduledTask)
        XCTAssertEqual(core.translateCalls.count, 0)
    }
}
