import Foundation

extension CoreError {
    var errorParts: ErrorParts {
        switch self {
        case let .NetworkUnavailable(parts),
             let .EndpointUnreachable(parts),
             let .TlsError(parts),
             let .AuthenticationFailure(parts),
             let .UnsupportedLanguage(parts),
             let .UnsupportedDocumentType(parts),
             let .QuotaExceeded(parts),
             let .RateLimited(parts),
             let .InvalidProviderResponse(parts),
             let .InternalAppError(parts),
             let .Unknown(parts):
            return parts
        }
    }
}

func formattedError(_ error: Error) -> FormattedError {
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

func errorParts(of error: Error) -> ErrorParts {
    if let coreError = error as? CoreError {
        return coreError.errorParts
    }
    let text = String(describing: error)
    return ErrorParts(name: "Error", message: text, appText: "", detail: text)
}
