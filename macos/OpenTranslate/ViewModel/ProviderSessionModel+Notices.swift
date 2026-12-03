import Foundation

@MainActor
extension ProviderSessionModel {
    func dismissProviderError() {
        clearProviderNotice()
    }

    func dismissAppError() {
        clearAppNotice()
    }
}
