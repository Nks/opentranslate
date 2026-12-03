import XCTest

@MainActor
final class ToastNoticeTests: XCTestCase {
    private func makeBootedCore() async -> (MainViewModel, FakeCore) {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(enabled: ["libretranslate": true])
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "en")]),
        ]
        let (viewModel, _) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        return (viewModel, core)
    }

    func testHistoryAddFailureBecomesDismissableNotice() async {
        let (viewModel, core) = await makeBootedCore()
        core.historyError = makeCoreError(message: "history store unavailable")
        viewModel.onSourceInput("Hello")
        await viewModel.scheduledTask?.value
        await viewModel.pendingHistoryTask?.value
        XCTAssertEqual(viewModel.translatedText, "translation of Hello")
        XCTAssertEqual(viewModel.toasts.count, 1)
        let toast = viewModel.toasts.first
        XCTAssertEqual(toast?.title, "Error")
        XCTAssertTrue(toast?.description.contains("history store unavailable") ?? false)
        XCTAssertEqual(viewModel.surfacedFailures.count, 1)
        if let toast {
            viewModel.dismissToast(toast.id)
        }
        XCTAssertEqual(viewModel.toasts.count, 0)
        XCTAssertEqual(viewModel.surfacedFailures.count, 1)
    }

    func testSettingsPersistenceFailureBecomesNotice() async {
        let (viewModel, core) = await makeBootedCore()
        core.settingsUpdateError = makeCoreError(message: "settings write failed")
        await viewModel.changeSource("en")
        XCTAssertEqual(viewModel.toasts.count, 1)
        XCTAssertEqual(viewModel.toasts.first?.title, "Error")
        XCTAssertTrue(
            viewModel.toasts.first?.description.contains("settings write failed") ?? false
        )
    }

    func testNoticesClearThemselvesAfterTheToastWindow() async {
        let (viewModel, core) = await makeBootedCore()
        core.historyError = makeCoreError(message: "history store unavailable")
        viewModel.onSourceInput("Hello")
        await viewModel.scheduledTask?.value
        await viewModel.pendingHistoryTask?.value
        XCTAssertEqual(viewModel.toasts.count, 1)
        await waitUntil("the toast window elapsed and the notice cleared") {
            viewModel.toasts.isEmpty
        }
        XCTAssertEqual(viewModel.toasts.count, 0)
    }
}
