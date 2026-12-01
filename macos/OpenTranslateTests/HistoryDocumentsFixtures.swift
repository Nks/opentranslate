import Foundation

func makeHistoryEntry(
    id: String = "entry-1",
    sourceText: String = "Hello",
    translatedText: String = "Hola",
    sourceLanguageCode: String = "en",
    targetLanguageCode: String = "es",
    provider: String = "libretranslate",
    createdAt: String = "2026-12-01T00:00:00.000Z"
) -> HistoryEntry {
    HistoryEntry(
        id: id,
        sourceText: sourceText,
        translatedText: translatedText,
        sourceLanguageCode: sourceLanguageCode,
        targetLanguageCode: targetLanguageCode,
        provider: provider,
        createdAt: createdAt
    )
}

func makeDocumentStatus(
    supported: Bool = true,
    formats: [String] = [],
    message: String = "Document translation available"
) -> DocumentStatus {
    DocumentStatus(supported: supported, formats: formats, message: message)
}

func makeDocumentPick(path: String) -> DocumentPickResponse {
    let url = URL(fileURLWithPath: path)
    let rawExtension = url.pathExtension
    return DocumentPickResponse(
        filePath: path,
        fileName: url.lastPathComponent,
        extension: rawExtension.isEmpty ? "" : ".\(rawExtension.lowercased())"
    )
}

func makeUnsupportedDocumentTypeError(message: String) -> CoreError {
    CoreError.UnsupportedDocumentType(ErrorParts(
        name: "AppError",
        message: message,
        appText: message,
        detail: nil
    ))
}
