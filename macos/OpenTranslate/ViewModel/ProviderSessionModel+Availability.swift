import Foundation

@MainActor
extension ProviderSessionModel {
    static let textTranslationUnsupportedReason = "This provider cannot translate text."

    static func unavailableReason(after response: ProviderSwitchResponse) -> String? {
        if response.capabilities.textTranslation {
            return nil
        }
        return response.error ?? textTranslationUnsupportedReason
    }
}
