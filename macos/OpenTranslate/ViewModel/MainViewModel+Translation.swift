import Foundation

@MainActor
extension MainViewModel {
    func executeTranslate() async {
        guard session.activeProviderId != nil else {
            return
        }
        if sourceText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            translatedText = ""
            translationError = nil
            translationErrorDetail = nil
            return
        }
        guard let targetLanguage = session.targetLanguage else {
            return
        }
        translationLoading = true
        translationError = nil
        translationErrorDetail = nil
        defer { translationLoading = false }

        do {
            let result = try await session.core.translate(input: TranslationInput(
                text: sourceText,
                source: session.sourceSelection,
                targetLanguage: targetLanguage,
                format: nil,
                timeoutMs: nil
            ))
            if let result {
                translatedText = result.translatedText
                detectedSourceLanguage = result.detectedSourceLanguage
                recordHistoryEntry(
                    translated: result.translatedText,
                    detected: result.detectedSourceLanguage,
                    target: targetLanguage
                )
                await maybeAutoSwitchTarget(result.detectedSourceLanguage)
            }
        } catch {
            let failure = session.formatted(error)
            translationError = failure.short
            translationErrorDetail = failure.detail
        }
    }

    func maybeAutoSwitchTarget(_ detected: String?) async {
        guard let detected else {
            return
        }
        guard case .auto = session.sourceSelection else {
            return
        }
        guard let currentTarget = session.targetLanguage, detected == currentTarget else {
            return
        }
        guard let candidate = LanguagePairRules.fallbackTarget(
            history: session.targetHistory,
            detectedSourceCode: detected,
            currentTarget: currentTarget
        ) else {
            return
        }
        session.targetLanguage = candidate
        await session.persistSelection()
        scheduleTranslate()
    }

    func loadHistoryEntry(_ entry: HistoryEntry) async {
        sourceText = entry.sourceText
        translatedText = entry.translatedText
        if !entry.sourceLanguageCode.isEmpty {
            session.setSourceSelection(.explicit(code: entry.sourceLanguageCode))
        }
        session.targetLanguage = entry.targetLanguageCode
        await session.persistSelection()
    }
}
