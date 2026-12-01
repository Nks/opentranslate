import Foundation
import Observation

@MainActor
@Observable
final class ShortcutsSettingsViewModel {
    static let shortcutLabel = "Quick translate shortcut"
    static let helpText =
        "Click the field, then press the key combination you want. "
        + "The shortcut is always the same key pressed twice."
    static let enableLabel = "Enable quick translate"
    static let emptyShortcutMessage =
        "Shortcut can't be empty. Record a new shortcut or keep the current one."

    let bridge: SettingsDataBridge
    let recorder: ShortcutRecorderModel

    init(
        bridge: SettingsDataBridge,
        monitor: any ShortcutKeyMonitoring = AppKitShortcutKeyMonitor(),
        platform: String = appGetPlatform()
    ) {
        self.bridge = bridge
        recorder = ShortcutRecorderModel(monitor: monitor, platform: platform)
        recorder.onCommit = { [weak self] accelerator in
            Task {
                await self?.apply(accelerator: accelerator)
            }
        }
        recorder.onError = { [weak self] message in
            self?.reportFailure(message)
        }
    }

    var quickTranslateEnabled: Bool {
        bridge.app.shortcuts.quickTranslateEnabled
    }

    func reload() async {
        await bridge.loadIfNeeded()
        recorder.accelerator = bridge.app.shortcuts.quickTranslate
    }

    func apply(accelerator: String) async {
        guard !accelerator.isEmpty else {
            reportFailure(Self.emptyShortcutMessage)
            return
        }
        var updated = bridge.app
        updated.shortcuts.quickTranslate = accelerator
        bridge.replaceApp(updated)
        recorder.accelerator = accelerator
        await bridge.saveAppKeys([.shortcuts], postsChange: false)
    }

    func changeEnabled(_ enabled: Bool) async {
        var updated = bridge.app
        updated.shortcuts.quickTranslateEnabled = enabled
        bridge.replaceApp(updated)
        await bridge.saveAppKeys([.shortcuts], postsChange: false)
    }

    func reportFailure(_ message: String) {
        bridge.recordNotice(
            title: ToastFeed.errorTitle,
            description: message,
            isError: true
        )
    }
}
