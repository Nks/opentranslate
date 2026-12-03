import XCTest

@MainActor
final class TranslateRequestGuardTests: XCTestCase {
    private func makeBootedCore(
        languages: [Language] = [makeLanguage(code: "en")]
    ) async -> (MainViewModel, ProviderSessionModel, FakeCore) {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(
            enabled: ["libretranslate": true],
            active: makeSelection(providerId: "libretranslate")
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: languages),
        ]
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        return (viewModel, session, core)
    }

    func testTranslateGuardStopsRequestAfterFailedSwitch() async {
        let (viewModel, session, core) = await makeBootedCore()
        viewModel.clearInput()
        core.switchResponses = [:]
        core.switchErrors["libretranslate"] = makeCoreError(message: "nope")
        await viewModel.switchProvider("libretranslate")
        viewModel.onSourceInput("Hello")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(core.translateCalls.count, 0)
        XCTAssertFalse(session.canTranslate)
        XCTAssertEqual(session.activeProviderId, "libretranslate")
    }

    func testTextTypedDuringBootstrapSwitchTranslatesAfterSwitchEnds() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(
            enabled: ["libretranslate": true],
            active: makeSelection(providerId: "libretranslate")
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        core.switchDelayNanoseconds = 120_000_000
        let (viewModel, session) = makeMainFlow(core: core)
        let boot = Task {
            await viewModel.bootstrap()
        }
        await waitUntil("the bootstrap switch is loading the catalog") {
            session.providerLoading
        }
        viewModel.onSourceInput("Hello")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(core.translateCalls.count, 0)
        await boot.value
        await viewModel.scheduledTask?.value
        XCTAssertEqual(core.translateCalls.map { input in input.text }, ["Hello"])
        XCTAssertEqual(core.translateCalls.first?.targetLanguage, "en")
    }

    func testPickTargetAfterTypingSendsOneRequestWithTypedTextAndTarget() async {
        let (viewModel, session, core) = await makeBootedCore(
            languages: [makeLanguage(code: "es"), makeLanguage(code: "en")]
        )
        await viewModel.changeSource("es")
        XCTAssertNil(session.targetLanguage)
        viewModel.onSourceInput("Hello")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(core.translateCalls.count, 0)
        await viewModel.changeTarget("en")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(core.translateCalls.count, 1)
        XCTAssertEqual(core.translateCalls.first?.text, "Hello")
        XCTAssertEqual(core.translateCalls.first?.targetLanguage, "en")
    }
}
