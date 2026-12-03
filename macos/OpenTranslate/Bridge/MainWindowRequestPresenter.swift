import Foundation
import Observation

@MainActor
@Observable
final class MainWindowRequestPresenter {
    private(set) var requestCount = 0

    func requestOpen() {
        requestCount += 1
    }
}
