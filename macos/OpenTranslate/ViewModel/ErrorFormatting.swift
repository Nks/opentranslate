import Foundation

extension CoreError {
    var message: String {
        switch self {
        case let .NetworkUnavailable(message),
             let .EndpointUnreachable(message),
             let .TlsError(message),
             let .AuthenticationFailure(message),
             let .UnsupportedLanguage(message),
             let .UnsupportedDocumentType(message),
             let .QuotaExceeded(message),
             let .RateLimited(message),
             let .InvalidProviderResponse(message),
             let .InternalAppError(message),
             let .SettingsReadOnly(message):
            return message
        }
    }
}

func coreError(of error: Error) -> CoreError {
    if let coreError = error as? CoreError {
        return coreError
    }
    return CoreError.InternalAppError(message: String(describing: error))
}

func errorMessage(of error: Error) -> String {
    coreError(of: error).message
}

func formattedError(_ error: Error) -> FormattedError {
    formatError(error: coreError(of: error))
}
