import Foundation

enum TrayMenuEntry: Hashable, CaseIterable {
    case openMain
    case quickTranslate
    case separator
    case quit

    var label: String {
        switch self {
        case .openMain:
            return "Open OpenTranslate"
        case .quickTranslate:
            return "Quick Translate"
        case .separator:
            return ""
        case .quit:
            return "Quit"
        }
    }

    var accessibilityIdentifier: String {
        label
    }
}
