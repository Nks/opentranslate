import Foundation

@MainActor
final class MainWindowCloseGate {
    var coordinator: MainWindowCloseCoordinator?

    func decideClose() -> Bool {
        coordinator?.decideClose() ?? true
    }

    func markQuitting() {
        coordinator?.markQuitting()
    }
}
