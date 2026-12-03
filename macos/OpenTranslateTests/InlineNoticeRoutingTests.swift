import XCTest

@MainActor
final class InlineNoticeRoutingTests: XCTestCase {
    private func makeBootedCore() async -> (MainViewModel, ProviderSessionModel, FakeCore) {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(enabled: ["libretranslate": true])
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        return (viewModel, session, core)
    }

    func testHistoryAddFailureGoesToAppNoticeAndKeepsTranslation() async {
        let (viewModel, session, core) = await makeBootedCore()
        core.historyError = makeCoreError(
            message: "history: history store unavailable \u{2014} history store unavailable"
        )
        viewModel.onSourceInput("Hello")
        await viewModel.scheduledTask?.value
        await viewModel.pendingHistoryTask?.value
        XCTAssertEqual(viewModel.translatedText, "translation of Hello")
        XCTAssertTrue(
            viewModel.appError?.contains("history store unavailable") ?? false
        )
        XCTAssertEqual(viewModel.appError, session.surfacedFailures.last?.short)
        XCTAssertEqual(viewModel.surfacedFailures.count, 1)
        XCTAssertNil(viewModel.providerError)
        viewModel.dismissAppError()
        XCTAssertNil(viewModel.appError)
    }

    func testSettingsPersistenceFailureGoesToAppNotice() async {
        let (viewModel, _, core) = await makeBootedCore()
        core.settingsUpdateError = makeCoreError(
            message: "settings: settings write failed \u{2014} settings write failed"
        )
        await viewModel.changeSource("en")
        XCTAssertTrue(
            viewModel.appError?.contains("settings write failed") ?? false
        )
    }

    func testTargetHistoryFailureGoesToAppNotice() async {
        let (viewModel, _, core) = await makeBootedCore()
        core.settingsUpdateError = makeCoreError(
            message: "settings: settings write failed \u{2014} settings write failed"
        )
        await viewModel.changeTarget("en")
        XCTAssertTrue(
            viewModel.appError?.contains("settings write failed") ?? false
        )
    }

