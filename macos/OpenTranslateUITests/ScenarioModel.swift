import Foundation

struct StepTarget: Hashable {
    let role: String
    let name: String
}

struct ScenarioStep {
    let verb: String
    let index: Int
    let fields: [String: JSONValue]

    func string(_ key: String) -> String? {
        fields[key]?.string
    }

    func boolean(_ key: String) -> Bool? {
        fields[key]?.bool
    }

    func integer(_ key: String) -> Int? {
        fields[key]?.number.map { value in Int(value) }
    }

    func target(_ key: String) -> StepTarget? {
        guard let record = fields[key]?.object else {
            return nil
        }
        guard let role = record["role"]?.string, let name = record["name"]?.string else {
            return nil
        }
        return StepTarget(role: role, name: name)
    }
}

struct Scenario {
    let id: String
    let title: String
    let tags: [String]
    let routes: [JSONValue]
    let steps: [ScenarioStep]
}

enum ScenarioLoadError: Error, CustomStringConvertible {
    case message(String)

    var description: String {
        switch self {
        case .message(let text):
            return "scenario load: \(text)"
        }
    }
}

final class ScenarioLibrary {
    static let scenarioFileNames: [String] = [
        "main", "settings", "history", "window", "documents", "quick-translate",
    ]

    static let stepFields: [String: Set<String>] = [
        "launch": ["do", "fresh"],
        "restart": ["do"],
        "configure-provider": ["do", "payload"],
        "switch-provider": ["do", "id"],
        "type": ["do", "into", "text"],
        "press": ["do", "target"],
        "press-key": ["do", "key", "modifiers"],
        "select": ["do", "target", "option"],
        "clipboard-set": ["do", "text"],
        "pick-file": ["do", "fixture"],
        "wait-for": ["do", "target", "text"],
        "expect-text": ["do", "target", "text"],
        "expect-value": ["do", "target", "value"],
        "expect-enabled": ["do", "target", "enabled", "reason"],
        "expect-absent": ["do", "target"],
        "expect-history-rows": ["do", "count"],
        "expect-file-exists": ["do", "name"],
    ]

    private(set) var scenarios: [Scenario] = []

    func scenario(id: String) -> Scenario? {
        scenarios.first { entry in entry.id == id }
    }

    func load(bundle: Bundle) throws {
        scenarios = []
        for name in ScenarioLibrary.scenarioFileNames {
            guard let url = bundle.url(forResource: name, withExtension: "json") else {
                throw ScenarioLoadError.message("missing bundled scenario file \(name).json")
            }
            let data = try Data(contentsOf: url)
            scenarios.append(contentsOf: try ScenarioLibrary.parse(text: data, source: name))
        }
    }

    static func parse(text data: Data, source: String) throws -> [Scenario] {
        let parsed = try JSONValue.load(data: data)
        guard let entries = parsed.array else {
            throw ScenarioLoadError.message("\(source) must be an array of scenarios")
        }
        return try entries.enumerated().map { position, entry in
            try parseScenario(entry, where: "\(source)[\(position)]")
        }
    }

    private static func parseScenario(_ entry: JSONValue, where where_: String) throws -> Scenario {
        guard let record = entry.object else {
            throw ScenarioLoadError.message("\(where_) must be an object")
        }
        let allowed = Set(["id", "title", "spec", "sources", "tags", "fake_provider", "steps"])
        for key in record.keys where !allowed.contains(key) {
            throw ScenarioLoadError.message("\(where_): unknown field \"\(key)\"")
        }
        guard let id = record["id"]?.string,
              let title = record["title"]?.string,
              record["spec"]?.string != nil,
              let tags = record["tags"]?.array,
              let stepsValue = record["steps"]?.array else {
            throw ScenarioLoadError.message("\(where_): missing a required field")
        }
        var routes: [JSONValue] = []
        if let fakeProvider = record["fake_provider"]?.object {
            guard let routeEntries = fakeProvider["routes"]?.array else {
                throw ScenarioLoadError.message("\(where_).fake_provider.routes must be an array")
            }
            routes = routeEntries
        }
        guard !stepsValue.isEmpty else {
            throw ScenarioLoadError.message("\(where_).steps must be a non-empty array")
        }
        let steps = try stepsValue.enumerated().map { position, step in
            try parseStep(step, index: position, where: where_)
        }
        return Scenario(
            id: id,
            title: title,
            tags: tags.compactMap { tag in tag.string },
            routes: routes,
            steps: steps
        )
    }

    private static func parseStep(
        _ step: JSONValue,
        index: Int,
        where where_: String
    ) throws -> ScenarioStep {
        guard let record = step.object, let verb = record["do"]?.string else {
            throw ScenarioLoadError.message("\(where_): step \(index) must be an object with do")
        }
        guard let allowed = ScenarioLibrary.stepFields[verb] else {
            throw ScenarioLoadError.message("\(where_): step \(index): unknown verb \"\(verb)\"")
        }
        for key in record.keys where !allowed.contains(key) {
            throw ScenarioLoadError.message("\(where_): step \(index): unknown field \"\(key)\"")
        }
        return ScenarioStep(
            verb: verb,
            index: index,
            fields: record
        )
    }
}
