import Foundation
import XCTest

@MainActor
final class OpenTranslateScenarioTests: XCTestCase {
    private static var loadedLibrary: ScenarioLibrary?
    private static var loadedBinding: BindingFile?
    private static var resultsFileFailure: String?

    override func setUpWithError() throws {
        try ScenarioGuard.assertAllowedToRun()
        continueAfterFailure = false
    }

    override func tearDown() {
        super.tearDown()
        MainActor.assumeIsolated {
            OpenTranslateScenarioTests.preserveResultsFile()
        }
    }

    static func artifacts() throws -> (ScenarioLibrary, BindingFile) {
        if let library = loadedLibrary, let binding = loadedBinding {
            return (library, binding)
        }
        let bundle = Bundle(for: OpenTranslateScenarioTests.self)
        let library = ScenarioLibrary()
        try library.load(bundle: bundle)
        guard let bindingURL = bundle.url(forResource: "macos", withExtension: "json"),
              let bindingData = try? Data(contentsOf: bindingURL) else {
            throw ScenarioLoadError.message("bundled bindings/macos.json missing")
        }
        let binding = try BindingFile.parse(text: bindingData)
        loadedLibrary = library
        loadedBinding = binding
        return (library, binding)
    }

    static func fakeOrigin() -> String? {
        ProcessInfo.processInfo.environment["OPENTRANSLATE_FAKE_ORIGIN"]?
            .trimmingCharacters(in: .whitespacesAndNewlines)
            .nilIfEmpty()
    }

    private static func preserveResultsFile() {
        guard let (library, _) = try? OpenTranslateScenarioTests.artifacts() else {
            return
        }
        OpenTranslateScenarioTests.recordScenariosWithoutOutcomeAsSkipped(library: library)
        do {
            _ = try ResultsReporter.shared.write(library: library)
        } catch {
            OpenTranslateScenarioTests.resultsFileFailure =
                "runner: results file could not be written type=\(type(of: error))"
        }
    }

    private static func recordScenariosWithoutOutcomeAsSkipped(library: ScenarioLibrary) {
        let fakeOrigin = OpenTranslateScenarioTests.fakeOrigin()
        for scenario in library.scenarios
        where ResultsReporter.shared.outcome(for: scenario.id) == nil {
            ResultsReporter.shared.record(
                ScenarioOutcome(
                    status: .skip,
                    step: nil,
                    reason: ScenarioGate.outcomeMissingReason(
                        for: scenario,
                        fakeOrigin: fakeOrigin
                    ),
                    differences: []
                ),
                for: scenario.id
            )
        }
    }

    func runScenario(id: String) async throws {
        let (library, binding) = try OpenTranslateScenarioTests.artifacts()
        guard let scenario = library.scenario(id: id) else {
            throw ScenarioLoadError.message("scenario \(id) not present in bundled scenario files")
        }
        let fakeOrigin = OpenTranslateScenarioTests.fakeOrigin()
        if let reason = ScenarioGate.skipReason(for: scenario, fakeOrigin: fakeOrigin) {
            ResultsReporter.shared.record(
                ScenarioOutcome(status: .skip, step: nil, reason: reason, differences: []),
                for: id
            )
            return
        }
        let scenarioDirectory = FileManager.default.temporaryDirectory
            .appendingPathComponent("opentranslate-scenario-\(id)-\(UUID().uuidString)")
        let driver = AppDriver()
        addTeardownBlock {
            await MainActor.run {
                driver.terminate()
            }
            try? FileManager.default.removeItem(at: scenarioDirectory)
        }
        let fake = fakeOrigin.map { origin in FakeControl(origin: origin) }
        let core = CoreBridge(dataDirectory: scenarioDirectory)
        let engine = ScenarioEngine(
            scenario: scenario,
            binding: binding,
            driver: driver,
            fake: fake,
            core: core,
            scenarioDirectory: scenarioDirectory
        )
        var outcome = ScenarioOutcome(status: .pass, step: nil, reason: nil, differences: [])
        do {
            let differences = try await engine.run()
            outcome = ScenarioOutcome(
                status: .pass,
                step: nil,
                reason: nil,
                differences: differences.map { difference in difference.json }
            )
        } catch let failure as ScenarioExecutionFailure {
            attachFailureEvidence(failure.evidence, scenario: id, step: failure.step)
            outcome = ScenarioOutcome(
                status: failure.gap ? .skip : .fail,
                step: failure.step,
                reason: failure.message,
                differences: []
            )
        } catch {
            attachFailureEvidence(
                driver.captureEvidence(sensitive: engine.sensitiveLiterals),
                scenario: id,
                step: nil
            )
            outcome = ScenarioOutcome(
                status: .fail,
                step: nil,
                reason: "runner: unexpected failure type=\(type(of: error))",
                differences: []
            )
        }
        driver.terminate()
        try? FileManager.default.removeItem(at: scenarioDirectory)
        ResultsReporter.shared.record(outcome, for: id)
    }

    private func attachFailureEvidence(_ evidence: String?, scenario: String, step: Int?) {
        guard let evidence else {
            return
        }
        let attachment = XCTAttachment(string: evidence)
        attachment.name = "macos-scenario-evidence-\(scenario)-step-\(step ?? -1)"
        attachment.lifetime = .keepAlways
        add(attachment)
    }

    func testZzzResultsReport() throws {
        let (library, _) = try OpenTranslateScenarioTests.artifacts()
        OpenTranslateScenarioTests.recordScenariosWithoutOutcomeAsSkipped(library: library)
        let resultsURL = try ResultsReporter.shared.write(library: library)
        let attachment = XCTAttachment(contentsOfFile: resultsURL)
        attachment.name = "macos-scenarios.json"
        attachment.lifetime = .keepAlways
        add(attachment)
        let summary = ResultsReporter.shared.summarizeLine(library: library)
        print("scenario-macos results: \(summary) attached-as=macos-scenarios.json")
        if let failure = OpenTranslateScenarioTests.resultsFileFailure {
            XCTFail(failure)
        }
        for id in ScenarioGate.coveredIds.sorted() {
            let outcome = ResultsReporter.shared.outcome(for: id)
            XCTAssertNotNil(outcome, "covered scenario \(id) never recorded a result")
            if let outcome, outcome.status != .pass {
                XCTFail(
                    "covered scenario \(id) did not pass: status=\(outcome.status.rawValue) "
                        + "reason=\(outcome.reason ?? "none")"
                )
            }
        }
        for scenario in library.scenarios
        where ScenarioGate.group(of: scenario.id) == ScenarioGate.coveredGroup {
            let reason = ScenarioGate.skipReason(
                for: scenario,
                fakeOrigin: OpenTranslateScenarioTests.fakeOrigin()
            )
            if let reason, ScenarioGate.isUncoveredMainGap(reason) {
                XCTFail(
                    "main-group scenario \(scenario.id) is neither covered nor skippable: "
                        + reason
                )
            }
        }
    }
}

extension String {
    fileprivate func nilIfEmpty() -> String? {
        isEmpty ? nil : self
    }
}
