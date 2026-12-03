import Foundation
import XCTest

final class SettingsSliceJSONTests: XCTestCase {
    private func dependency(_ equalsJSON: String) -> ProviderFieldDependency {
        ProviderFieldDependency(key: "authMode", equals: equalsJSON)
    }

    func testStringDependencyMatchesStoredString() {
        XCTAssertTrue(SettingsSliceJSON.dependsOnMatches(
            storedValue: "service-account",
            dependency: dependency("\"service-account\"")
        ))
    }

    func testStringDependencyRejectsDifferentString() {
        XCTAssertFalse(SettingsSliceJSON.dependsOnMatches(
            storedValue: "api-key",
            dependency: dependency("\"service-account\"")
        ))
    }

    func testNumberDependencyMatchesStoredNumberIgnoringJSONSpacing() {
        XCTAssertTrue(SettingsSliceJSON.dependsOnMatches(
            storedValue: NSNumber(value: 15000),
            dependency: dependency(" 15000 ")
        ))
    }

    func testNumberDependencyRejectsDifferentNumber() {
        XCTAssertFalse(SettingsSliceJSON.dependsOnMatches(
            storedValue: NSNumber(value: 15000),
            dependency: dependency("15001")
        ))
    }

    func testBooleanDependencyMatchesStoredBoolean() {
        XCTAssertTrue(SettingsSliceJSON.dependsOnMatches(
            storedValue: NSNumber(value: true),
            dependency: dependency("true")
        ))
        XCTAssertFalse(SettingsSliceJSON.dependsOnMatches(
            storedValue: NSNumber(value: false),
            dependency: dependency("true")
        ))
    }

    func testBooleanDependencyDoesNotMatchEquivalentNumber() {
        XCTAssertFalse(SettingsSliceJSON.dependsOnMatches(
            storedValue: NSNumber(value: true),
            dependency: dependency("1")
        ))
    }

    func testNullDependencyMatchesOnlyNull() {
        XCTAssertTrue(SettingsSliceJSON.dependsOnMatches(
            storedValue: NSNull(),
            dependency: dependency("null")
        ))
        XCTAssertFalse(SettingsSliceJSON.dependsOnMatches(
            storedValue: "null",
            dependency: dependency("null")
        ))
    }

    func testMissingStoredValueNeverMatches() {
        XCTAssertFalse(SettingsSliceJSON.dependsOnMatches(
            storedValue: nil,
            dependency: dependency("\"service-account\"")
        ))
    }

    func testObjectDependencyMatchesRegardlessOfKeyOrder() {
        XCTAssertTrue(SettingsSliceJSON.dependsOnMatches(
            storedValue: ["a": NSNumber(value: 1), "b": "x"] as [String: Any],
            dependency: dependency("{\"b\":\"x\",\"a\":1}")
        ))
    }

    func testObjectDependencyRejectsDifferentValue() {
        XCTAssertFalse(SettingsSliceJSON.dependsOnMatches(
            storedValue: ["a": NSNumber(value: 1), "b": "y"] as [String: Any],
            dependency: dependency("{\"b\":\"x\",\"a\":1}")
        ))
    }

    func testArrayDependencyKeepsElementOrder() {
        XCTAssertTrue(SettingsSliceJSON.dependsOnMatches(
            storedValue: [NSNumber(value: 1), "x"] as [Any],
            dependency: dependency("[1,\"x\"]")
        ))
        XCTAssertFalse(SettingsSliceJSON.dependsOnMatches(
            storedValue: ["x", NSNumber(value: 1)] as [Any],
            dependency: dependency("[1,\"x\"]")
        ))
    }

    func testInvalidDependencyTextNeverMatches() {
        XCTAssertFalse(SettingsSliceJSON.dependsOnMatches(
            storedValue: "x",
            dependency: dependency("not json at all")
        ))
    }

    func testEmptyDependencyTextNeverMatches() {
        XCTAssertFalse(SettingsSliceJSON.dependsOnMatches(
            storedValue: "x",
            dependency: dependency("")
        ))
    }
}
