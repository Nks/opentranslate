import Foundation
import Observation

enum DroppedDocument: Equatable {
    case file(path: String)
    case notAFile
}

@MainActor
@Observable
final class DocumentsViewModel {
    let session: ProviderSessionModel

    private(set) var status: DocumentStatus?
    private(set) var statusError: FormattedError?
    private(set) var checking = false
    private(set) var selection: DocumentPickResponse?
    private(set) var outputPath: String?
    private(set) var translating = false
    private(set) var error: FormattedError?

    let picker: any DocumentPicking
    let revealer: any DocumentRevealing

    @ObservationIgnored private var windowShown = false
    @ObservationIgnored private var observationGeneration = 0

    init(
        session: ProviderSessionModel,
        picker: any DocumentPicking,
        revealer: any DocumentRevealing
    ) {
        self.session = session
        self.picker = picker
        self.revealer = revealer
    }

    var toasts: [AppToast] { session.toasts }
    var surfacedFailures: [FormattedError] { session.surfacedFailures }
    var providerError: String? { session.providerError }
    var supported: Bool { status?.supported == true }
    var formats: [String] { status?.formats ?? [] }
    var filePath: String? { selection?.filePath }
    var fileName: String { selection?.fileName ?? "" }
    var fileExtension: String { selection?.extension ?? "" }
    var fileFormatSupported: Bool { formats.contains(fileExtension) }
    var hasResult: Bool { outputPath != nil }

    var statusMessage: String {
        if checking {
            return "Checking provider capability..."
        }
        if let statusError, statusError.category != "unknown" {
            return statusError.short
        }
        if let status {
            return status.message
        }
        return "Unable to check document support"
    }

    var blockedReason: String? {
        if !supported {
            return statusMessage
        }
        if filePath == nil {
            return "Choose or drop a document first."
        }
        if !fileFormatSupported {
            let label = sessionExtensionLabel
            return """
            This provider does not accept \(label). \
            Supported formats: \(formats.joined(separator: ", "))
            """
        }
        if session.targetLanguage == nil {
            return "Select a target language."
        }
        return nil
    }

    var canTranslateDocument: Bool { blockedReason == nil && !translating }

    var targetLabel: String? {
        guard let code = session.targetLanguage else {
            return nil
        }
        return session.targetLanguages.first { language in language.code == code }?.name ?? code
    }

    func onAppear() async {
        armActiveProviderObservation()
        await checkSupport()
    }

    func onDisappear() {
        windowShown = false
        observationGeneration += 1
    }

    func switchProvider(_ providerId: String) async {
        observationGeneration += 1
        let generation = observationGeneration
        await session.switchProvider(providerId)
        resetDocumentState()
        await checkSupport()
        if windowShown, observationGeneration == generation {
            armActiveProviderObservation()
        }
    }

    private func armActiveProviderObservation() {
        windowShown = true
        observationGeneration += 1
        let generation = observationGeneration
        withObservationTracking {
            _ = session.activeProviderId
        } onChange: { [weak self] in
            Task { @MainActor in
                guard let self,
                      self.windowShown,
                      self.observationGeneration == generation else {
                    return
                }
                self.resetDocumentState()
                self.armActiveProviderObservation()
                await self.checkSupport()
            }
        }
    }

    func dismissProviderError() {
        session.dismissProviderError()
    }

    func dismissToast(_ id: Int) {
        session.dismissToast(id)
    }

    func checkSupport() async {
        checking = true
        statusError = nil
        defer {
            checking = false
        }
        do {
            status = try await session.core.documentStatus()
        } catch {
            status = nil
            let failure = session.formatted(error)
            statusError = failure
            session.recordFailure(failure)
        }
    }

    func pickDocument() async {
        if translating {
            return
        }
        do {
            let latestStatus = try await session.core.documentStatus()
            guard let path = picker.pickDocumentPath(formats: latestStatus.formats) else {
                return
            }
            selectFile(try await session.core.documentSelect(filePath: path))
        } catch {
            showError(error)
        }
    }

    func drop(items: [DroppedDocument]) async {
        if translating {
            return
        }
        if !supported {
            error = selectionError(statusMessage)
            return
        }
        guard items.count == 1, let item = items.first else {
            error = selectionError("Drop exactly one file.")
            return
        }
        switch item {
        case .notAFile:
            error = selectionError(
                "The dropped item is not a file. Drop a file from your computer."
            )
        case .file(let path):
            do {
                selectFile(try await session.core.documentDrop(filePath: path))
            } catch {
                showError(error)
            }
        }
    }

    func translateDocument() async {
        guard let filePath, let targetLanguage = session.targetLanguage,
              canTranslateDocument else {
            return
        }
        translating = true
        error = nil
        outputPath = nil
        defer {
            translating = false
        }
        do {
            let result = try await session.core.documentTranslate(
                request: DocumentTranslateRequest(
                    filePath: filePath,
                    sourceLanguage: documentSourceLanguage,
                    targetLanguage: targetLanguage
                )
            )
            outputPath = result.outputPath
        } catch {
            showError(error)
        }
    }

    func revealDocument() async {
        do {
            let path = try session.core.documentRevealTarget()
            revealer.reveal(path: path)
        } catch {
            showError(error)
        }
    }

    func clearError() {
        error = nil
    }

    private var sessionExtensionLabel: String {
        fileExtension.isEmpty
            ? "files without an extension"
            : "\(fileExtension) files"
    }

    private var documentSourceLanguage: DocumentSourceLanguage {
        switch session.sourceSelection {
        case .auto:
            return .auto
        case .explicit(let code):
            return .explicit(code: code)
        }
    }

    private func selectFile(_ picked: DocumentPickResponse) {
        selection = picked
        outputPath = nil
        clearError()
    }

    private func resetDocumentState() {
        selection = nil
        outputPath = nil
        error = nil
    }

    private func showError(_ shown: Error) {
        error = session.formatted(shown)
    }

    private func selectionError(_ message: String) -> FormattedError {
        FormattedError(
            short: message,
            detail: message,
            category: "unsupported_document_type"
        )
    }
}
