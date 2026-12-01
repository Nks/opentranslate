import Foundation
import Observation

struct AppToast: Equatable, Identifiable {
    let id: Int
    let title: String
    let description: String
    let isError: Bool
}

@MainActor
@Observable
final class ToastFeed {
    static let errorTitle = "Error"

    private(set) var toasts: [AppToast] = []
    private(set) var surfacedFailures: [FormattedError] = []
    private(set) var toastID = 0

    func recordFailure(_ failure: FormattedError) {
        surfacedFailures.append(failure)
        appendToast(
            title: Self.errorTitle,
            description: failure.detail,
            isError: true
        )
    }

    func recordNotice(title: String, description: String, isError: Bool) {
        appendToast(title: title, description: description, isError: isError)
    }

    func dismissToast(_ id: Int) {
        toasts.removeAll { toast in toast.id == id }
    }

    private func appendToast(title: String, description: String, isError: Bool) {
        toastID += 1
        let toast = AppToast(
            id: toastID,
            title: title,
            description: description,
            isError: isError
        )
        toasts.append(toast)
        Task { [weak self] in
            try? await Task.sleep(nanoseconds: 5_000_000_000)
            self?.dismissToast(toast.id)
        }
    }
}
