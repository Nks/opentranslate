import AppKit
import SwiftUI
import XCTest

@MainActor
final class AccessibilityNoteRecorderValueTests: XCTestCase {
    private static let settingsSize = CGSize(width: 680, height: 520)
    private static let recorderSize = CGSize(width: 640, height: 140)

    private let unreadableAppText = "Settings can't be saved: the settings file could not be read."
    private let newerVersionAppText =
        "Settings can't be saved: they were written by a newer version of OpenTranslate."

    private func unreadableBlock() -> SettingsWriteBlock {
        SettingsWriteBlock(
            reason: .unreadable,
            path: "/data/settings.json",
            detail: "/data/settings.json: PermissionDenied",
            appText: unreadableAppText,
            message: "\(unreadableAppText) /data/settings.json: PermissionDenied"
        )
    }

    private func newerVersionBlock() -> SettingsWriteBlock {
        SettingsWriteBlock(
            reason: .newerVersion,
            path: "/data/settings.json",
            detail: "schemaVersion 2",
            appText: newerVersionAppText,
            message: "\(newerVersionAppText) schemaVersion 2"
        )
    }

    private func blockingCore(unreadable: Bool) -> FakeCore {
        let core = FakeCore()
        core.settingsUpdateError = makeBlockError(unreadable: unreadable)
        return core
    }

    private func bridged(core: FakeCore, block: SettingsWriteBlock?) -> SettingsDataBridge {
        core.settingsWriteBlockValue = block
        let bridge = SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: ProviderSessionModel(core: core)
        )
        bridge.syncReadOnlyNote()
        return bridge
    }

    private func assertNote(
        in objects: [NSObject],
        block: SettingsWriteBlock,
        file: StaticString = #filePath,
        line: UInt = #line
    ) {
        assertAccessibilityCarriers(
            in: objects,
            identifier: "Settings read-only notice",
            label: "Settings read-only notice",
            value: block.message,
            file: file,
            line: line
        )
        for carrier in AccessibilityHostingProbe.carriers(
            in: objects,
            identifier: "Settings read-only notice"
        ) {
            XCTAssertEqual(
                AccessibilityHostingProbe.channelCounts(of: carrier),
                ["Settings read-only notice": 1, block.message: 1],
                "the notice must read its label and its message once each",
                file: file,
                line: line
            )
        }
    }

    func testUnreadableNoteCarriesItsMessageAsValue() async {
        let block = unreadableBlock()
        let (hosting, objects) = await AccessibilityHostingProbe.hostedObjects(
            rootView: SettingsWindowView(
                bridge: bridged(core: blockingCore(unreadable: true), block: block)
            ),
            title: "NoteUnreadable",
            size: Self.settingsSize,
            readyIdentifiers: ["Settings read-only notice"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        assertNote(in: objects, block: block)
    }

    func testNewerVersionNoteCarriesItsMessageAsValue() async {
        let block = newerVersionBlock()
        let (hosting, objects) = await AccessibilityHostingProbe.hostedObjects(
            rootView: SettingsWindowView(
                bridge: bridged(core: blockingCore(unreadable: false), block: block)
            ),
            title: "NoteNewerVersion",
            size: Self.settingsSize,
            readyIdentifiers: ["Settings read-only notice"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        assertNote(in: objects, block: block)
    }

    func testNoteAppearsWithItsValueWhileHosted() async {
        let core = FakeCore()
        let bridge = SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: ProviderSessionModel(core: core)
        )
        let (hosting, objectsClean) = await AccessibilityHostingProbe.hostedObjects(
            rootView: SettingsWindowView(bridge: bridge),
            title: "NoteLive",
            size: Self.settingsSize,
            readyIdentifiers: ["General"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        XCTAssertTrue(
            AccessibilityHostingProbe.carriers(
                in: objectsClean,
                identifier: "Settings read-only notice"
            ).isEmpty,
            "no notice before the core blocks writes"
        )
        let block = unreadableBlock()
        core.settingsWriteBlockValue = block
        core.settingsUpdateError = makeBlockError(unreadable: true)
        bridge.syncReadOnlyNote()
        await AccessibilityHostingProbe.settle(
            of: hosting,
            readyIdentifiers: ["Settings read-only notice"]
        )
        assertNote(in: AccessibilityHostingProbe.objects(of: hosting), block: block)
    }

    func testRecorderButtonValueTracksRecordedEmptyAndRecordingStates() async {
        let model = ShortcutRecorderModel(monitor: StubKeyMonitor(), platform: "darwin")
        let (hosting, objectsEmpty) = await AccessibilityHostingProbe.hostedObjects(
            rootView: ShortcutRecorderView(
                model: model,
                controlName: ShortcutsSettingsViewModel.shortcutLabel
            ),
            title: "RecorderStates",
            size: Self.recorderSize,
            readyIdentifiers: [ShortcutsSettingsViewModel.shortcutLabel]
        )
        defer { AccessibilityHostingProbe.teardownStage(hosting) }
        assertAccessibilityCarriers(
            in: objectsEmpty,
            identifier: ShortcutsSettingsViewModel.shortcutLabel,
            label: ShortcutsSettingsViewModel.shortcutLabel,
            value: ShortcutRecorderModel.unsetPlaceholder
        )
        model.accelerator = "CommandOrControl+C+C"
        await AccessibilityHostingProbe.settle(
            of: hosting,
            readyIdentifiers: [ShortcutsSettingsViewModel.shortcutLabel]
        )
        assertAccessibilityCarriers(
            in: AccessibilityHostingProbe.objects(of: hosting),
            identifier: ShortcutsSettingsViewModel.shortcutLabel,
            label: ShortcutsSettingsViewModel.shortcutLabel,
            value: "⌘+C+C"
        )
        model.beginRecording()
        await AccessibilityHostingProbe.settle(
            of: hosting,
            readyIdentifiers: [ShortcutsSettingsViewModel.shortcutLabel]
        )
        assertAccessibilityCarriers(
            in: AccessibilityHostingProbe.objects(of: hosting),
            identifier: ShortcutsSettingsViewModel.shortcutLabel,
            label: ShortcutsSettingsViewModel.shortcutLabel,
            value: ShortcutRecorderModel.recordingPrompt
        )
    }
}
