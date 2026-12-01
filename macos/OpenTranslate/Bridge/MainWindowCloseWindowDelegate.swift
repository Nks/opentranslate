import AppKit
import ObjectiveC

final class MainWindowCloseWindowDelegate: NSObject, NSWindowDelegate {
    private let gate: MainWindowCloseGate
    nonisolated(unsafe) private weak var underlying: AnyObject?

    init(gate: MainWindowCloseGate, underlying: AnyObject?) {
        self.gate = gate
        self.underlying = underlying
    }

    @MainActor
    func windowShouldClose(_ sender: NSWindow) -> Bool {
        gate.decideClose()
    }

    override nonisolated func responds(to aSelector: Selector!) -> Bool {
        if super.responds(to: aSelector) {
            return true
        }
        return underlying?.responds(to: aSelector) ?? false
    }

    override nonisolated func forwardingTarget(for aSelector: Selector!) -> Any? {
        if underlying?.responds(to: aSelector) == true {
            return underlying
        }
        return super.forwardingTarget(for: aSelector)
    }
}

enum MainWindowCloseDelegateInstaller {
    nonisolated(unsafe) private static var proxyKey: UInt8 = 0

    @MainActor
    static func install(gate: MainWindowCloseGate, on window: NSWindow) {
        if window.delegate is MainWindowCloseWindowDelegate {
            return
        }
        let proxy = MainWindowCloseWindowDelegate(
            gate: gate,
            underlying: window.delegate as AnyObject?
        )
        withUnsafeMutablePointer(to: &proxyKey) { keyPointer in
            objc_setAssociatedObject(window, keyPointer, proxy, .OBJC_ASSOCIATION_RETAIN)
        }
        window.delegate = proxy
    }
}
