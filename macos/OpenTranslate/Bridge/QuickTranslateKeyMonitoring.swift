import AppKit

@MainActor
final class AppKitChordKeyMonitor: ChordKeyMonitoring {
    private var globalMonitor: Any?
    private var localMonitor: Any?

    func begin(_ handler: @escaping ChordKeyHandler) {
        end()
        globalMonitor = NSEvent.addGlobalMonitorForEvents(matching: .keyDown) { event in
            Self.deliver(event: event, to: handler)
        }
        localMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
            Self.deliver(event: event, to: handler)
            return event
        }
    }

    func end() {
        if let globalMonitor {
            NSEvent.removeMonitor(globalMonitor)
            self.globalMonitor = nil
        }
        if let localMonitor {
            NSEvent.removeMonitor(localMonitor)
            self.localMonitor = nil
        }
    }

    nonisolated static func deliver(event: NSEvent, to handler: ChordKeyHandler) {
        guard let keyEvent = keyEvent(
            macKeyCode: event.keyCode,
            modifiers: event.modifierFlags,
            isRepeat: event.isARepeat
        ) else {
            return
        }
        handler(keyEvent)
    }

    nonisolated static func keyEvent(
        macKeyCode: UInt16,
        modifiers: NSEvent.ModifierFlags,
        isRepeat: Bool
    ) -> KeyEvent? {
        guard let key = ChordKeyTable.name(macKeyCode: macKeyCode) else {
            return nil
        }
        return keyEvent(key: key, modifiers: modifiers, isRepeat: isRepeat)
    }

    nonisolated static func keyEvent(
        key: String,
        modifiers: NSEvent.ModifierFlags,
        isRepeat: Bool
    ) -> KeyEvent? {
        if isRepeat {
            return nil
        }
        return KeyEvent(
            key: key,
            meta: modifiers.contains(.command),
            ctrl: modifiers.contains(.control),
            alt: modifiers.contains(.option),
            shift: modifiers.contains(.shift)
        )
    }
}

@MainActor
final class AppKitMainWindowFocus: MainWindowFocusing {
    static let mainWindowIdentifier = "main"

    private let reopen: @MainActor () -> Void
    private let orderFront: @MainActor () -> Void

    init(
        reopen: @escaping @MainActor () -> Void = {},
        orderFront: @escaping @MainActor () -> Void = AppKitMainWindowFocus.orderFrontExistingMainWindow
    ) {
        self.reopen = reopen
        self.orderFront = orderFront
    }

    func focusMainWindow() {
        reopen()
        orderFront()
    }

    private static func orderFrontExistingMainWindow() {
        NSApplication.shared.activate(ignoringOtherApps: true)
        guard let window = NSApp.windows.first(where: { candidate in
            candidate.identifier?.rawValue == mainWindowIdentifier
        }) else {
            return
        }
        if window.isMiniaturized {
            window.deminiaturize(nil)
        }
        window.makeKeyAndOrderFront(nil)
    }
}
