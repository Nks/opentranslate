import Foundation
import XCTest

final class ParkedAdds: @unchecked Sendable {
    private let lock = NSLock()
    private var continuations:
        [CheckedContinuation<Result<HistoryEntry?, CoreError>, Never>] = []

    func park() async -> Result<HistoryEntry?, CoreError> {
        await withCheckedContinuation {
            (continuation: CheckedContinuation<Result<HistoryEntry?, CoreError>, Never>) in
            lock.lock()
            continuations.append(continuation)
            lock.unlock()
        }
    }

    var parkedContinuations: Int {
        lock.lock()
        let parkedCount = continuations.count
        lock.unlock()
        return parkedCount
    }

    func releaseAll() {
        lock.lock()
        let pending = continuations
        continuations = []
        lock.unlock()
        for continuation in pending {
            continuation.resume(returning: .success(nil))
        }
    }
}

@MainActor
func waitUntil(
    _ description: String,
    pollNanoseconds: UInt64 = 2_000_000,
    timeoutNanoseconds: UInt64 = 10_000_000_000,
    condition: @MainActor () -> Bool
) async {
    var waitedNanoseconds: UInt64 = 0
    while !condition() {
        if waitedNanoseconds >= timeoutNanoseconds {
            break
        }
        try? await Task.sleep(nanoseconds: pollNanoseconds)
        waitedNanoseconds += pollNanoseconds
    }
    XCTAssertTrue(condition(), "condition not reached within bound: \(description)")
}

