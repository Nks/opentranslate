import XCTest

@MainActor
final class StubKeyMonitor: ShortcutKeyMonitoring {
    private var handler: ShortcutKeyHandler?

    private(set) var beginCount = 0
    private(set) var endCount = 0

    func begin(_ newHandler: @escaping ShortcutKeyHandler) {
        beginCount += 1
        handler = newHandler
    }

    func end() {
        endCount += 1
        handler = nil
    }

    var isMonitoring: Bool {
        handler != nil
    }

    @discardableResult
    func press(_ event: ShortcutKeyEvent) -> Bool {
        handler?(event) ?? false
    }
}

func keyText(_ scalarValue: UInt32) -> String {
    UnicodeScalar(scalarValue).map(String.init) ?? ""
}

func makeKeyEvent(
    key: String,
    meta: Bool = false,
    ctrl: Bool = false,
    alt: Bool = false,
    shift: Bool = false,
    inTargetWindow: Bool = true
) -> ShortcutKeyEvent {
    ShortcutKeyEvent(
        key: key,
        meta: meta,
        ctrl: ctrl,
        alt: alt,
        shift: shift,
        inTargetWindow: inTargetWindow
    )
}

func makeCodedKeyEvent(
    keyCode: UInt16,
    characterValue: UInt32?,
    meta: Bool = false,
    ctrl: Bool = false,
    shift: Bool = false
) -> ShortcutKeyEvent {
    ShortcutKeyEvent(
        key: ShortcutKeyName.name(
            keyCode: keyCode,
            characters: characterValue.map(keyText)
        ),
        meta: meta,
        ctrl: ctrl,
        alt: false,
        shift: shift,
        inTargetWindow: true
    )
}

@MainActor
final class RecorderCollectors {
    var commits: [String] = []
    var errors: [String] = []
}

@MainActor
final class ShortcutRecorderModelTests: XCTestCase {
    private func makeRecorder() -> (ShortcutRecorderModel, StubKeyMonitor, RecorderCollectors) {
        let monitor = StubKeyMonitor()
        let collectors = RecorderCollectors()
        let model = ShortcutRecorderModel(monitor: monitor, platform: "darwin")
        model.onCommit = { commit in
            collectors.commits.append(commit)
        }
        model.onError = { message in
            collectors.errors.append(message)
        }
        return (model, monitor, collectors)
    }

    func testSavedAcceleratorDisplaysPlatformGlyphs() {
        let (model, _, _) = makeRecorder()
        model.accelerator = "CommandOrControl+C+C"
        XCTAssertEqual(model.displayValue, "⌘+C+C")
        XCTAssertEqual(model.buttonTitle, "⌘+C+C")
        XCTAssertTrue(model.showsClearButton)
    }

    func testUnparseableStoredValueDisplaysRaw() {
        let (model, _, _) = makeRecorder()
        model.accelerator = "Macintosh+G+G"
        XCTAssertEqual(model.displayValue, "Macintosh+G+G")
    }

    func testEmptyValueShowsNotSetPlaceholder() {
        let (model, _, _) = makeRecorder()
        model.accelerator = ""
        XCTAssertEqual(model.buttonTitle, ShortcutRecorderModel.unsetPlaceholder)
        XCTAssertFalse(model.showsClearButton)
    }

    func testBeginRecordingShowsPromptAndStartsMonitor() {
        let (model, monitor, _) = makeRecorder()
        model.accelerator = "CommandOrControl+C+C"
        model.toggleRecording()
        XCTAssertTrue(model.recording)
        XCTAssertEqual(model.buttonTitle, ShortcutRecorderModel.recordingPrompt)
        XCTAssertTrue(monitor.isMonitoring)
        XCTAssertEqual(monitor.beginCount, 1)
        XCTAssertFalse(model.showsClearButton)
    }

    func testSecondClickCancelsRecordingWithoutCommit() {
        let (model, monitor, collectors) = makeRecorder()
        model.toggleRecording()
        model.toggleRecording()
        XCTAssertFalse(model.recording)
        XCTAssertFalse(monitor.isMonitoring)
        XCTAssertEqual(collectors.commits, [])
        XCTAssertEqual(collectors.errors, [])
    }

    func testEscapeCancelsRecording() {
        let (model, monitor, collectors) = makeRecorder()
        model.toggleRecording()
        XCTAssertTrue(model.handle(makeCodedKeyEvent(keyCode: 0x35, characterValue: 0x1B)))
        XCTAssertFalse(model.recording)
        XCTAssertFalse(monitor.isMonitoring)
        XCTAssertEqual(collectors.commits, [])
    }

    func testCancelRecordingButtonStopsMonitor() {
        let (model, monitor, _) = makeRecorder()
        model.beginRecording()
        model.cancelRecording()
        XCTAssertFalse(model.recording)
        XCTAssertEqual(monitor.endCount, 1)
    }

    func testPlainKeyReportsMissingModifierAndKeepsRecording() {
        let (model, monitor, collectors) = makeRecorder()
        model.beginRecording()
        XCTAssertTrue(model.handle(makeKeyEvent(key: "k")))
        XCTAssertEqual(collectors.errors, [ShortcutRecorderModel.missingModifierMessage])
        XCTAssertTrue(model.recording)
        XCTAssertTrue(monitor.isMonitoring)
        XCTAssertEqual(collectors.commits, [])
    }

