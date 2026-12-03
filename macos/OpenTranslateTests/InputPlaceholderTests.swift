import SwiftUI
import XCTest

@MainActor
final class InputPlaceholderTests: XCTestCase {
    private func makeCore(languages: [Language]) -> FakeCore {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(
            enabled: ["libretranslate": true],
            active: makeSelection(providerId: "libretranslate")
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: languages),
        ]
        return core
    }

    func testBootstrapSwitchInFlightShowsChooseTargetPlaceholder() async {
        let core = makeCore(languages: [makeLanguage(code: "en")])
        core.switchDelayNanoseconds = 120_000_000
        let (viewModel, session) = makeMainFlow(core: core)
        let view = TranslationInputView(viewModel: viewModel)
        let boot = Task {
            await viewModel.bootstrap()
        }
        await waitUntil("the bootstrap switch is loading the catalog") {
            session.providerLoading
        }
        XCTAssertEqual(
            view.placeholder,
            "Choose a target language to translate"
        )
        await boot.value
        XCTAssertEqual(
            view.placeholder,
            "Type or paste text here..."
        )
    }

    func testAutoSourceTakenAsTargetShowsChooseTargetUntilOneIsPicked() async {
        let core = makeCore(
            languages: [makeLanguage(code: "es"), makeLanguage(code: "en")]
        )
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        XCTAssertEqual(session.targetLanguage, "es")
        await viewModel.changeSource("es")
        XCTAssertNil(session.targetLanguage)
        XCTAssertFalse(session.canTranslate)
        XCTAssertTrue(session.providerCanTranslate)
        XCTAssertEqual(viewModel.workspaceState, .editor)
        let view = TranslationInputView(viewModel: viewModel)
        XCTAssertEqual(
            view.placeholder,
            "Choose a target language to translate"
        )
        viewModel.onSourceInput("Hello")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(core.translateCalls.count, 0)
        await viewModel.changeTarget("en")
        XCTAssertTrue(session.canTranslate)
        await viewModel.scheduledTask?.value
        XCTAssertEqual(
            core.translateCalls.map { input in input.targetLanguage },
            ["en"]
        )
    }
}
