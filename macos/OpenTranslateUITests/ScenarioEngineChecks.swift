import Foundation

@MainActor
extension ScenarioEngine {
    func expectText(_ step: ScenarioStep) throws {
        guard let text = step.string("text") else {
            throw ScenarioFailure.appFinding("expect-text: missing text")
        }
        let expected = bound(text)
        if step.fields["target"]?.object == nil {
            let found = driver.waitUntil(RunTimeBudgets.step) {
                self.driver.anyTextContains(expected)
            }
            if !found {
                throw ScenarioFailure.appFinding(
                    "expect-text nowhere visible expected-length=\(expected.count)"
                )
            }
            return
        }
        let target = try target(of: step)
        let found = driver.waitUntil(RunTimeBudgets.step) {
            self.driver.elementTextMatches(target: target, expected: expected, exact: false)
        }
        if !found {
            throw ScenarioFailure.appFinding(
                "expect-text target \"\(target.name)\" missing expected-length=\(expected.count)"
            )
        }
    }

    func expectValue(_ step: ScenarioStep) throws {
        guard let value = step.string("value") else {
            throw ScenarioFailure.appFinding("expect-value: missing value")
        }
        let expected = bound(value)
        let target = try target(of: step)
        let found = driver.waitUntil(RunTimeBudgets.step) {
            self.driver.elementTextMatches(target: target, expected: expected, exact: true)
        }
        if !found {
            let element = driver.resolve(target)
            let reads = driver.texts(of: element).map { text in text.count }
            let valueLength = driver.value(of: element)?.count ?? -1
            throw ScenarioFailure.appFinding(
                "expect-value target \"\(target.name)\" expected-length=\(expected.count) "
                    + "matches=false value-length=\(valueLength) read-lengths=\(reads)"
            )
        }
    }

    func expectEnabled(_ step: ScenarioStep) throws {
        guard let enabled = step.boolean("enabled") else {
            throw ScenarioFailure.appFinding("expect-enabled: missing enabled")
        }
        let target = try target(of: step)
        let element = driver.resolve(target)
        let reached = driver.waitUntil(RunTimeBudgets.step) {
            element.exists && element.isEnabled == enabled
        }
        if !reached {
            let existsRead = element.exists
            let enabledRead = existsRead ? element.isEnabled : false
            throw ScenarioFailure.appFinding(
                "expect-enabled target \"\(target.name)\" expected-enabled=\(enabled) "
                    + "exists=\(existsRead) actual-enabled=\(enabledRead)"
            )
        }
        let reason = step.string("reason") ?? ""
        guard !enabled, !reason.isEmpty else {
            return
        }
        let expectedReason = bound(reason)
        let shown = driver.anyTextContains(expectedReason)
        if !shown {
            throw ScenarioFailure.appFinding(
                "expect-enabled reason not shown for \"\(target.name)\" "
                    + "reason-length=\(expectedReason.count)"
            )
        }
    }

    func expectAbsent(_ step: ScenarioStep) throws {
        let target = try target(of: step)
        let absent = driver.waitUntil(RunTimeBudgets.step) {
            !self.driver.elementExists(target)
        }
        if !absent {
            throw ScenarioFailure.appFinding("expect-absent still present \"\(target.name)\"")
        }
    }

    func expectHistoryRows(_ step: ScenarioStep) async throws {
        guard let count = step.integer("count"), let core else {
            throw ScenarioFailure.gap(
                "runner gap: expect-history-rows needs the in-memory vault core"
            )
        }
        let deadline = Date().addingTimeInterval(RunTimeBudgets.step)
        var last = -1
        while Date() < deadline {
            last = (try? await core.historyRowCount()) ?? -1
            if last == count {
                return
            }
            try await Task.sleep(nanoseconds: UInt64(RunTimeBudgets.pollInterval * 1_000_000_000))
        }
        throw ScenarioFailure.appFinding("expect-history-rows expected=\(count) actual=\(last)")
    }

    func runDifferenceCheck(_ difference: RecordedDifference, step: ScenarioStep) throws {
        switch difference.check {
        case .description(let target, let description):
            let expected = bound(description)
            let boundTarget = bound(target)
            let found = driver.waitUntil(RunTimeBudgets.step) {
                self.driver.elementTextMatches(target: boundTarget, expected: expected, exact: false)
            }
            guard found else {
                throw ScenarioFailure.appFinding(
                    "recorded difference \(difference.map) check missing "
                        + "text-length=\(expected.count)"
                )
            }
        case .savedSetting(let key, let value):
            let expected = bound(value)
            let found = driver.waitUntil(RunTimeBudgets.step) {
                self.driver.savedSetting(key: key) == expected
            }
            guard found else {
                let actual = driver.savedSetting(key: key)
                throw ScenarioFailure.appFinding(
                    "recorded difference \(difference.map) saved setting \(key) "
                        + "expected-length=\(expected.count) actual-length=\(actual?.count ?? -1)"
                )
            }
        }
        applied.append(
            AppliedDifference(scenario: scenario.id, step: step.index, map: difference.map)
        )
    }
}
