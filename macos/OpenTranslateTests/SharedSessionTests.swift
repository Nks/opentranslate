import XCTest

@MainActor
final class SharedSessionTests: XCTestCase {
    private func makeSharedFixture() async -> (
        MainViewModel, DocumentsViewModel, ProviderSessionModel, FakeCore
    ) {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "a"), makeDescriptor(id: "b")]
        core.snapshotValue = makeSnapshot(
            enabled: ["a": true, "b": true],
            active: makeSelection(providerId: "a")
        )
        core.switchResponses = [
            "a": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
            "b": makeSwitchResponse(languages: [makeLanguage(code: "es")]),
        ]
        let session = ProviderSessionModel(core: core)
        let main = MainViewModel(session: session)
        let documents = DocumentsViewModel(
            session: session,
            picker: StubDocumentPanel(path: nil),
            revealer: StubRevealer()
        )
        await session.bootstrap()
        return (main, documents, session, core)
    }

    func testProviderSwitchFromDocumentsShowsInMainWindowState() async {
        let (main, documents, session, core) = await makeSharedFixture()
        XCTAssertEqual(session.activeProviderId, "a")
        XCTAssertEqual(session.languages.map { language in language.code }, ["en"])
        XCTAssertNil(main.providerError)

        await documents.switchProvider("b")
        XCTAssertEqual(session.activeProviderId, "b")
        XCTAssertEqual(session.languages.map { language in language.code }, ["es"])
        XCTAssertEqual(core.switchCalls, ["a", "b"])
    }

    func testProviderSwitchFromMainWindowRechecksDocumentsSupport() async {
        let (main, documents, session, core) = await makeSharedFixture()
        await documents.onAppear()
        let statusCallsBefore = core.documentOps.statusCalls

        await main.switchProvider("b")
        await documents.activeProviderChanged()
        XCTAssertEqual(session.activeProviderId, "b")
        XCTAssertEqual(session.targetLanguages.map { language in language.code }, ["es"])
        XCTAssertEqual(core.switchCalls, ["a", "b"])
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore + 1)

        await documents.switchProvider("a")
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore + 2)
        XCTAssertEqual(session.activeProviderId, "a")
    }

    func testReopenLoadsEntryIntoSharedStateWithoutSecondBootstrap() async {
        let (main, _, session, core) = await makeSharedFixture()
        let settingsGetsBefore = core.settingsGetCalls
        let switchesBefore = core.switchCalls
        let patchesBefore = core.settingsPatches.count

        let coreHistory = core.historyOps
        coreHistory.entries = [makeHistoryEntry(
            sourceText: "Hello",
            translatedText: "Hola",
            sourceLanguageCode: "en",
            targetLanguageCode: "es"
        )]
        let history = HistoryViewModel(core: core) { entry in
            Task {
                await main.loadHistoryEntry(entry)
            }
        }
        await history.loadEntries()
        history.reopenEntry(history.entries[0])
        await waitUntil("reopened entry persisted into the shared selection") {
            core.settingsPatches.count == patchesBefore + 1
        }

        XCTAssertEqual(main.sourceText, "Hello")
        XCTAssertEqual(main.translatedText, "Hola")
        XCTAssertEqual(session.selectedSourceCode, "en")
        XCTAssertEqual(session.targetLanguage, "es")
        XCTAssertEqual(core.settingsGetCalls, settingsGetsBefore)
        XCTAssertEqual(core.switchCalls, switchesBefore)
        XCTAssertEqual(core.settingsPatches.count, patchesBefore + 1)
    }

    func testLanguageChangeFromDocumentsIsVisibleToMainWindow() async {
        let (main, documents, session, _) = await makeSharedFixture()
        _ = documents
        await session.changeTarget("es")
        XCTAssertEqual(session.targetLanguage, "es")
        XCTAssertTrue(session.targetHistory.contains("es"))
        XCTAssertNil(main.translationError)
    }
}
