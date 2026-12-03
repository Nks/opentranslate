import Accessibility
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
    @ObservationIgnored private var providerSwitchInFlight = false
    @ObservationIgnored private var lastHandledProviderId: String?

    init(
        session: ProviderSessionModel,
        picker: any DocumentPicking,
        revealer: any DocumentRevealing
    ) {
        self.session = session
        self.picker = picker
        self.revealer = revealer
    }

    var surfacedFailures: [FormattedError] { session.surfacedFailures }
    var providerError: String? { session.providerError }
    var providerErrorDetail: String? { session.providerErrorDetail }
    var appError: String? { session.appError }
    var appErrorDetail: String? { session.appErrorDetail }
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
        if let statusError {
            if statusError.category == "internal_app_error" {
                return "Unable to check document support. \(statusError.short)"
            }
            return statusError.short
        }
        if let status {
            return status.message
        }
        return "Unable to check document support"
    }

    var checkFailureText: String? {
        guard statusError != nil else {
            return nil
        }
        return statusMessage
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
        windowShown = true
        lastHandledProviderId = session.activeProviderId
        await checkSupport()
    }

    func onDisappear() {
        windowShown = false
    }

    func switchProvider(_ providerId: String) async {
        providerSwitchInFlight = true
        defer {
            providerSwitchInFlight = false
        }
        await session.switchProvider(providerId)
        lastHandledProviderId = session.activeProviderId
        resetDocumentState()
        await checkSupport()
    }

    func activeProviderChanged() async {
        guard windowShown,
              !providerSwitchInFlight,
              session.activeProviderId != lastHandledProviderId else {
            return
        }
        lastHandledProviderId = session.activeProviderId
        resetDocumentState()
        await checkSupport()
    }

    func dismissProviderError() {
        session.dismissProviderError()
    }

    func dismissAppError() {
        session.dismissAppError()
    }

    func checkSupport() async {
        checking = true
        defer {
            checking = false
        }
        do {
            status = try await session.core.documentStatus()
            statusError = nil
        } catch {
            status = nil
            let failure = session.formatted(error)
            let repeatsShownFailure = statusError?.short == failure.short
            statusError = failure
            session.noteFailure(failure)
            if !repeatsShownFailure {
                AccessibilityNotification.Announcement(failure.short).post()
            }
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
