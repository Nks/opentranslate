import Foundation

enum ScenarioGate {
    static let coveredIds: Set<String> = [
        "main-05", "main-13", "main-27",
    ]

    static let unsupportedVerbs: Set<String> = [
        "clipboard-set", "pick-file", "expect-file-exists",
    ]

    static let googleRoutePrefix = "/language/translate/v2"
    static let googleDisplayName = "Google Cloud Translation"
    static let providerComboName = "Translation provider"

    static let googleGapReason = "runner gap: the macOS app has no hermetic fake endpoint for "
        + "Google (the core settings expose a configurable endpoint only for LibreTranslate; "
        + "see rust/scenario-linux gating and rust/research/parity-harness.md open question 3)"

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
        if !coveredIds.contains(scenario.id) {
            return "not yet covered: the macOS round 1 runner covers "
                + "\(coveredIds.sorted().joined(separator: ", ")) from the main group"
        }
        return nil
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
