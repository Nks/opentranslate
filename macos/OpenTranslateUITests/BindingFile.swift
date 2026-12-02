import Foundation

struct RecordedDifference {
    let scenario: String
    let step: Int
    let map: String
    let check: DifferenceCheck
}

enum DifferenceCheck {
    case description(target: StepTarget, description: String)
    case savedSetting(key: String, value: String)
}

struct BindingFile {
    static let fakeOriginToken = "<fake>"

    private(set) var targets: [String: StepTarget] = [:]
    private(set) var texts: [String: String] = [:]
    private(set) var differences: [RecordedDifference] = []

    static func parse(text: Data) throws -> BindingFile {
        let parsed = try JSONValue.load(data: text)
        guard let record = parsed.object else {
            throw ScenarioLoadError.message("binding: root must be an object")
        }
        for key in record.keys where !["targets", "texts", "differences"].contains(key) {
            throw ScenarioLoadError.message("binding: unknown section \"\(key)\"")
        }
        var binding = BindingFile()
        if let targetRecord = record["targets"]?.object {
            for (key, entry) in targetRecord {
                guard let pair = entry.object,
                      let role = pair["role"]?.string,
                      let name = pair["name"]?.string else {
                    throw ScenarioLoadError.message("binding: targets.\(key) needs string role and name")
                }
                binding.targets[key] = StepTarget(role: role, name: name)
            }
        }
        if let textRecord = record["texts"]?.object {
            for (key, entry) in textRecord {
                guard let value = entry.string else {
                    throw ScenarioLoadError.message("binding: texts.\(key) must be a string")
                }
                binding.texts[key] = value
            }
        }
        if let entries = record["differences"]?.array {
            binding.differences = try entries.enumerated().map { position, entry in
                try parseDifference(entry, index: position)
            }
        }
        return binding
    }

    private static func parseDifference(_ entry: JSONValue, index: Int) throws -> RecordedDifference {
        let where_ = "binding: differences[\(index)]"
        guard let record = entry.object else {
            throw ScenarioLoadError.message("\(where_) must be an object")
        }
        let allowed = Set(["scenario", "step", "map", "check"])
        for key in record.keys where !allowed.contains(key) {
            throw ScenarioLoadError.message("\(where_): unknown field \"\(key)\"")
        }
        guard let scenario = record["scenario"]?.string,
              let step = record["step"]?.number,
              let map = record["map"]?.string,
              let checkRecord = record["check"]?.object else {
            throw ScenarioLoadError.message("\(where_): scenario, step, map and check are required")
        }
        let check: DifferenceCheck
        if checkRecord["settings-key"]?.string != nil || checkRecord["value"]?.string != nil {
            guard let key = checkRecord["settings-key"]?.string,
                  let value = checkRecord["value"]?.string else {
                throw ScenarioLoadError.message("\(where_).check needs settings-key and value")
            }
            check = .savedSetting(key: key, value: value)
        } else {
            guard let role = checkRecord["role"]?.string,
                  let name = checkRecord["name"]?.string,
                  let description = checkRecord["description"]?.string else {
                throw ScenarioLoadError.message("\(where_).check needs role, name and description")
            }
            check = .description(target: StepTarget(role: role, name: name), description: description)
        }
        return RecordedDifference(
            scenario: scenario,
            step: Int(step),
            map: map,
            check: check
        )
    }

    func difference(scenario: String, step: Int) -> RecordedDifference? {
        differences.first { entry in entry.scenario == scenario && entry.step == step }
    }

    func resolveTarget(_ target: StepTarget) -> StepTarget {
        targets["\(target.role)|\(target.name)"] ?? target
    }

    func resolveText(_ text: String) -> String {
        texts[text] ?? text
    }

    func withFakeOrigin(_ text: String, fakeOrigin: String) -> String {
        text.replacingOccurrences(of: Self.fakeOriginToken, with: fakeOrigin)
    }

    func boundText(_ text: String, fakeOrigin: String) -> String {
        withFakeOrigin(resolveText(text), fakeOrigin: fakeOrigin)
    }

    func rewriteProviderPayload(
        _ payload: JSONValue,
        fakeOrigin: String
    ) -> JSONValue {
        let patchedText = withFakeOrigin(payload.jsonText, fakeOrigin: fakeOrigin)
        guard let patchedData = patchedText.data(using: .utf8),
              var patched = (try? JSONValue.load(data: patchedData)).flatMap({ value in value.object }),
              var providers = patched["providers"]?.object else {
            return payload
        }
        if var libre = providers["libretranslate"]?.object {
            libre["endpoint"] = .string(fakeOrigin)
            providers["libretranslate"] = .object(libre)
        }
        patched["providers"] = .object(providers)
        return .object(patched)
    }
}
