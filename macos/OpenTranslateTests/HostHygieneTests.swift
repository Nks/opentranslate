import XCTest

@MainActor
final class HostHygieneTests: XCTestCase {
    func testUnitBundleRunsHostlessSoTheAppNeverBootsInTests() {
        XCTAssertNotEqual(
            Bundle.main.bundleIdentifier,
            "com.opentranslate.desktop",
            "the tests ran inside the OpenTranslate app host; the launched app constructs the production core"
        )
    }

    func testProductionCoreConstructorIsNeverCalledInThisProcess() {
        XCTAssertEqual(CoreHost.productionConstructorCallCount, 0)
    }
}
