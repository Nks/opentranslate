import Foundation
import Observation

@MainActor
@Observable
final class MainViewModel {
    let session: ProviderSessionModel

    var sourceText = ""
    var translatedText = ""
    var detectedSourceLanguage: String?
    var translationError: String?
    var translationErrorDetail: String?
    var translationLoading = false

    var scheduleID = 0
    var scheduledTask: Task<Void, Never>?
    @ObservationIgnored private(set) var pendingHistoryTask: Task<Void, Never>?

    init(session: ProviderSessionModel) {
        self.session = session
    }

    var surfacedFailures: [FormattedError] { session.surfacedFailures }
    var providerError: String? {
        if case .providerUnavailable = workspaceState {
            return nil
        }
        return session.providerError
    }
    var providerErrorDetail: String? {
        if case .providerUnavailable = workspaceState {
            return nil
        }
        return session.providerErrorDetail
    }
    var appError: String? { session.appError }
    var appErrorDetail: String? { session.appErrorDetail }
    var statusLoading: Bool { translationLoading || session.providerLoading }
    var workspaceState: MainWorkspaceState {
        if let reason = session.providerUnavailableReason, session.hasConfiguredProvider {
            return .providerUnavailable(reason: reason)
        }
        if session.hasEmptyCatalog {
            return .emptyCatalog
        }
        if session.hasConfiguredProvider {
            return .editor
        }
        return .configureProvider
    }

    func recordHistoryEntry(translated: String, detected: String?, target: String) {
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
            targetLanguageCode: target,
            provider: session.activeProviderId ?? "unknown"
        )
        pendingHistoryTask = Task {
            do {
                _ = try await session.core.historyAdd(request: request)
            } catch {
                session.recordFailure(session.formatted(error))
            }
        }
    }

    func bootstrap() async {
        await session.bootstrap()
        scheduleTranslateIfPossible()
    }

    func switchProvider(_ providerId: String) async {
        cancelSchedule()
        await session.switchProvider(providerId)
        scheduleTranslateIfPossible()
    }

    private func scheduleTranslateIfPossible() {
        guard session.canTranslate,
              !sourceText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            return
        }
        scheduleTranslate()
    }

    func changeSource(_ code: String?) async {
        await session.changeSource(code)
        scheduleTranslate()
    }

    func changeTarget(_ code: String?) async {
        await session.changeTarget(code)
        scheduleTranslate()
    }

    func onSourceInput(_ text: String) {
        sourceText = text
        scheduleTranslate()
    }

    func swapLanguages() async {
        guard case .explicit(let currentSource) = session.sourceSelection else {
            return
        }
        if let currentTarget = session.targetLanguage {
            session.setSourceSelection(.explicit(code: currentTarget))
        }
        if !currentSource.isEmpty {
            session.targetLanguage = currentSource
        }
        if !translatedText.isEmpty {
            sourceText = translatedText
            translatedText = ""
        }
        await session.persistSelection()
        scheduleTranslate()
    }

    func clearInput() {
        sourceText = ""
        translatedText = ""
        detectedSourceLanguage = nil
        translationError = nil
        translationErrorDetail = nil
        cancelSchedule()
        session.core.translateCancel()
    }

    func dismissProviderError() {
        session.dismissProviderError()
    }

    func dismissAppError() {
        session.dismissAppError()
    }

    func retryTranslation() {
        scheduleTranslate()
    }

    func receiveQuickTranslateText(_ text: String) {
        sourceText = text
        scheduleTranslate()
    }

    func scheduleTranslate() {
        cancelSchedule()
        let id = scheduleID
        let nanoseconds = session.debounceNanoseconds
        scheduledTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: nanoseconds)
            if Task.isCancelled {
                return
            }
            guard let self else {
                return
            }
            if self.scheduleID != id {
                return
            }
            await self.executeTranslate()
        }
    }

    func cancelSchedule() {
        scheduleID += 1
        scheduledTask?.cancel()
        scheduledTask = nil
    }
}
