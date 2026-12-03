import XCTest

final class ExpectValueRuleTests: XCTestCase {
    private let editorChannels = ["Source text", "", "", ""]
    private let buttonChannels = ["Swap languages", "", "", ""]

    func testMissingElementNeverMatches() {
        XCTAssertFalse(
            ExpectValueRule.matched(
                expected: "",
                exists: false,
                channels: [],
                value: ""
            )
        )
        XCTAssertFalse(
            ExpectValueRule.matched(
                expected: "Hola mundo",
                exists: false,
                channels: ["Hola mundo"],
                value: "Hola mundo"
            )
        )
    }

    func testNonEmptyExpectedNeedsItsOwnChannel() {
        XCTAssertTrue(
            ExpectValueRule.matched(
                expected: "Hola mundo",
                exists: true,
                channels: ["Translated text", "Hola mundo", ""],
                value: "Hola mundo"
            )
        )
        XCTAssertFalse(
            ExpectValueRule.matched(
                expected: "Hola mundo",
                exists: true,
                channels: ["Translated text", "", ""],
                value: ""
            )
        )
    }

    func testEmptyExpectedMatchesAnEmptyValueChannel() {
        XCTAssertTrue(
            ExpectValueRule.matched(
                expected: "",
                exists: true,
                channels: editorChannels,
                value: ""
            )
        )
    }

    func testEmptyExpectedFailsWhenTheValueStillHoldsText() {
        XCTAssertFalse(
            ExpectValueRule.matched(
                expected: "",
                exists: true,
                channels: ["Source text", "", "Hola mundo", ""],
                value: "Hola mundo"
            ),
            "main-28 checks text never persists: leftover content must not pass"
        )
    }

    func testEmptyExpectedFailsWhenTheValueHoldsWhitespace() {
        XCTAssertFalse(
            ExpectValueRule.matched(
                expected: "",
                exists: true,
                channels: ["Source text", "", "   ", ""],
                value: "   "
            ),
            "whitespace in the editor is persisted text, not a cleared editor"
        )
    }

    func testEmptyExpectedFailsWhenTheElementHasNoValueAtAll() {
        XCTAssertFalse(
            ExpectValueRule.matched(
                expected: "",
                exists: true,
                channels: buttonChannels,
                value: nil
            ),
            "a control with no value channel proves nothing about persisted text: "
                + "a text area without a value read is the wrong element, "
                + "and buttons never carry the persisted-text state the check asks about"
        )
    }

    func testEmptyExpectedDoesNotPassThroughSideChannels() {
        XCTAssertFalse(
            ExpectValueRule.matched(
                expected: "",
                exists: true,
                channels: ["Ready", "", ""],
                value: nil
            ),
            "the empty check reads the value channel only, like the Linux runner gates its "
                + "description fallback on a non-empty expectation"
        )
    }
}
