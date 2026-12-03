import XCTest

@MainActor
final class TranslateFlowTests: XCTestCase {
    private func makeBootedCore(
        languages: [Language] = [makeLanguage(code: "en")],
        targetHistory: [String] = [],
        savedTarget: String? = nil,
        savedSource: SourceLanguageSelection = .auto
    ) async -> (MainViewModel, ProviderSessionModel, FakeCore) {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(
            enabled: ["libretranslate": true],
            active: makeSelection(
                providerId: "libretranslate",
                source: savedSource,
                target: savedTarget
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

    func testWhitespaceInputClearsOutputWithoutRequest() async {
        let (viewModel, _, core) = await makeBootedCore()
        viewModel.onSourceInput("Hi")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(core.translateCalls.count, 1)
        XCTAssertEqual(viewModel.translatedText, "translation of Hi")

        viewModel.onSourceInput("   ")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(core.translateCalls.count, 1)
        XCTAssertEqual(viewModel.translatedText, "")
        XCTAssertNil(viewModel.translationError)
    }

    func testTranslateSendsUntrimmedTextAndFirstSupportedTarget() async {
        let (viewModel, _, core) = await makeBootedCore(
            languages: [
                makeLanguage(code: "fr", supportsTarget: false),
                makeLanguage(code: "de"),
            ]
        )
        viewModel.onSourceInput("  hi \n")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(core.translateCalls.count, 1)
        XCTAssertEqual(core.translateCalls.first?.text, "  hi \n")
        XCTAssertEqual(core.translateCalls.first?.targetLanguage, "de")
    }

    func testSupersededNullResultKeepsStaleOutput() async {
        let (viewModel, _, core) = await makeBootedCore()
        viewModel.onSourceInput("a")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(viewModel.translatedText, "translation of a")

        core.translateResponder = { _ in .success(nil) }
        viewModel.onSourceInput("ab")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(core.translateCalls.count, 2)
        XCTAssertEqual(viewModel.translatedText, "translation of a")
    }

    func testFailedTranslationKeepsPreviousOutputAndShowsFormattedError() async {
        let (viewModel, _, core) = await makeBootedCore()
        viewModel.onSourceInput("a")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(viewModel.translatedText, "translation of a")

        core.translateResponder = { _ in
            .failure(makeCoreError(
                message: "libretranslate: http 429 \u{2014} Too Many Requests"
            ))
        }
        viewModel.onSourceInput("b")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(viewModel.translatedText, "translation of a")
        XCTAssertEqual(
            viewModel.translationError,
            "Provider rate-limited the request. Wait a moment and retry. Too Many Requests"
        )
        XCTAssertEqual(
            viewModel.translationErrorDetail,
            "libretranslate: http 429 \u{2014} Too Many Requests"
        )
    }

    func testSuccessRecordsHistoryWithFallbackCodes() async {
        let (viewModel, _, core) = await makeBootedCore()
        viewModel.onSourceInput("Hello")
        await viewModel.scheduledTask?.value
        await viewModel.pendingHistoryTask?.value
        XCTAssertEqual(core.historyAdds.count, 1)
        let entry = core.historyAdds.first
        XCTAssertEqual(entry?.sourceText, "Hello")
        XCTAssertEqual(entry?.translatedText, "translation of Hello")
        XCTAssertEqual(entry?.sourceLanguageCode, "auto")
        XCTAssertEqual(entry?.targetLanguageCode, "en")
        XCTAssertEqual(entry?.provider, "libretranslate")
        XCTAssertNil(viewModel.detectedSourceLanguage)
    }

    func testHistoryUsesDetectedLanguageAndExplicitCodeFallback() async {
        let (viewModel, _, core) = await makeBootedCore(
            languages: [makeLanguage(code: "en"), makeLanguage(code: "fr")],
            savedSource: .explicit(code: "fr")
        )
        core.translateResponder = { _ in
            .success(makeOutput(translatedText: "Hola", detected: nil))
        }
        viewModel.onSourceInput("Hello")
        await viewModel.scheduledTask?.value
        await viewModel.pendingHistoryTask?.value
        XCTAssertEqual(core.historyAdds.first?.sourceLanguageCode, "fr")

        core.translateResponder = { _ in
            .success(makeOutput(translatedText: "Hola", detected: "es"))
        }
        viewModel.onSourceInput("Hola")
        await viewModel.scheduledTask?.value
        await viewModel.pendingHistoryTask?.value
        XCTAssertEqual(core.historyAdds.last?.sourceLanguageCode, "es")
        XCTAssertEqual(viewModel.detectedSourceLanguage, "es")
    }

    func testHistoryAddFailureSurfacesAndKeepsTranslation() async {
        let (viewModel, _, core) = await makeBootedCore()
        core.historyError = makeCoreError(message: "history store unavailable")
        viewModel.onSourceInput("Hello")
        await viewModel.scheduledTask?.value
        await viewModel.pendingHistoryTask?.value
        XCTAssertEqual(viewModel.translatedText, "translation of Hello")
        XCTAssertEqual(viewModel.surfacedFailures.count, 1)
    }

    func testDetectedCollisionAutoSwitchesTargetFromHistory() async {
        let (viewModel, session, core) = await makeBootedCore(
            languages: [makeLanguage(code: "en"), makeLanguage(code: "es")],
            targetHistory: ["es"],
            savedTarget: "en"
        )
        core.translateResponder = { _ in
            .success(makeOutput(translatedText: "Traducao", detected: "en"))
        }
        viewModel.onSourceInput("Text")
        await viewModel.scheduledTask?.value
        await viewModel.scheduledTask?.value
        XCTAssertEqual(session.targetLanguage, "es")
        XCTAssertEqual(core.translateCalls.count, 2)
        XCTAssertEqual(core.translateCalls.last?.targetLanguage, "es")
    }

    func testHistoryAddFiresWithoutAwaitAndRecordsPreSwitchTarget() async {
        let (viewModel, session, core) = await makeBootedCore(
            languages: [makeLanguage(code: "en"), makeLanguage(code: "es")],
            targetHistory: ["es"],
            savedTarget: "en"
        )
        let parked = ParkedAdds()
        core.translateResponder = { _ in
            .success(makeOutput(translatedText: "Traducao", detected: "en"))
        }
        core.historyAddResponder = { _ in
            await parked.park()
        }
        viewModel.sourceText = "Text"
        await viewModel.executeTranslate()
        XCTAssertEqual(session.targetLanguage, "es")
        await waitUntil("both history adds parked at the core") { parked.parkedContinuations == 2 }
        XCTAssertEqual(core.historyAdds.first?.targetLanguageCode, "en")
        XCTAssertEqual(core.historyAdds.count, 2)
        XCTAssertEqual(core.translateCalls.last?.targetLanguage, "es")
        let released = ReleasedAddFlag()
        _ = Task {
            await viewModel.pendingHistoryTask?.value
            released.done = true
        }
        parked.releaseAll()
        await waitUntil("the released add finished") { released.done }
    }

    @MainActor
    private final class ReleasedAddFlag {
        var done = false
    }

    func testDetectedCollisionWithoutCandidateKeepsTarget() async {
        let (viewModel, session, core) = await makeBootedCore(
            targetHistory: ["en"],
            savedTarget: "en"
        )
        core.translateResponder = { _ in
            .success(makeOutput(translatedText: "X", detected: "en"))
        }
        viewModel.onSourceInput("Text")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(session.targetLanguage, "en")
        XCTAssertEqual(core.translateCalls.count, 1)
    }

    func testDetectedCollisionSkippedForExplicitSource() async {
        let (viewModel, session, core) = await makeBootedCore(
            languages: [makeLanguage(code: "en"), makeLanguage(code: "es")],
            targetHistory: ["es"],
            savedTarget: "en",
            savedSource: .explicit(code: "en")
        )
        core.translateResponder = { _ in
            .success(makeOutput(translatedText: "X", detected: "en"))
        }
        viewModel.onSourceInput("Text")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(session.targetLanguage, "en")
        XCTAssertEqual(core.translateCalls.count, 1)
    }

    func testClearInputResetsStateAndCancelsCore() async {
        let (viewModel, _, core) = await makeBootedCore()
        viewModel.onSourceInput("Hello")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(core.translateCalls.count, 1)

        viewModel.clearInput()
        XCTAssertEqual(viewModel.sourceText, "")
        XCTAssertEqual(viewModel.translatedText, "")
        XCTAssertNil(viewModel.detectedSourceLanguage)
        XCTAssertNil(viewModel.translationError)
        XCTAssertNil(viewModel.translationErrorDetail)
        XCTAssertEqual(core.translateCancelCount, 1)

        XCTAssertNil(viewModel.scheduledTask)
        XCTAssertEqual(core.translateCalls.count, 1)
    }

    func testRetryRunsAnotherTranslation() async {
        let (viewModel, _, core) = await makeBootedCore()
        core.translateResponder = { _ in .failure(makeCoreError(message: "libretranslate: down")) }
        viewModel.onSourceInput("Hello")
        await viewModel.scheduledTask?.value
        XCTAssertNotNil(viewModel.translationError)
        XCTAssertEqual(core.translateCalls.count, 1)

        viewModel.retryTranslation()
        await viewModel.scheduledTask?.value
        XCTAssertEqual(core.translateCalls.count, 2)
    }

    func testDebounceRunsOnceWithTrailingTextAndKeepsStaleOutput() async {
        let (viewModel, _, core) = await makeBootedCore()
        viewModel.onSourceInput("H")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(viewModel.translatedText, "translation of H")

        viewModel.onSourceInput("He")
        XCTAssertEqual(viewModel.translatedText, "translation of H")
        viewModel.onSourceInput("Hel")
        viewModel.onSourceInput("Hell")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(core.translateCalls.count, 2)
        XCTAssertEqual(core.translateCalls.last?.text, "Hell")
        XCTAssertEqual(viewModel.translatedText, "translation of Hell")
    }

    func testTranslateGuardChecksActiveProviderIdNotCapabilities() async {
        let (viewModel, session, core) = await makeBootedCore()
        viewModel.clearInput()
        core.switchResponses = [:]
        core.switchErrors["libretranslate"] = makeCoreError(message: "nope")
        await viewModel.switchProvider("libretranslate")
        viewModel.onSourceInput("Hello")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(core.translateCalls.count, 1)
        XCTAssertEqual(session.activeProviderId, "libretranslate")
    }

    func testProviderSwitchWithWhitespaceOnlySourceDoesNotScheduleTranslation() async {
        let (viewModel, _, core) = await makeBootedCore()
        viewModel.sourceText = "  \n\t "
        await viewModel.switchProvider("libretranslate")
        XCTAssertNil(viewModel.scheduledTask)
        XCTAssertEqual(core.translateCalls.count, 0)
    }

    func testProviderSwitchWithPaddedSourceSchedulesTranslation() async {
        let (viewModel, _, core) = await makeBootedCore()
        viewModel.sourceText = "  hi  "
        await viewModel.switchProvider("libretranslate")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(core.translateCalls.count, 1)
        XCTAssertEqual(viewModel.translatedText, "translation of   hi  ")
    }
}