    func testBootstrapSettingsFailureGoesToAppNotice() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.settingsGetError = makeCoreError(
            message: "settings: settings read failed \u{2014} settings read failed"
        )
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        XCTAssertTrue(
            session.appError?.contains("settings read failed") ?? false
        )
        XCTAssertEqual(viewModel.surfacedFailures.count, 1)
    }

    func testNewerAppNoticeReplacesTheOlderOne() async {
        let (_, session, _) = await makeBootedCore()
        session.recordFailure(FormattedError(
            short: "first notice",
            detail: "first notice",
            category: "internal_app_error"
        ))
        XCTAssertEqual(session.appError, "first notice")
        session.recordFailure(FormattedError(
            short: "newer notice",
            detail: "newer notice",
            category: "internal_app_error"
        ))
        XCTAssertEqual(session.appError, "newer notice")
    }

    func testSameAppFailureWhileShownKeepsOneBannerLine() async {
        let (_, session, _) = await makeBootedCore()
        let failure = FormattedError(
            short: "same notice",
            detail: "same notice",
            category: "internal_app_error"
        )
        session.recordFailure(failure)
        session.recordFailure(failure)
        XCTAssertEqual(session.appError, "same notice")
        XCTAssertEqual(session.surfacedFailures.count, 2)
    }

    func testAppDetailStaysReachableWithTheBannerLine() async {
        let (_, session, _) = await makeBootedCore()
        session.recordFailure(FormattedError(
            short: "friendly line",
            detail: "[rate_limited] AppError: raw detail",
            category: "rate_limited"
        ))
        XCTAssertEqual(session.appError, "friendly line")
        XCTAssertEqual(session.appErrorDetail, "[rate_limited] AppError: raw detail")
        session.dismissAppError()
        XCTAssertNil(session.appError)
        XCTAssertNil(session.appErrorDetail)
    }

    func testProviderNoticeSurvivesAnAppFailure() async {
        let (viewModel, session, core) = await makeBootedCore()
        core.switchResponses["libretranslate"] = makeSwitchResponse(
            languages: [makeLanguage(code: "en")],
            error: "could not reach the endpoint"
        )
        await viewModel.switchProvider("libretranslate")
        XCTAssertEqual(session.providerError, "could not reach the endpoint")
        session.recordFailure(FormattedError(
            short: "app failure",
            detail: "app failure",
            category: "internal_app_error"
        ))
        XCTAssertEqual(session.providerError, "could not reach the endpoint")
        XCTAssertEqual(session.appError, "app failure")
    }

    func testSwitchErrorSurvivesSelectionWriteFailure() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(enabled: ["libretranslate": true])
        core.settingsUpdateError = makeCoreError(message: "settings write failed")
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(
                languages: [makeLanguage(code: "en")],
                error: "could not reach the endpoint"
            ),
        ]
        let (_, session) = makeMainFlow(core: core)
        await session.bootstrap()
        XCTAssertEqual(session.providerError, "could not reach the endpoint")
        XCTAssertNil(session.providerErrorDetail)
        XCTAssertEqual(session.appError, session.surfacedFailures.last?.short)
        XCTAssertNotNil(session.appError)
        XCTAssertEqual(session.surfacedFailures.count, 1)
    }

    func testProviderSwitchClearsOnlyTheProviderNotice() async {
        let (viewModel, session, core) = await makeBootedCore()
        core.switchErrors["libretranslate"] = makeCoreError(
            message: "libretranslate: endpoint refused"
        )
        await viewModel.switchProvider("libretranslate")
        XCTAssertNotNil(session.providerError)
        session.recordFailure(FormattedError(
            short: "history failure",
            detail: "history failure",
            category: "internal_app_error"
        ))
        core.switchErrors.removeAll()
        await viewModel.switchProvider("libretranslate")
        XCTAssertNil(session.providerError)
        XCTAssertEqual(session.appError, "history failure")
        XCTAssertNotNil(session.languages)
    }

    func testBothBannerKindsDismissSeparately() async {
        let (_, session, core) = await makeBootedCore()
        core.switchResponses["libretranslate"] = makeSwitchResponse(
            languages: [makeLanguage(code: "en")],
            error: "provider notice text"
        )
        await session.switchProvider("libretranslate")
        session.recordFailure(FormattedError(
            short: "app notice text",
            detail: "app notice text",
            category: "internal_app_error"
        ))
        session.dismissProviderError()
        XCTAssertNil(session.providerError)
        XCTAssertEqual(session.appError, "app notice text")
        session.dismissAppError()
        XCTAssertNil(session.appError)
    }

    func testHistoryNoticeSurvivesAProviderSwitch() async {
        let (viewModel, session, core) = await makeBootedCore()
        core.historyError = makeCoreError(
            message: "history: history store unavailable \u{2014} history store unavailable"
        )
        viewModel.onSourceInput("Hello")
        await viewModel.scheduledTask?.value
        await viewModel.pendingHistoryTask?.value
        let shown = session.appError
        XCTAssertNotNil(shown)
        await viewModel.switchProvider("libretranslate")
        XCTAssertEqual(session.appError, shown)
    }

    func testDocumentsStatusFailureGoesToStatusRowNotBanners() async {
        let core = FakeCore()
        core.documentOps.statusError = makeCoreError(
            message: "libretranslate: http 429 \u{2014} Too Many Requests"
        )
        let session = ProviderSessionModel(core: core)
        let viewModel = DocumentsViewModel(
            session: session,
            picker: StubDocumentPanel(path: nil),
            revealer: StubRevealer()
        )
        await viewModel.checkSupport()
        XCTAssertEqual(
            viewModel.statusError?.short,
            "Provider rate-limited the request. Wait a moment and retry. Too Many Requests"
        )
        XCTAssertNil(viewModel.error)
        XCTAssertEqual(viewModel.surfacedFailures.count, 1)
        XCTAssertNil(session.providerError)
        XCTAssertNil(session.appError)
    }
}
