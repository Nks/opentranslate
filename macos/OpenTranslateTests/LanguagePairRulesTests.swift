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

    private var frenchAndGerman: [Language] {
        [makeLanguage(code: "fr", name: "French"), makeLanguage(code: "de", name: "German")]
    }

    func testSelectorItemsPinAutoDetectFirstForSource() {
        let items = LanguagePairRules.selectorItems(
            languages: [makeLanguage(code: "en", name: "English")],
            autoDetectOption: true,
            query: ""
        )
        XCTAssertEqual(items.first?.label, "Auto Detect")
        XCTAssertEqual(items.count, 2)
    }

    func testSelectorItemsSearchShowsMatchesOnlyWithSelectedLanguage() {
        let items = LanguagePairRules.selectorItems(
            languages: frenchAndGerman,
            autoDetectOption: false,
            query: "ger"
        )
        XCTAssertEqual(items.map { item in item.value }, ["de"])
        XCTAssertEqual(LanguagePairRules.highlightedCode(rows: items), "de")
        XCTAssertEqual(LanguagePairRules.returnSelection(highlighted: "de", rows: items), "de")
    }

    func testSelectorItemsSearchShowsMatchesOnlyWithAutoDetect() {
        let items = LanguagePairRules.selectorItems(
            languages: frenchAndGerman,
            autoDetectOption: true,
            query: "ger"
        )
        XCTAssertEqual(items.map { item in item.value }, ["de"])
        XCTAssertEqual(LanguagePairRules.highlightedCode(rows: items), "de")
        XCTAssertNil(LanguagePairRules.returnSelection(highlighted: "__auto__", rows: items))
    }

    func testSelectorItemsClearedQueryShowsEveryRowAgain() {
        let items = LanguagePairRules.selectorItems(
            languages: frenchAndGerman,
            autoDetectOption: true,
            query: "   "
        )
        XCTAssertEqual(items.map { item in item.value }, ["__auto__", "fr", "de"])
    }

    func testSelectorItemsSearchMatchesAutoDetectLabel() {
        let items = LanguagePairRules.selectorItems(
            languages: frenchAndGerman,
            autoDetectOption: true,
            query: "auto"
        )
        XCTAssertEqual(items.map { item in item.value }, ["__auto__"])
    }

    func testSelectorItemsSearchTrimsWhitespaceAndNewlinesAroundQuery() {
        let items = LanguagePairRules.selectorItems(
            languages: [makeLanguage(code: "fr", name: "French")],
            autoDetectOption: true,
            query: "\n French\n"
        )
        XCTAssertEqual(items.map { item in item.value }, ["fr"])
    }

    func testSelectorItemsSearchMatchesCodeWithoutAutoForTarget() {
        let items = LanguagePairRules.selectorItems(
            languages: frenchAndGerman,
            autoDetectOption: false,
            query: "DEU"
        )
        XCTAssertTrue(items.isEmpty)
        let codeMatches = LanguagePairRules.selectorItems(
            languages: frenchAndGerman,
            autoDetectOption: false,
            query: "de"
        )
        XCTAssertEqual(codeMatches.map { item in item.value }, ["de"])
    }

    func testHighlightedCodeTakesFirstShownRow() {
        let rows = LanguagePairRules.selectorItems(
            languages: frenchAndGerman,
            autoDetectOption: false,
            query: ""
        )
        XCTAssertEqual(LanguagePairRules.highlightedCode(rows: rows), "fr")
    }

    func testHighlightedCodeNilWhenQueryShowsNoRows() {
        let rows = LanguagePairRules.selectorItems(
            languages: [makeLanguage(code: "fr", name: "French")],
            autoDetectOption: false,
            query: "zz"
        )
        XCTAssertTrue(rows.isEmpty)
        XCTAssertNil(LanguagePairRules.highlightedCode(rows: rows))
    }

    func testReturnSelectionPicksHighlightedRowThatIsShown() {
        let rows = LanguagePairRules.selectorItems(
            languages: frenchAndGerman,
            autoDetectOption: true,
            query: ""
        )
        XCTAssertEqual(
            LanguagePairRules.returnSelection(highlighted: "fr", rows: rows),
            "fr"
        )
        XCTAssertEqual(
            LanguagePairRules.returnSelection(
                highlighted: LanguageSelectorItem.autoDetectValue,
                rows: rows
            ),
            LanguageSelectorItem.autoDetectValue
        )
    }

    func testReturnSelectionNilWhenHighlightedRowIsFilteredOut() {
        let rows = LanguagePairRules.selectorItems(
            languages: frenchAndGerman,
            autoDetectOption: false,
            query: "fr"
        )
        XCTAssertEqual(rows.map { row in row.value }, ["fr"])
        XCTAssertNil(LanguagePairRules.returnSelection(highlighted: "de", rows: rows))
        XCTAssertNil(LanguagePairRules.returnSelection(highlighted: "zz", rows: rows))
        XCTAssertNil(LanguagePairRules.returnSelection(highlighted: nil, rows: rows))
    }

    func testPickedValueMapsExplicitCode() {
        XCTAssertEqual(LanguageSelectorItem.pickedValue(for: "fr"), "fr")
    }

    func testPickedValueMapsAutoDetectToNil() {
        XCTAssertNil(
            LanguageSelectorItem.pickedValue(for: LanguageSelectorItem.autoDetectValue)
        )
    }

    func testPickedValueOfNothingHighlightedIsNil() {
        XCTAssertNil(LanguageSelectorItem.pickedValue(for: nil))
    }
}
