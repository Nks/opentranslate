import Foundation

@MainActor
extension MainViewModel {
    func executeTranslate() async {
        guard session.activeProviderId != nil else {
            return
        }
        if LanguagePairRules.trimmedJavaScriptWhitespace(sourceText).isEmpty {
            translatedText = ""
            translationError = nil
            translationErrorDetail = nil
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
                targetLanguage: session.targetLanguage ?? "en",
                format: nil,
                timeoutMs: nil
            ))
            if let result {
                translatedText = result.translatedText
                detectedSourceLanguage = result.detectedSourceLanguage
                recordHistoryEntry(
                    translated: result.translatedText,
                    detected: result.detectedSourceLanguage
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

    func recordHistoryEntry(translated: String, detected: String?) {
        let sourceLanguageCode: String
        if let detected {
            sourceLanguageCode = detected
        } else if case .explicit(let code) = session.sourceSelection {
            sourceLanguageCode = code
        } else {
            sourceLanguageCode = "auto"
        }
        let request = HistoryAddRequest(
            sourceText: sourceText,
            translatedText: translated,
            sourceLanguageCode: sourceLanguageCode,
            targetLanguageCode: session.targetLanguage ?? "en",
            provider: session.activeProviderId ?? "unknown"
        )
        Task {
            do {
                _ = try await session.core.historyAdd(request: request)
            } catch {
                session.recordFailure(session.formatted(error))
            }
        }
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
