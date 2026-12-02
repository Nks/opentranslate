import XCTest

final class DataDirectoryPolicyTests: XCTestCase {
    func testOverrideIsUsedWhenOverrideRequired() throws {
        let url = try DataDirectoryPolicy.dataDirectory(
            requiresOverride: true,
            environment: [DataDirectoryPolicy.overrideKey: "/tmp/ot-private-run"]
        )
        XCTAssertEqual(url.path, "/tmp/ot-private-run")
    }

    func testOverrideIsUsedWithoutOverrideRequirement() throws {
        let url = try DataDirectoryPolicy.dataDirectory(
            requiresOverride: false,
            environment: [DataDirectoryPolicy.overrideKey: "/tmp/ot-private-run"]
        )
        XCTAssertEqual(url.path, "/tmp/ot-private-run")
    }

    func testOverrideRequirementRefusesMissingOverride() {
        XCTAssertThrowsError(try DataDirectoryPolicy.dataDirectory(
            requiresOverride: true,
            environment: [:]
        )) { error in
            XCTAssertTrue(
                String(describing: error).contains(DataDirectoryPolicy.overrideKey),
                "refusal text must name the variable to set"
            )
        }
    }

    func testOverrideRequirementRefusesEmptyOverride() {
        XCTAssertThrowsError(try DataDirectoryPolicy.dataDirectory(
            requiresOverride: true,
            environment: [DataDirectoryPolicy.overrideKey: ""]
        )) { error in
            XCTAssertTrue(
                String(describing: error).contains(DataDirectoryPolicy.overrideKey),
                "refusal text must name the variable to set"
            )
        }
    }

    func testNoOverrideRequirementFallsBackToApplicationSupport() throws {
        let url = try DataDirectoryPolicy.dataDirectory(
            requiresOverride: false,
            environment: [:]
        )
        XCTAssertTrue(url.path.hasSuffix("opentranslate-desktop"))
    }
}
