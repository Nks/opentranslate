import Foundation

enum DataDirectoryPolicyError: Error, CustomStringConvertible {
    case overrideRequired

    var description: String {
        "the UITest build refuses to open the default data directory: set "
            + "OPENTRANSLATE_DATA_DIR to a private directory for this run"
    }
}

enum DataDirectoryPolicy {
    static let overrideKey = "OPENTRANSLATE_DATA_DIR"

    static func dataDirectory(
        requiresOverride: Bool,
        environment: [String: String]
    ) throws -> URL {
        if let override = environment[overrideKey], !override.isEmpty {
            return URL(fileURLWithPath: override, isDirectory: true)
        }
        if requiresOverride {
            throw DataDirectoryPolicyError.overrideRequired
        }
        let applicationSupport = FileManager.default.urls(
            for: .applicationSupportDirectory,
            in: .userDomainMask
        ).first ?? URL(fileURLWithPath: NSHomeDirectory())
            .appendingPathComponent("Library/Application Support")
        return applicationSupport.appendingPathComponent("opentranslate-desktop", isDirectory: true)
    }
}