    func testModifierComboCommitsRepeatingChordAndStopsRecording() {
        let (model, monitor, collectors) = makeRecorder()
        model.beginRecording()
        XCTAssertTrue(model.handle(makeKeyEvent(key: "k", ctrl: true, shift: true)))
        XCTAssertEqual(collectors.commits, ["Ctrl+Shift+K+K"])
        XCTAssertFalse(model.recording)
        XCTAssertFalse(monitor.isMonitoring)
    }

    func testMetaModifierBuildsMetaTokenFirst() {
        let (model, _, collectors) = makeRecorder()
        model.beginRecording()
        model.handle(makeKeyEvent(key: "k", meta: true))
        XCTAssertEqual(collectors.commits, ["Meta+K+K"])
    }

    func testEveryModifierOrdersMetaCtrlAltShift() {
        let (model, _, collectors) = makeRecorder()
        model.beginRecording()
        model.handle(makeKeyEvent(key: "p", meta: true, ctrl: true, alt: true, shift: true))
        XCTAssertEqual(collectors.commits, ["Meta+Ctrl+Alt+Shift+P+P"])
    }

    func testDigitAndFunctionKeysAreAcceptedTriggers() {
        let (model, _, collectors) = makeRecorder()
        model.beginRecording()
        model.handle(makeKeyEvent(key: "7", meta: true))
        model.beginRecording()
        model.handle(makeKeyEvent(key: "F12", ctrl: true))
        model.beginRecording()
        model.handle(makeKeyEvent(key: "F24", shift: true))
        XCTAssertEqual(collectors.commits, ["Meta+7+7", "Ctrl+F12+F12", "Shift+F24+F24"])
    }

    func testUnsupportedKeysAreIgnoredSilently() {
        let (model, _, collectors) = makeRecorder()
        model.beginRecording()
        for key in [" ", "/", "-", "Tab", "Enter", "Return", "Delete", "ForwardDelete",
                    "f7", "F0", "F25", "F100", keyText(0x221A)] {
            XCTAssertTrue(model.handle(makeKeyEvent(key: key, meta: true)))
        }
        XCTAssertEqual(collectors.commits, [])
        XCTAssertEqual(collectors.errors, [])
        XCTAssertTrue(model.recording)
    }

    func testControlKeyCodesRecordTheirOwnLettersNotTabReturnOrBackspace() {
        let (model, _, collectors) = makeRecorder()
        model.beginRecording()
        model.handle(makeCodedKeyEvent(keyCode: 0x22, characterValue: 0x09, ctrl: true))
        model.beginRecording()
        model.handle(makeCodedKeyEvent(keyCode: 0x2E, characterValue: 0x0D, ctrl: true))
        model.beginRecording()
        model.handle(makeCodedKeyEvent(keyCode: 0x04, characterValue: 0x08, ctrl: true))
        XCTAssertEqual(collectors.commits, ["Ctrl+I+I", "Ctrl+M+M", "Ctrl+H+H"])
        model.beginRecording()
        XCTAssertTrue(
            model.handle(makeCodedKeyEvent(keyCode: 0x30, characterValue: 0x09, ctrl: true))
        )
        XCTAssertTrue(
            model.handle(makeCodedKeyEvent(keyCode: 0x24, characterValue: 0x0D, shift: true))
        )
        XCTAssertEqual(collectors.commits, ["Ctrl+I+I", "Ctrl+M+M", "Ctrl+H+H"])
        XCTAssertEqual(collectors.errors, [])
        XCTAssertTrue(model.recording)
    }

    func testEventFromAnotherWindowIsPassedThrough() {
        let (model, monitor, collectors) = makeRecorder()
        model.beginRecording()
        XCTAssertFalse(model.handle(makeKeyEvent(key: "k", meta: true, inTargetWindow: false)))
        XCTAssertFalse(model.handle(makeKeyEvent(key: "Escape", inTargetWindow: false)))
        XCTAssertTrue(model.recording)
        XCTAssertTrue(monitor.isMonitoring)
        XCTAssertEqual(collectors.commits, [])
        XCTAssertEqual(collectors.errors, [])
    }

    func testClearAsksForEmptyCommitAndKeepsDisplayedValue() {
        let (model, monitor, collectors) = makeRecorder()
        model.accelerator = "CommandOrControl+C+C"
        model.beginRecording()
        model.clearShortcut()
        XCTAssertEqual(collectors.commits, [""])
        XCTAssertEqual(model.accelerator, "CommandOrControl+C+C")
        XCTAssertFalse(model.recording)
        XCTAssertFalse(monitor.isMonitoring)
    }

    func testExternalValueChangeDropsOutOfRecording() {
        let (model, monitor, _) = makeRecorder()
        model.beginRecording()
        model.accelerator = "Meta+K+K"
        XCTAssertFalse(model.recording)
        XCTAssertFalse(monitor.isMonitoring)
    }

    func testKeysIgnoredWhileNotRecording() {
        let (model, _, collectors) = makeRecorder()
        XCTAssertFalse(model.handle(makeKeyEvent(key: "k", meta: true)))
        XCTAssertEqual(collectors.commits, [])
        XCTAssertEqual(collectors.errors, [])
    }

}
