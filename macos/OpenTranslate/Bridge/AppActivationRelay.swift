import Foundation

@MainActor
final class AppActivationRelay {
    private var callbacks: [ObjectIdentifier: @MainActor () -> Void] = [:]

    func setRefresh(_ refresh: (@MainActor () -> Void)?, for owner: AnyObject) {
        let key = ObjectIdentifier(owner)
        if let refresh {
            callbacks[key] = refresh
        } else {
            callbacks.removeValue(forKey: key)
        }
    }

    func appDidBecomeActive() {
        for refresh in callbacks.values {
            refresh()
        }
    }
}
