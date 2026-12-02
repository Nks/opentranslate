import Foundation

enum ScenarioStatus: String {
    case pass
    case fail
    case skip
}

struct ScenarioOutcome {
    let status: ScenarioStatus
    let step: Int?
    let reason: String?
    let differences: [JSONValue]
}

@MainActor
final class ResultsReporter {
    static let shared = ResultsReporter()

    private(set) var outcomes: [String: ScenarioOutcome] = [:]

    private init() {}

    func record(_ outcome: ScenarioOutcome, for scenarioId: String) {
        outcomes[scenarioId] = outcome
    }

    func outcome(for scenarioId: String) -> ScenarioOutcome? {
        outcomes[scenarioId]
    }

    func resultEntries(library: ScenarioLibrary) -> [JSONValue] {
        library.scenarios.map { scenario in
            let outcome = outcomes[scenario.id] ?? ScenarioOutcome(
                status: .fail,
                step: nil,
                reason: "runner: result not recorded",
                differences: []
            )
            return .object([
                "scenario": .string(scenario.id),
                "app": .string("macos"),
                "covered": .bool(ScenarioGate.coveredIds.contains(scenario.id)),
                "status": .string(outcome.status.rawValue),
                "step": outcome.step.map(JSONValue.int) ?? .null,
                "reason": outcome.reason.map(JSONValue.string) ?? .null,
                "differences": .array(outcome.differences),
            ])
        }
    }

    static var resultsURL: URL {
        if let configured = ProcessInfo.processInfo.environment["OPENTRANSLATE_SCENARIO_RESULTS"],
           !configured.isEmpty {
            return URL(fileURLWithPath: configured)
        }
        let runId = timestampRunId()
        return FileManager.default.temporaryDirectory
            .appendingPathComponent("opentranslate-scenario-results-\(runId).json")
    }

    static func timestampRunId() -> String {
        let formatter = DateFormatter()
        formatter.dateFormat = "yyyy-MM-dd'T'HH-mm-ss"
        formatter.timeZone = TimeZone(identifier: "UTC")
        return formatter.string(from: Date())
    }

    func write(library: ScenarioLibrary) throws -> URL {
        let entries = resultEntries(library: library)
        let text = JSONValue.pretty(.array(entries))
        let configuredURL = Self.resultsURL
        if writeIfAllowed(text: text, to: configuredURL) {
            return configuredURL
        }
        let fallbackURL = FileManager.default.temporaryDirectory
            .appendingPathComponent("macos-scenarios.json")
        try text.write(to: fallbackURL, atomically: true, encoding: .utf8)
        return fallbackURL
    }

    private func writeIfAllowed(text: String, to url: URL) -> Bool {
        do {
            try FileManager.default.createDirectory(
                at: url.deletingLastPathComponent(),
                withIntermediateDirectories: true
            )
            try text.write(to: url, atomically: true, encoding: .utf8)
            return true
        } catch {
            return false
        }
    }

    func summarizeLine(library: ScenarioLibrary) -> String {
        summarize(resultEntries(library: library))
    }

    private func summarize(_ entries: [JSONValue]) -> String {
        var pass = 0
        var fail = 0
        var skip = 0
        for entry in entries {
            switch entry.object?["status"]?.string {
            case "pass":
                pass += 1
            case "fail":
                fail += 1
            default:
                skip += 1
            }
        }
        return "scenarios=\(entries.count) pass=\(pass) fail=\(fail) skip=\(skip)"
    }
}
