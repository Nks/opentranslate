import XCTest

@MainActor
final class MainWorkspaceStateTests: XCTestCase {
    private func makeCore(
        languages: [Language],
        switchError: CoreError? = nil,
        switchDelayNanoseconds: UInt64 = 0
    ) -> FakeCore {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(
            enabled: ["libretranslate": true],
            active: makeSelection(providerId: "libretranslate")
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: languages),
        ]
        core.switchDelayNanoseconds = switchDelayNanoseconds
        if let switchError {
            core.switchErrors["libretranslate"] = switchError
        }
        return core
    }

    func testEmptyCatalogAfterSuccessfulSwitchChoosesEmptyCatalogState() async {
        let core = makeCore(languages: [])
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        XCTAssertTrue(session.hasEmptyCatalog)
        XCTAssertEqual(viewModel.workspaceState, .emptyCatalog)
    }

    func testCatalogWithLanguagesChoosesEditorState() async {
        let core = makeCore(languages: [makeLanguage(code: "en")])
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        XCTAssertFalse(session.hasEmptyCatalog)
        XCTAssertEqual(viewModel.workspaceState, .editor)
    }

    func testNoEnabledProviderChoosesConfigureProviderState() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(enabled: [:])
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        XCTAssertFalse(session.hasEmptyCatalog)
        XCTAssertFalse(session.hasConfiguredProvider)
        XCTAssertEqual(viewModel.workspaceState, .configureProvider)
    }

    func testSwitchInFlightNeverChoosesEmptyCatalogState() async {
        let core = makeCore(
            languages: [makeLanguage(code: "en")],
            switchDelayNanoseconds: 120_000_000
        )
        let (viewModel, session) = makeMainFlow(core: core)
        let boot = Task {
            await viewModel.bootstrap()
        }
        await waitUntil("the bootstrap switch is loading the catalog") {
            session.providerLoading
        }
        XCTAssertFalse(session.hasEmptyCatalog)
        XCTAssertEqual(viewModel.workspaceState, .editor)
        await boot.value
        XCTAssertEqual(viewModel.workspaceState, .editor)
    }

    func testFailedSwitchChoosesProviderUnavailableStateWithSwitchErrorText() async {
        let core = makeCore(
            languages: [makeLanguage(code: "en")],
            switchError: makeCoreError(message: "libretranslate: endpoint refused")
        )
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        XCTAssertNil(session.capabilities)
        XCTAssertTrue(session.languages.isEmpty)
        XCTAssertFalse(session.hasEmptyCatalog)
        XCTAssertEqual(
            viewModel.workspaceState,
            .providerUnavailable(reason: "Provider rate-limited the request. Wait a moment and retry.")
        )
        XCTAssertNil(viewModel.providerError)
    }

    func testRetryingSwitchShowsLoadingThenTheNewUnavailableReason() async {
        let core = makeCore(
            languages: [makeLanguage(code: "en")],
            switchError: makeCoreError(message: "libretranslate: endpoint refused")
        )
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        XCTAssertEqual(
            viewModel.workspaceState,
            .providerUnavailable(reason: "Provider rate-limited the request. Wait a moment and retry.")
        )
        core.switchErrors = [:]
        core.switchDelayNanoseconds = 120_000_000
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(
                languages: [makeLanguage(code: "en")],
                capabilities: makeCapabilities(textTranslation: false),
                error: "still refusing"
            ),
        ]
        let retry = Task {
            await viewModel.switchProvider("libretranslate")
        }
        await waitUntil("the retry switch is loading") {
            session.providerLoading
        }
        XCTAssertNil(session.providerUnavailableReason)
        XCTAssertEqual(viewModel.workspaceState, .editor)
        await retry.value
        XCTAssertEqual(viewModel.workspaceState, .providerUnavailable(reason: "still refusing"))
    }

    func testSuccessfulReswitchClearsProviderUnavailableState() async {
        let core = makeCore(
            languages: [makeLanguage(code: "en")],
            switchError: makeCoreError(message: "libretranslate: endpoint refused")
        )
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        XCTAssertEqual(
            viewModel.workspaceState,
            .providerUnavailable(reason: "Provider rate-limited the request. Wait a moment and retry.")
        )
        core.switchErrors = [:]
        await viewModel.switchProvider("libretranslate")
        XCTAssertNil(session.providerUnavailableReason)
        XCTAssertEqual(viewModel.workspaceState, .editor)
    }
}
