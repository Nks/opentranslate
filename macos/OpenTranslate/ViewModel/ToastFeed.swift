import Foundation
import Observation

struct AppToast: Equatable, Identifiable {
    let id: Int
    let title: String
    let description: String
}

@MainActor
@Observable
final class ToastFeed {
    private(set) var toasts: [AppToast] = []
    private(set) var surfacedFailures: [FormattedError] = []
    private(set) var toastID = 0

    func recordFailure(_ failure: FormattedError) {
        surfacedFailures.append(failure)
        toastID += 1
        let toast = AppToast(
            id: toastID,
            title: "Error",
            description: failure.detail
        )
        toasts.append(toast)
        Task { [weak self] in
            try? await Task.sleep(nanoseconds: 5_000_000_000)
            self?.dismissToast(toast.id)
        }
    }

    func dismissToast(_ id: Int) {
        toasts.removeAll { toast in toast.id == id }
    }
}
