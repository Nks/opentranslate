import Foundation

@MainActor
extension MainViewModel {
    func executeTranslate() async {
        guard activeProviderId != nil else {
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
            let result = try await core.translate(input: TranslationInput(
                text: sourceText,
                source: sourceSelection,
                targetLanguage: targetLanguage ?? "en",
                format: nil,
                timeoutMs: nil
            ))
            if let result {
                translatedText = result.translatedText
                detectedSourceLanguage = result.detectedSourceLanguage
                await recordHistoryEntry(
                    translated: result.translatedText,
                    detected: result.detectedSourceLanguage
                )
                await maybeAutoSwitchTarget(result.detectedSourceLanguage)
            }
        } catch {
            let failure = formatted(error)
            translationError = failure.short
            translationErrorDetail = failure.detail
        }
    }

    func maybeAutoSwitchTarget(_ detected: String?) async {
        guard let detected else {
            return
        }
        guard case .auto = sourceSelection else {
            return
        }
        guard let currentTarget = targetLanguage, detected == currentTarget else {
            return
        }
        guard let candidate = LanguagePairRules.fallbackTarget(
            history: targetHistory,
            detectedSourceCode: detected,
            currentTarget: currentTarget
        ) else {
            return
        }
        targetLanguage = candidate
        await persistSelection()
        scheduleTranslate()
    }

    func recordHistoryEntry(translated: String, detected: String?) async {
        let sourceLanguageCode: String
        if let detected {
            sourceLanguageCode = detected
        } else if case .explicit(let code) = sourceSelection {
            sourceLanguageCode = code
        } else {
            sourceLanguageCode = "auto"
        }
        do {
            _ = try await core.historyAdd(request: HistoryAddRequest(
                sourceText: sourceText,
                translatedText: translated,
                sourceLanguageCode: sourceLanguageCode,
                targetLanguageCode: targetLanguage ?? "en",
                provider: activeProviderId ?? "unknown"
            ))
        } catch {
            recordFailure(formatted(error))
        }
    }

    func persistSelection() async {
        let patch = SettingsAppPatch.activeProviderJSON(
            providerId: activeProviderId,
            source: sourceSelection,
            target: targetLanguage
        )
        do {
            _ = try await core.settingsUpdate(
                patch: SettingsPatch(app: patch, providers: nil)
            )
        } catch {
            recordFailure(formatted(error))
        }
    }

    func pushTargetHistory(_ code: String?) async {
        guard let next = LanguagePairRules.pushedTargetHistory(
            history: targetHistory,
            picked: code
        ) else {
            return
        }
        targetHistory = next
        do {
            _ = try await core.settingsUpdate(
                patch: SettingsPatch(
                    app: SettingsAppPatch.targetHistoryJSON(next),
                    providers: nil
                )
            )
        } catch {
            recordFailure(formatted(error))
        }
    }

    func formatted(_ error: Error) -> FormattedError {
        if let coreError = error as? CoreError {
            return formatError(error: coreError)
        }
        let text = String(describing: error)
        return formatError(error: CoreError.Unknown(ErrorParts(
            name: "Error",
            message: text,
            appText: "",
            detail: text
        )))
    }
}
