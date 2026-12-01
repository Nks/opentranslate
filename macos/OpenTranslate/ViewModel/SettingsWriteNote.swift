import Foundation

enum SettingsWriteNote {
    static let prefix = "Settings can't be saved:"

    static func isWriteBlock(_ appText: String) -> Bool {
        appText.hasPrefix(prefix)
    }
}
