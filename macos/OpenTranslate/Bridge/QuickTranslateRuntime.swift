import AppKit

@MainActor
final class QuickTranslateRuntime {
    let controller: QuickTranslateController
    private let clipboard: any Clipboard
    private let events: CoreQuickTranslateEvents
    private let activationRelay: AppActivationRelay
    private var terminateObserver: NSObjectProtocol?
    private var becameActiveObserver: NSObjectProtocol?

    init(
        core: CoreObjectProtocol,
        clipboard: any Clipboard,
        controller: QuickTranslateController,
        delivery: any QuickTranslateDelivering,
        activationRelay: AppActivationRelay = AppActivationRelay()
    ) {
        self.clipboard = clipboard
        self.controller = controller
        self.activationRelay = activationRelay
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
        becameActiveObserver = NotificationCenter.default.addObserver(
            forName: NSApplication.didBecomeActiveNotification,
            object: nil,
            queue: .main
        ) { [controller, activationRelay] _ in
            Task { @MainActor in
                controller.recheckTrustForQuickTranslate()
                activationRelay.appDidBecomeActive()
            }
        }
    }
}
