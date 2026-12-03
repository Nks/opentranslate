import Foundation

enum ScenarioGate {
    static let coveredGroup = "main"

    static let coveredMainIds: Set<String> = [
        "main-01", "main-02", "main-03", "main-05", "main-06", "main-07",
        "main-08", "main-09", "main-10", "main-11", "main-12", "main-13",
        "main-14", "main-27", "main-28", "main-29", "main-30",
    ]

    static let coveredIds: Set<String> = coveredMainIds

    static let unsupportedVerbs: Set<String> = [
        "clipboard-set", "pick-file", "expect-file-exists",
    ]

    static let googleRoutePrefix = "/language/translate/v2"
    static let googleDisplayName = "Google Cloud Translation"
    static let providerComboName = "Translation provider"

    static let googleGapReason = "runner gap: the macOS app has no hermetic fake endpoint for "
        + "Google (the core settings expose a configurable endpoint only for LibreTranslate; "
        + "see rust/scenario-linux gating and rust/research/parity-harness.md open question 3)"

    static func group(of scenarioId: String) -> String {
        String(scenarioId.prefix { character in character.isLetter })
    }

    static func skipReason(for scenario: Scenario, fakeOrigin: String?) -> String? {
        if scenario.tags.contains("env-dependent") {
            if let tag = scenario.tags.first(where: { tag in tag.hasPrefix("env-reason:") }) {
                return String(tag.dropFirst("env-reason:".count))
            }
            return "env-dependent"
        }
        if usesGoogle(scenario) {
            return googleGapReason
        }
        if let verb = firstUnsupportedVerb(scenario) {
            return "runner gap: the macOS scenario runner does not support the verb \"\(verb)\" yet"
        }
        if !scenario.routes.isEmpty, fakeOrigin == nil {
            return "runner gap: no fake provider origin in the test environment"
        }
        let scenarioGroup = group(of: scenario.id)
        if scenarioGroup == coveredGroup {
            if coveredMainIds.contains(scenario.id) {
                return nil
            }
            return uncoveredMainGapPrefix
                + "\(scenario.id) is neither covered nor skippable; "
                + "add it to the covered list or skip it with a quotable reason"
        }
        return "not yet covered: the macOS scenario runner covers the \(coveredGroup) group; "
            + "\(scenario.id) is in the \(scenarioGroup) group"
    }

    static let uncoveredMainGapPrefix = "runner gap: main scenario "

    static func isUncoveredMainGap(_ reason: String) -> Bool {
        reason.hasPrefix(uncoveredMainGapPrefix) && reason.contains("neither covered nor skippable")
    }

    static let abortedOutcomePrefix = "runner: covered scenario "

    static func outcomeMissingReason(for scenario: Scenario, fakeOrigin: String?) -> String {
        if coveredIds.contains(scenario.id) {
            return abortedOutcomePrefix + "\(scenario.id) did not record an outcome "
                + "(the test aborted before completion)"
        }
        if let reason = skipReason(for: scenario, fakeOrigin: fakeOrigin) {
            return reason
        }
        return "not yet covered: the scenario runner did not execute it"
    }

    static func usesGoogle(_ scenario: Scenario) -> Bool {
        if scenario.routes.contains(where: { route in
            route.object?["match"]?.string?.contains(googleRoutePrefix) ?? false
        }) {
            return true
        }
        return scenario.steps.contains { step in touchesGoogle(step) }
    }

    static func firstUnsupportedVerb(_ scenario: Scenario) -> String? {
        scenario.steps.first { step in unsupportedVerbs.contains(step.verb) }?.verb
    }

    private static func touchesGoogle(_ step: ScenarioStep) -> Bool {
        switch step.verb {
        case "configure-provider":
            guard let payload = step.fields["payload"]?.object,
                  let google = payload["providers"]?.object?["google"]?.object else {
                return false
            }
            return google["enabled"]?.bool == true
        case "switch-provider":
            return step.string("id") == "google"
        case "select":
            return step.target("target")?.name == providerComboName
                && step.string("option") == googleDisplayName
        default:
            return false
        }
    }
}
