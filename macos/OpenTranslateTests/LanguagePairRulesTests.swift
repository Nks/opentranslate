import XCTest

final class LanguagePairRulesTests: XCTestCase {
    func testSourceChangeAutoKeepsTarget() {
        let next = LanguagePairRules.applySourceChange(
            current: LanguagePair(source: .explicit(code: "fr"), target: "de"),
            picked: nil
        )
        XCTAssertEqual(next.source, .auto)
        XCTAssertEqual(next.target, "de")
    }

    func testSourceChangeConflictSwapsToPreviousExplicitSource() {
        let next = LanguagePairRules.applySourceChange(
            current: LanguagePair(source: .explicit(code: "fr"), target: "es"),
            picked: "es"
        )
        XCTAssertEqual(next.source, .explicit(code: "es"))
        XCTAssertEqual(next.target, "fr")
    }

    func testSourceChangeConflictFromAutoNullsTarget() {
        let next = LanguagePairRules.applySourceChange(
            current: LanguagePair(source: .auto, target: "es"),
            picked: "es"
        )
        XCTAssertEqual(next.source, .explicit(code: "es"))
        XCTAssertNil(next.target)
    }

    func testTargetChangeConflictPromotesOldTarget() {
        let next = LanguagePairRules.applyTargetChange(
            current: LanguagePair(source: .explicit(code: "fr"), target: "es"),
            picked: "fr"
        )
        XCTAssertEqual(next.source, .explicit(code: "es"))
        XCTAssertEqual(next.target, "fr")
    }

    func testTargetChangeConflictFromAutoFallsBackToAuto() {
        let next = LanguagePairRules.applyTargetChange(
            current: LanguagePair(source: .auto, target: nil),
            picked: "en"
        )
        XCTAssertEqual(next.source, .auto)
        XCTAssertEqual(next.target, "en")
    }

    func testTargetHistoryMovesToFrontDedupesAndCapsAtFive() {
        var history = ["en", "fr", "de", "it", "pt"]
        history = LanguagePairRules.pushedTargetHistory(history: history, picked: "es") ?? history
        XCTAssertEqual(history, ["es", "en", "fr", "de", "it"])
        history = LanguagePairRules.pushedTargetHistory(history: history, picked: "fr") ?? history
        XCTAssertEqual(history, ["fr", "es", "en", "de", "it"])
    }

    func testTargetHistoryIgnoresEmptyPicks() {
        XCTAssertNil(LanguagePairRules.pushedTargetHistory(history: ["en"], picked: nil))
        XCTAssertNil(LanguagePairRules.pushedTargetHistory(history: ["en"], picked: ""))
    }

    func testReconcileSourceKeepsSupportedExplicitAndFallsBackOtherwise() {
        let languages = [makeLanguage(code: "en"), makeLanguage(code: "es")]
        XCTAssertEqual(
            LanguagePairRules.reconcileSource(
                previous: .explicit(code: "en"),
                fromCore: .auto,
                languages: languages
            ),
            .explicit(code: "en")
        )
        XCTAssertEqual(
            LanguagePairRules.reconcileSource(
                previous: .explicit(code: "zz"),
                fromCore: .auto,
                languages: languages
            ),
            .auto
        )
        XCTAssertEqual(
            LanguagePairRules.reconcileSource(
                previous: .auto,
                fromCore: .explicit(code: "es"),
                languages: languages
            ),
            .explicit(code: "es")
        )
    }

    func testReconcileTargetKeepsSupportedAndFallsBackOtherwise() {
        let languages = [makeLanguage(code: "en", supportsSource: false)]
        XCTAssertEqual(
            LanguagePairRules.reconcileTarget(
                previous: "en",
                fromCore: "es",
                languages: languages
            ),
            "en"
        )
        XCTAssertEqual(
            LanguagePairRules.reconcileTarget(
                previous: "de",
                fromCore: "es",
                languages: languages
            ),
            "es"
        )
        XCTAssertEqual(
            LanguagePairRules.reconcileTarget(
                previous: nil,
                fromCore: "es",
                languages: languages
            ),
            "es"
        )
    }

    func testReconcileIgnoresSourceOnlyLanguagesForTarget() {
        let languages = [makeLanguage(code: "en", supportsTarget: false)]
        XCTAssertEqual(
            LanguagePairRules.reconcileTarget(
                previous: "en",
                fromCore: nil,
                languages: languages
            ),
            nil
        )
    }

    func testFirstSupportedTarget() {
        let languages = [
            makeLanguage(code: "eo", supportsTarget: false),
            makeLanguage(code: "es"),
        ]
        XCTAssertEqual(LanguagePairRules.firstSupportedTarget(languages), "es")
    }

    func testFallbackTargetSkipsDetectedAndCurrent() {
        XCTAssertEqual(
            LanguagePairRules.fallbackTarget(
                history: ["en", "es", "de"],
                detectedSourceCode: "en",
                currentTarget: "en"
            ),
            "es"
        )
        XCTAssertNil(
            LanguagePairRules.fallbackTarget(
                history: ["en"],
                detectedSourceCode: "en",
                currentTarget: "en"
            )
        )
    }

    func testSelectorItemsPinAutoDetectFirstForSource() {
        let items = LanguagePairRules.selectorItems(
            languages: [makeLanguage(code: "en", name: "English")],
            autoDetectOption: true,
            query: "",
            selectedCode: nil
        )
        XCTAssertEqual(items.first?.label, "Auto Detect")
        XCTAssertEqual(items.count, 2)
    }

    func testSelectorItemsSearchPrefersAutoAndSelectedThenMatches() {
        let languages = [
            makeLanguage(code: "fr", name: "French"),
            makeLanguage(code: "de", name: "German"),
        ]
        let items = LanguagePairRules.selectorItems(
            languages: languages,
            autoDetectOption: true,
            query: " fr",
            selectedCode: "de"
        )
        XCTAssertEqual(items.map { item in item.value }, ["__auto__", "de", "fr"])
    }

    func testSelectorItemsSearchTrimsNewlinesLikeJavaScriptTrim() {
        let items = LanguagePairRules.selectorItems(
            languages: [makeLanguage(code: "fr", name: "French")],
            autoDetectOption: true,
            query: "\n French\n",
            selectedCode: nil
        )
        XCTAssertEqual(items.map { item in item.value }, ["__auto__", "fr"])
    }

    func testSelectorItemsSearchMatchesCodeWithoutAutoForTarget() {
        let languages = [
            makeLanguage(code: "fr", name: "French"),
            makeLanguage(code: "de", name: "German"),
        ]
        let items = LanguagePairRules.selectorItems(
            languages: languages,
            autoDetectOption: false,
            query: "DEU",
            selectedCode: nil
        )
        XCTAssertTrue(items.isEmpty)
        let codeMatches = LanguagePairRules.selectorItems(
            languages: languages,
            autoDetectOption: false,
            query: "de",
            selectedCode: nil
        )
        XCTAssertEqual(codeMatches.map { item in item.value }, ["de"])
    }

    func testTrimmedJavaScriptWhitespaceCoversSpacesTabsAndNewlines() {
        XCTAssertEqual(LanguagePairRules.trimmedJavaScriptWhitespace("  \n\t hi \u{00A0} "), "hi")
        XCTAssertEqual(LanguagePairRules.trimmedJavaScriptWhitespace("   "), "")
        XCTAssertEqual(LanguagePairRules.trimmedJavaScriptWhitespace("keep me"), "keep me")
    }
}
