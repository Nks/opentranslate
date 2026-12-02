import XCTest

@MainActor
final class StubFocus: MainWindowFocusing {
    private(set) var focusCount = 0

    func focusMainWindow() {
        focusCount += 1
    }
}

struct StubPasteboard: PasteboardTextReading {
    let text: String?

    func readText() -> String? {
        text
    }
}

@MainActor
final class QuickTranslateDeliveryTests: XCTestCase {
    private func makeSetup(pasteboardText: String? = "copied text") async -> (
        FakeCore,
        MainViewModel,
        QuickTranslateRuntime,
        StubFocus
    ) {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libre")]
        core.snapshotValue = makeSnapshot(
            enabled: ["libre": true],
            active: makeSelection(providerId: "libre", target: "de")
        )
        let (main, session) = makeMainFlow(core: core)
        await main.bootstrap()
        let focus = StubFocus()
        let controller = QuickTranslateController(
            core: core,
            trust: StubTrust(),
            promptStore: StubPromptStore(),
            alerts: StubAlertPresenter(),
            keys: StubChordMonitor(),
            platform: "darwin"
        )
        let runtime = QuickTranslateRuntime(
            core: core,
            clipboard: PasteboardQuickTranslateClipboard(pasteboard: StubPasteboard(text: pasteboardText)),
            controller: controller,
            delivery: QuickTranslateDelivery(focus: focus, mainModel: main)
        )
        _ = session
        return (core, main, runtime, focus)
    }

    func testRuntimeRegistersClipboardAndEventsOnce() async {
        let (core, _, _, _) = await makeSetup()
        XCTAssertNotNil(core.quickTranslate.registeredClipboard)
        XCTAssertNotNil(core.quickTranslate.registeredEvents)
        XCTAssertEqual(core.quickTranslate.registeredClipboard?.readText(), "copied text")
    }

    func testClipboardAnswersEmptyWhenPasteboardHasNoString() async {
        let clipboard = PasteboardQuickTranslateClipboard(pasteboard: StubPasteboard(text: nil))
        XCTAssertEqual(clipboard.readText(), "")
    }

    func testChordDeliveryHopsToMainFocusesFillsEditorAndSchedulesTranslation() async {
        let (core, main, runtime, focus) = await makeSetup()
        let events = core.quickTranslate.registeredEvents
        await Task.detached {
            events?.onQuickTranslateText(text: "copied text")
        }.value
        await waitForPendingWork(nanoseconds: 60_000_000)
        XCTAssertEqual(focus.focusCount, 1)
        XCTAssertEqual(main.sourceText, "copied text")
        await waitForPendingWork(nanoseconds: 120_000_000)
        XCTAssertEqual(core.translateCalls.count, 1)
        XCTAssertEqual(core.translateCalls.first?.text, "copied text")
        _ = runtime
    }

    func testExplicitInvocationDeliveryOnCallerThreadStillLandsOnMain() async {
        let (core, main, runtime, focus) = await makeSetup()
        let events = core.quickTranslate.registeredEvents
        events?.onQuickTranslateText(text: "clipboard from tray")
        await waitForPendingWork(nanoseconds: 60_000_000)
        XCTAssertEqual(focus.focusCount, 1)
        XCTAssertEqual(main.sourceText, "clipboard from tray")
        _ = runtime
    }
}
