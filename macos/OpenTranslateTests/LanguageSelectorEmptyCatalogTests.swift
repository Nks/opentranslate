import Foundation
import XCTest

final class LanguageSelectorEmptyCatalogTests: XCTestCase {
    func testEmptyCatalogReasonStaysThePinnedSentence() {
        XCTAssertEqual(
            LanguageSelectorView.emptyCatalogReason,
            "Active provider returned no languages \u{2014} pick another provider in Settings"
        )
    }
}
