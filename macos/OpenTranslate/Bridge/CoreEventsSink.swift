import Foundation

@MainActor
final class SettingsEventRecorder {
    var shortcutAccelerator: String?
    var shortcutEnabled: Bool?
    var showTray: Bool?
    var closeBehavior: String?
}

final class CoreEventsSink: CoreEvents, Sendable {
    private let recorder: SettingsEventRecorder

    @MainActor var onShortcutReapply: (@MainActor (String, Bool) -> Void)?
    @MainActor var onTrayVisibilityChange: (@MainActor (Bool) -> Void)?
    @MainActor var onCloseBehaviorChange: (@MainActor (String) -> Void)?

    init(recorder: SettingsEventRecorder) {
        self.recorder = recorder
    }

    func applyShortcuts(accelerator: String, enabled: Bool) {
        Task { @MainActor in
            self.recorder.shortcutAccelerator = accelerator
            self.recorder.shortcutEnabled = enabled
            self.onShortcutReapply?(accelerator, enabled)
        }
    }

    func applyTray(showTray: Bool) {
        Task { @MainActor in
            self.recorder.showTray = showTray
            self.onTrayVisibilityChange?(showTray)
        }
    }

    func applyCloseBehavior(behavior: String) {
        Task { @MainActor in
            self.recorder.closeBehavior = behavior
            self.onCloseBehaviorChange?(behavior)
        }
    }
}
