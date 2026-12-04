import Foundation
import XCTest

@MainActor
final class LastPickedFolderStoreTests: XCTestCase {
    private func makeIsolatedStore() throws
        -> (UserDefaultsLastPickedFolderStore, UserDefaults, String) {
        let suiteName = "LastPickedFolderStoreTests-\(UUID().uuidString)"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suiteName))
        let store = UserDefaultsLastPickedFolderStore(defaults: defaults)
        return (store, defaults, suiteName)
    }

    func testAFreshStoreRemembersNothing() throws {
        let (store, defaults, suiteName) = try makeIsolatedStore()
        defer { defaults.removePersistentDomain(forName: suiteName) }
        XCTAssertNil(store.rememberedFolderURL())
    }

    func testRememberedFolderIsTheParentOfThePickedFile() throws {
        let (store, defaults, suiteName) = try makeIsolatedStore()
        defer { defaults.removePersistentDomain(forName: suiteName) }
        let pickedFile = FileManager.default.temporaryDirectory
            .appendingPathComponent("picked-\(UUID().uuidString).txt")
        store.rememberFolder(of: pickedFile)
        XCTAssertEqual(
            store.rememberedFolderURL()?.path,
            FileManager.default.temporaryDirectory.path
        )
    }

    func testAFolderSeededUnderTheDefaultsKeyIsReported() throws {
        let (store, defaults, suiteName) = try makeIsolatedStore()
        defer { defaults.removePersistentDomain(forName: suiteName) }
        defaults.set(
            FileManager.default.temporaryDirectory.path,
            forKey: UserDefaultsLastPickedFolderStore.defaultsKey
        )
        XCTAssertEqual(
            store.rememberedFolderURL()?.path,
            FileManager.default.temporaryDirectory.path
        )
    }

    func testAMissingFolderIsNotReported() throws {
        let (store, defaults, suiteName) = try makeIsolatedStore()
        defer { defaults.removePersistentDomain(forName: suiteName) }
        let goneDirectory = FileManager.default.temporaryDirectory
            .appendingPathComponent("gone-\(UUID().uuidString)")
        store.rememberFolder(of: goneDirectory.appendingPathComponent("notes.txt"))
        XCTAssertNil(store.rememberedFolderURL())
    }

    func testAStoredPathThatIsNotADirectoryIsNotReported() throws {
        let (store, defaults, suiteName) = try makeIsolatedStore()
        defer { defaults.removePersistentDomain(forName: suiteName) }
        defaults.set("/dev/null", forKey: UserDefaultsLastPickedFolderStore.defaultsKey)
        XCTAssertNil(store.rememberedFolderURL())
    }
}
