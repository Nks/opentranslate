import AppKit

@MainActor
final class QuickTranslateRuntime {
    let controller: QuickTranslateController
    private let clipboard: any Clipboard
    private let events: CoreQuickTranslateEvents
    private var terminateObserver: NSObjectProtocol?

    init(
        core: CoreObjectProtocol,
        clipboard: any Clipboard,
        controller: QuickTranslateController,
        delivery: any QuickTranslateDelivering
    ) {
        self.clipboard = clipboard
        self.controller = controller
        events = CoreQuickTranslateEvents(delivery: delivery)
        core.setClipboard(clipboard: clipboard)
        core.setQuickTranslateEvents(events: events)
        terminateObserver = NotificationCenter.default.addObserver(
            forName: NSApplication.willTerminateNotification,
            object: nil,
            queue: .main
        ) { [controller] _ in
            Task { @MainActor in
                controller.stop()
            }
        }
    }
}
