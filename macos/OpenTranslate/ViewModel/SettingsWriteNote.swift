import Foundation

enum SettingsWriteNote {
    static let prefix = "Settings can't be saved:"

    static let unreadableAppText = "\(prefix) the settings file could not be read."
    static let newerVersionAppText =
        "\(prefix) they were written by a newer version of OpenTranslate."

    static func text(for block: SettingsWriteBlock) -> String {
        "\(appText(for: block.reason)) \(block.detail)"
    }

    static func isWriteBlock(_ appText: String) -> Bool {
        appText.hasPrefix(prefix)
    }

    private static func appText(for reason: SettingsWriteReason) -> String {
        switch reason {
        case .unreadable:
            return unreadableAppText
        case .newerVersion:
            return newerVersionAppText
        }
    }
}
