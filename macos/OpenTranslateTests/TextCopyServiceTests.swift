import Foundation
import Synchronization
import SwiftUI
import XCTest

final class RecordingTextCopier: TextCopying, Sendable {
    private let recorded = Mutex<[String]>([])

    func copyText(_ text: String) {
        recorded.withLock { entries in
            entries.append(text)
        }
    }

    var copiedTexts: [String] {
        recorded.withLock { entries in
            entries
        }
    }
}

final class RecordingCopySleep: Sendable {
    private let durations = Mutex<[Duration]>([])

    func sleep(_ duration: Duration) {
        durations.withLock { entries in
            entries.append(duration)
        }
    }

    var recordedDurations: [Duration] {
        durations.withLock { entries in
            entries
        }
    }
}

final class GatedCopySleep: @unchecked Sendable {
    private let lock = NSLock()
    private var continuations: [CheckedContinuation<Void, Never>] = []

    private var cancelReleasesStorage = 0

    func sleep(_ duration: Duration) async throws {
        try Task.checkCancellation()
        await withTaskCancellationHandler {
            await withCheckedContinuation {
                (continuation: CheckedContinuation<Void, Never>) in
                lock.lock()
                continuations.append(continuation)
                lock.unlock()
            }
        } onCancel: {
            lock.lock()
            let cancelled = continuations.popLast()
            cancelReleasesStorage += 1
            lock.unlock()
            cancelled?.resume()
        }
    }

    var pendingSleeps: Int {
        lock.lock()
        let count = continuations.count
        lock.unlock()
        return count
    }

    var cancelReleases: Int {
        lock.lock()
        let count = cancelReleasesStorage
        lock.unlock()
        return count
    }

    func releaseAll() {
        lock.lock()
        let pending = continuations
        continuations.removeAll()
        lock.unlock()
        for continuation in pending {
            continuation.resume()
        }
    }
}

@MainActor
final class TextCopyServiceTests: XCTestCase {
    func testPressCopiesTextOnceThenResetsCopied() async {
        let copier = RecordingTextCopier()
        let sleeper = RecordingCopySleep()
        let model = TextCopyModel()
        model.copyText("HTTP 429 detail", using: copier) { duration in
            sleeper.sleep(duration)
        }
        XCTAssertEqual(copier.copiedTexts, ["HTTP 429 detail"])
        XCTAssertTrue(model.copied)
        await model.resetTask?.value
        XCTAssertFalse(model.copied)
        XCTAssertEqual(sleeper.recordedDurations, [.seconds(2)])
    }

    func testSecondPressWhileCopiedRestartsTheReset() async {
        let copier = RecordingTextCopier()
        let sleeper = GatedCopySleep()
        let model = TextCopyModel()
        model.copyText("first", using: copier) { duration in
            try await sleeper.sleep(duration)
        }
        XCTAssertTrue(model.copied)
        await waitUntil("the first reset task parked at the sleep") {
            sleeper.pendingSleeps == 1
        }
        guard let firstResetTask = model.resetTask else {
            XCTFail("the first press must expose a reset task")
            return
        }
        model.copyText("second", using: copier) { duration in
            try await sleeper.sleep(duration)
        }
        XCTAssertTrue(firstResetTask.isCancelled)
        XCTAssertTrue(model.copied)
        await waitUntil("the cancelled first task left the park") {
            sleeper.cancelReleases == 1
        }
        XCTAssertTrue(model.copied)
        await waitUntil("the second reset task parked at the sleep") {
            sleeper.pendingSleeps == 1
        }
        XCTAssertTrue(model.copied)
        XCTAssertNotNil(model.resetTask)
        sleeper.releaseAll()
        await waitUntil("the second reset task cleared the copied state") { !model.copied }
        XCTAssertEqual(copier.copiedTexts, ["first", "second"])
    }

    func testEnvironmentDefaultsToPasteboardCopier() {
        XCTAssertTrue(EnvironmentValues().textCopying is PasteboardTextCopier)
    }
}
