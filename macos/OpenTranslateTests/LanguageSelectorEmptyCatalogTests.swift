import Foundation
import SwiftUI
import XCTest

@MainActor
final class LanguageSelectorEmptyCatalogTests: XCTestCase {
    func testEmptyCatalogReasonStaysThePinnedSentence() {
        XCTAssertEqual(
            LanguageSelectorView.emptyCatalogReason,
            "Active provider returned no languages \u{2014} pick another provider in Settings"
        )
    }

    func testEmptyCatalogSendsNoTranslateRequestAndNoHistoryEntry() async {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(
            enabled: ["libretranslate": true],
            active: makeSelection(providerId: "libretranslate")
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(languages: []),
        ]
        let (viewModel, session) = makeMainFlow(core: core)
        await viewModel.bootstrap()
        XCTAssertNil(session.targetLanguage)
        XCTAssertFalse(session.canTranslate)
        viewModel.onSourceInput("Hello")
        await viewModel.scheduledTask?.value
        XCTAssertEqual(core.translateCalls.count, 0)
        XCTAssertEqual(core.historyAdds.count, 0)
        XCTAssertEqual(
            TranslationInputView(viewModel: viewModel).placeholder,
            LanguageSelectorView.emptyCatalogReason
        )
    }
}
