import Foundation

@MainActor
final class SaveMessageTimer {
    static let defaultClearDelayNanoseconds: UInt64 = 2_000_000_000

    private(set) var clearTask: Task<Void, Never>?
    private let clearDelayNanoseconds: UInt64
    private let sleep: @Sendable (Duration) async throws -> Void

    init(
        clearDelayNanoseconds: UInt64 = SaveMessageTimer.defaultClearDelayNanoseconds,
        sleep: @escaping @Sendable (Duration) async throws -> Void = { duration in
            try await Task.sleep(for: duration)
        }
    ) {
        self.clearDelayNanoseconds = clearDelayNanoseconds
        self.sleep = sleep
    }

    func scheduleClear(
        message: String,
        currentMessage: @escaping () -> String?,
        setMessage: @escaping (String?) -> Void
    ) {
        let delay = Duration.nanoseconds(Int128(clearDelayNanoseconds))
        let sleep = self.sleep
        clearTask?.cancel()
        clearTask = Task { [weak self] in
            do {
                try await sleep(delay)
            } catch {
                return
            }
            guard !Task.isCancelled else {
                return
            }
            guard self != nil, currentMessage() == message else {
                return
            }
            setMessage(nil)
        }
    }
}
