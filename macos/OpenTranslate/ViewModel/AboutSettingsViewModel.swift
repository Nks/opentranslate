import Foundation
import Observation

@MainActor
@Observable
final class AboutSettingsViewModel {
    static let appName = "OpenTranslate Desktop"
    static let versionLabel = "Version"
    static let summary = "MIT-licensed desktop translator with a two-pane workflow."
    static let stack = "Built with Swift, SwiftUI, and the OpenTranslate Rust core."
    static let licenseLabel = "License"
    static let licenseValue = "MIT"

    let version: String

    init(version: String = appGetVersion()) {
        self.version = version
    }
}
