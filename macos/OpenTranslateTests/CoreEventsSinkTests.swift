import XCTest

@MainActor
final class CoreEventsSinkTests: XCTestCase {
    func testApplyShortcutsRecordsAndTriggersReapply() async {
        let recorder = SettingsEventRecorder()
        let sink = CoreEventsSink(recorder: recorder)
        let collector = ReapplyCollector()
        sink.onShortcutReapply = { accelerator, enabled in
            collector.record(accelerator: accelerator, enabled: enabled)
        }
        sink.applyShortcuts(accelerator: "Meta+K+K", enabled: true)
        await waitUntil("shortcut event recorded") {
            recorder.shortcutAccelerator == "Meta+K+K"
        }
        XCTAssertEqual(recorder.shortcutAccelerator, "Meta+K+K")
        XCTAssertEqual(recorder.shortcutEnabled, true)
        XCTAssertEqual(collector.lastAccelerator, "Meta+K+K")
        XCTAssertEqual(collector.lastEnabled, true)
    }

    func testApplyShortcutsRecordsWithoutAReapplyHook() async {
        let recorder = SettingsEventRecorder()
        let sink = CoreEventsSink(recorder: recorder)
        sink.applyShortcuts(accelerator: "Ctrl+C+C", enabled: false)
        await waitUntil("shortcut event recorded without a hook") {
            recorder.shortcutAccelerator == "Ctrl+C+C"
        }
        XCTAssertEqual(recorder.shortcutAccelerator, "Ctrl+C+C")
        XCTAssertEqual(recorder.shortcutEnabled, false)
    }
}

@MainActor
final class ReapplyCollector {
    var lastAccelerator: String?
    var lastEnabled: Bool?

    func record(accelerator: String, enabled: Bool) {
        lastAccelerator = accelerator
        lastEnabled = enabled
    }
}
