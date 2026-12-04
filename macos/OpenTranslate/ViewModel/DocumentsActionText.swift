import Foundation

@MainActor
extension DocumentsViewModel {
    var dropZoneDisabled: Bool {
        !supported || translating
    }

    var dropZoneButtonText: String {
        fileName.isEmpty ? "Choose file" : "Choose another file"
    }

    var dropZoneHint: String {
        dropZoneDisabled ? "Document translation is unavailable" : "Drop a document here"
    }

    var translateButtonTitle: String {
        if let targetLabel {
            return "Translate to \(targetLabel)"
        }
        return "Translate"
    }

    var translatingProgressText: String {
        "Translating \(fileName) to \(targetLabel ?? "the target language")\u{2026}"
    }
}
