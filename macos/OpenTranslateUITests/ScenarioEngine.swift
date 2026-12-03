import Foundation
import XCTest

struct AppliedDifference {
    let scenario: String
    let step: Int
    let map: String

    var json: JSONValue {
        .object([
            "scenario": .string(scenario),
            "step": .int(step),
            "map": .string(map),
        ])
    }
}

struct ScenarioExecutionFailure: Error {
    let step: Int
    let gap: Bool
    let message: String
    var evidence: String?
}

@MainActor
final class ScenarioEngine {
    let scenario: Scenario
    let binding: BindingFile
    let driver: AppDriver
    let fake: FakeControl?
    let core: CoreBridge?
    let scenarioDirectory: URL
    var applied: [AppliedDifference] = []
    private(set) var sensitiveLiterals: Set<String>

    init(
        scenario: Scenario,
        binding: BindingFile,
        driver: AppDriver,
        fake: FakeControl?,
        core: CoreBridge?,
        scenarioDirectory: URL
    ) {
        self.scenario = scenario
        self.binding = binding
        self.driver = driver
        self.fake = fake
        self.core = core
        self.scenarioDirectory = scenarioDirectory
        self.sensitiveLiterals = Set(Self.stringLeaves(of: scenario.routes))
    }

    func run() async throws -> [AppliedDifference] {
        for step in scenario.steps {
            do {
                try await runStep(step)
            } catch let failure as ScenarioFailure {
                let prefix = "\(scenario.id) step \(step.index) (\(step.verb)): "
                switch failure {
                case .gap(let reason):
                    throw ScenarioExecutionFailure(
                        step: step.index,
                        gap: true,
                        message: prefix + reason,
                        evidence: driver.captureEvidence(sensitive: sensitiveLiterals)
                    )
                case .appFinding(let reason):
                    throw ScenarioExecutionFailure(
                        step: step.index,
                        gap: false,
                        message: prefix + reason,
                        evidence: driver.captureEvidence(sensitive: sensitiveLiterals)
                    )
                }
            }
        }
        return applied
    }

    func bound(_ target: StepTarget) -> StepTarget {
        binding.resolveTarget(target)
    }

    func bound(_ text: String) -> String {
        let resolved = binding.boundText(text, fakeOrigin: fake?.origin ?? "")
        if !resolved.contains("://") {
            sensitiveLiterals.insert(resolved)
        }
        return resolved
    }

    static func stringLeaves(of values: [JSONValue]) -> [String] {
        var leaves: [String] = []
        func walk(_ value: JSONValue) {
            switch value {
            case .string(let text):
                leaves.append(text)
            case .array(let entries):
                entries.forEach(walk)
            case .object(let record):
                record.values.forEach(walk)
            default:
                break
            }
        }
        values.forEach(walk)
        return leaves
    }

    func target(of step: ScenarioStep, key: String = "target") throws -> StepTarget {
        guard let raw = step.target(key) else {
            throw ScenarioFailure.appFinding("\(step.verb): missing \"\(key)\" target")
        }
        return bound(raw)
    }

    private func runStep(_ step: ScenarioStep) async throws {
        if let difference = binding.difference(scenario: scenario.id, step: step.index) {
            try runDifferenceCheck(difference, step: step)
            return
        }
        switch step.verb {
        case "launch":
            try await launch(fresh: step.boolean("fresh") ?? false)
        case "restart":
            driver.terminate()
            try driver.launch()
        case "configure-provider":
            guard let payload = step.fields["payload"]?.object else {
                throw ScenarioFailure.appFinding("configure-provider: payload must be an object")
            }
            guard let core else {
                throw missingCore()
            }
            try await core.applyProviderPatch(
                payload: .object(payload),
                fakeOrigin: fake?.origin ?? ""
            )
        case "switch-provider":
            guard let id = step.string("id") else {
                throw ScenarioFailure.appFinding("switch-provider: missing id")
            }
            let display = Self.providerDisplayName(id)
            let target = StepTarget(role: "popup", name: "Translation provider")
            try driver.selectOption(target: bound(target), option: bound(display))
        case "type":
            guard let into = step.target("into"), let text = step.string("text") else {
                throw ScenarioFailure.appFinding("type: missing into or text")
            }
            try driver.typeText(into: bound(into), text: bound(text))
        case "press":
            try driver.press(target(of: step))
        case "press-key":
            guard let key = step.string("key") else {
                throw ScenarioFailure.appFinding("press-key: missing key")
            }
            let modifiers = step.fields["modifiers"]?.array?.compactMap { entry in entry.string } ?? []
            try driver.pressKey(key: key, modifiers: modifiers)
        case "select":
            guard let option = step.string("option") else {
                throw ScenarioFailure.appFinding("select: missing option")
            }
            try driver.selectOption(target: target(of: step), option: bound(option))
        case "wait-for":
            try waitFor(step)
        case "expect-text":
            try expectText(step)
        case "expect-value":
            try expectValue(step)
        case "expect-enabled":
            try expectEnabled(step)
        case "expect-absent":
            try expectAbsent(step)
        case "expect-history-rows":
            try await expectHistoryRows(step)
        default:
            throw ScenarioFailure.gap("runner gap: verb \"\(step.verb)\" is not supported")
        }
    }

    private func missingCore() -> ScenarioFailure {
        ScenarioFailure.gap("runner gap: no in-memory vault core compiled into this build")
    }

    static func providerDisplayName(_ id: String) -> String {
        switch id {
        case "libretranslate":
            return "LibreTranslate"
        case "google":
            return "Google Cloud Translation"
        default:
            return id
        }
    }

    private func launch(fresh: Bool) async throws {
        try ScenarioGuard.assertNoInstanceAlreadyRunning()
        try driver.useDataDirectory(scenarioDirectory, recreate: fresh)
        if let fake {
            try await fake.reset()
            try await fake.applyRoutes(scenario.routes)
        }
        try driver.launch()
        if !scenario.routes.isEmpty, let fake, let core {
            try await core.applyEndpoint(origin: fake.origin)
        }
    }

    private func waitFor(_ step: ScenarioStep) throws {
        if let text = step.string("text") {
            let expected = bound(text)
            let reached = driver.waitUntil(RunTimeBudgets.step) {
                self.driver.anyTextContains(expected)
            }
            if !reached {
                throw ScenarioFailure.appFinding(
                    "wait-for text not visible expected-length=\(expected.count)"
                )
            }
            return
        }
        let target = try target(of: step, key: "target")
        let reached = driver.waitUntil(RunTimeBudgets.step) {
            self.elementVisible(target)
        }
        if !reached {
            throw ScenarioFailure.appFinding(
                "wait-for target not visible \"\(target.name)\" name-length=\(target.name.count)"
            )
        }
    }

    private func elementVisible(_ target: StepTarget) -> Bool {
        if target.role == "option" || target.role == "menu item" {
            return driver.firstVisible(driver.optionQuery(option: target.name)) != nil
        }
        return driver.elementIsVisible(target)
    }

}
