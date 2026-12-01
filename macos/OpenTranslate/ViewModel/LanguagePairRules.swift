import Foundation

struct LanguagePair: Equatable {
    var source: SourceLanguageSelection
    var target: String?
}

struct LanguageSelectorItem: Identifiable, Equatable {
    static let autoDetectValue = "__auto__"
    static let autoDetectLabel = "Auto Detect"

    let id: String
    let label: String
    let value: String

    static var autoDetect: LanguageSelectorItem {
        LanguageSelectorItem(id: autoDetectValue, label: autoDetectLabel, value: autoDetectValue)
    }
}

enum LanguagePairRules {
    static let targetHistoryMax = 5

    static func applySourceChange(current: LanguagePair, picked: String?) -> LanguagePair {
        guard let picked else {
            return LanguagePair(source: .auto, target: current.target)
        }
        if current.target != picked {
            return LanguagePair(source: .explicit(code: picked), target: current.target)
        }
        var previousExplicitSource: String?
        if case .explicit(let code) = current.source {
            previousExplicitSource = code
        }
        return LanguagePair(source: .explicit(code: picked), target: previousExplicitSource)
    }

    static func applyTargetChange(current: LanguagePair, picked: String?) -> LanguagePair {
        guard let picked else {
            return LanguagePair(source: current.source, target: nil)
        }
        var sourceConflicts = false
        if case .explicit(let code) = current.source, code == picked {
            sourceConflicts = true
        }
        if !sourceConflicts {
            return LanguagePair(source: current.source, target: picked)
        }
        let promotedSource: SourceLanguageSelection
        if let previousTarget = current.target {
            promotedSource = .explicit(code: previousTarget)
        } else {
            promotedSource = .auto
        }
        return LanguagePair(source: promotedSource, target: picked)
    }

    static func pushedTargetHistory(history: [String], picked: String?) -> [String]? {
        guard let picked, !picked.isEmpty else {
            return nil
        }
        let filtered = history.filter { entry in entry != picked }
        return ([picked] + filtered).prefix(targetHistoryMax).map { entry in entry }
    }

    static func reconcileSource(
        previous: SourceLanguageSelection,
        fromCore: SourceLanguageSelection,
        languages: [Language]
    ) -> SourceLanguageSelection {
        guard case .explicit(let code) = previous else {
            return fromCore
        }
        let stillSupported = languages.contains { language in
            language.supportsSource && language.code == code
        }
        return stillSupported ? previous : fromCore
    }

    static func reconcileTarget(
        previous: String?,
        fromCore: String?,
        languages: [Language]
    ) -> String? {
        guard let previous else {
            return fromCore
        }
        let stillSupported = languages.contains { language in
            language.supportsTarget && language.code == previous
        }
        return stillSupported ? previous : fromCore
    }

    static func firstSupportedTarget(_ languages: [Language]) -> String? {
        languages.first { language in language.supportsTarget }?.code
    }

    static func fallbackTarget(
        history: [String],
        detectedSourceCode: String,
        currentTarget: String?
    ) -> String? {
        for candidate in history where candidate != detectedSourceCode && candidate != currentTarget {
            return candidate
        }
        return nil
    }

    static func selectorItems(
        languages: [Language],
        autoDetectOption: Bool,
        query: String,
        selectedCode: String?
    ) -> [LanguageSelectorItem] {
        let languageItems = languages.map { language in
            LanguageSelectorItem(id: language.code, label: language.name, value: language.code)
        }
        let allItems: [LanguageSelectorItem]
        if autoDetectOption {
            allItems = [LanguageSelectorItem.autoDetect] + languageItems
        } else {
            allItems = languageItems
        }
        let trimmedQuery = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        if trimmedQuery.isEmpty {
            return allItems
        }
        let matched = languageItems.filter { item in
            item.label.lowercased().contains(trimmedQuery)
                || item.value.lowercased().contains(trimmedQuery)
        }
        let selectedItem = selectedCode.flatMap { code in
            languageItems.first { item in item.value == code }
        }
        let matchedWithoutSelected: [LanguageSelectorItem]
        if let selectedItem {
            matchedWithoutSelected = matched.filter { item in item.value != selectedItem.value }
        } else {
            matchedWithoutSelected = matched
        }
        var prefix: [LanguageSelectorItem] = []
        if autoDetectOption {
            prefix.append(LanguageSelectorItem.autoDetect)
        }
        if let selectedItem {
            prefix.append(selectedItem)
        }
        return prefix + matchedWithoutSelected
    }

    static func trimmedJavaScriptWhitespace(_ text: String) -> String {
        let characters = Array(text)
        var start = 0
        var end = characters.count
        while start < end, isJavaScriptTrimSpace(characters[start]) {
            start += 1
        }
        while end > start, isJavaScriptTrimSpace(characters[end - 1]) {
            end -= 1
        }
        return String(characters[start..<end])
    }

    private static func isJavaScriptTrimSpace(_ character: Character) -> Bool {
        character.isWhitespace
            || character.unicodeScalars.contains { scalar in scalar == "\u{FEFF}" }
    }
}
