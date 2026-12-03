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
        StubFocus,
        MainWindowRequestPresenter
    ) {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(
            enabled: ["libretranslate": true],
            active: makeSelection(providerId: "libretranslate", target: "de")
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: [makeLanguage(code: "de")]),
        ]
        let (main, session) = makeMainFlow(core: core)
        await main.bootstrap()
        let focus = StubFocus()
        let request = MainWindowRequestPresenter()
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
            delivery: QuickTranslateDelivery(focus: focus, request: request, mainModel: main)
        )
        _ = session
        return (core, main, runtime, focus, request)
    }

    func testPresenterCountsOneRequestPerRaise() {
        let request = MainWindowRequestPresenter()
        XCTAssertEqual(request.requestCount, 0)
        request.requestOpen()
        XCTAssertEqual(request.requestCount, 1)
        request.requestOpen()
        XCTAssertEqual(request.requestCount, 2)
    }

    func testRuntimeRegistersClipboardAndEventsOnce() async {
        let (core, _, _, _, _) = await makeSetup()
        XCTAssertNotNil(core.quickTranslate.registeredClipboard)
        XCTAssertNotNil(core.quickTranslate.registeredEvents)
        XCTAssertEqual(core.quickTranslate.registeredClipboard?.readText(), "copied text")
    }

    func testClipboardAnswersEmptyWhenPasteboardHasNoString() async {
        let clipboard = PasteboardQuickTranslateClipboard(pasteboard: StubPasteboard(text: nil))
        XCTAssertEqual(clipboard.readText(), "")
    }

    func testChordDeliveryHopsToMainFocusesFillsEditorAndSchedulesTranslation() async {
        let (core, main, runtime, focus, request) = await makeSetup()
        let events = core.quickTranslate.registeredEvents
        await Task.detached {
            events?.onQuickTranslateText(text: "copied text")
        }.value
        await waitUntil("the delivered text reached the editor") {
            request.requestCount == 1 && focus.focusCount == 1
                && main.sourceText == "copied text"
        }
        await main.scheduledTask?.value
        XCTAssertEqual(core.translateCalls.count, 1)
        XCTAssertEqual(core.translateCalls.first?.text, "copied text")
        _ = runtime
    }

    func testExplicitInvocationDeliveryOnCallerThreadStillLandsOnMain() async {
        let (core, main, runtime, focus, request) = await makeSetup()
        let events = core.quickTranslate.registeredEvents
        events?.onQuickTranslateText(text: "clipboard from tray")
        await waitUntil("caller-thread delivery landed on main") {
            request.requestCount == 1 && focus.focusCount == 1
                && main.sourceText == "clipboard from tray"
        }
        _ = runtime
    }

    func testDeliveryRaisesOneMainWindowRequestPerText() async {
        let (core, _, runtime, _, request) = await makeSetup()
        let events = core.quickTranslate.registeredEvents
        events?.onQuickTranslateText(text: "first")
        await waitUntil("the first raise landed") { request.requestCount == 1 }
        events?.onQuickTranslateText(text: "second")
        await waitUntil("the second raise landed") { request.requestCount == 2 }
        XCTAssertEqual(request.requestCount, 2)
        _ = runtime
    }

    func testDeliverySetsTheModelTextOnceAndRaisesTheRequest() async {
        let (core, main, runtime, _, request) = await makeSetup()
        let events = core.quickTranslate.registeredEvents
        events?.onQuickTranslateText(text: "waiting text")
        await waitUntil("the waiting text landed") {
            request.requestCount == 1 && main.sourceText == "waiting text"
        }
        XCTAssertEqual(main.sourceText, "waiting text")
        XCTAssertEqual(request.requestCount, 1)
        _ = runtime
    }
}
