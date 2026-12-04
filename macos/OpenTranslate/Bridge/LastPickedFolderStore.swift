import Foundation

protocol LastPickedFolderStoring: Sendable {
    @MainActor func rememberedFolderURL() -> URL?
    @MainActor func rememberFolder(of fileURL: URL)
}

@MainActor
final class UserDefaultsLastPickedFolderStore: LastPickedFolderStoring {
    static let defaultsKey = "OpenTranslateLastPickedFileFolder"

    private let defaults: UserDefaults

    init(defaults: UserDefaults = UserDefaults.standard) {
        self.defaults = defaults
    }

    func rememberedFolderURL() -> URL? {
        guard let storedPath = defaults.string(forKey: Self.defaultsKey) else {
            return nil
        }
        var isDirectory: ObjCBool = false
        guard
            FileManager.default.fileExists(atPath: storedPath, isDirectory: &isDirectory),
            isDirectory.boolValue
        else {
            return nil
        }
        return URL(fileURLWithPath: storedPath, isDirectory: true)
    }

    func rememberFolder(of fileURL: URL) {
        defaults.set(
            fileURL.deletingLastPathComponent().path,
            forKey: Self.defaultsKey
        )
    }
}
