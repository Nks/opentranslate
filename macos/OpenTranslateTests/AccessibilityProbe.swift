import AppKit

struct AccessibilityProbe {
    let identifier: String
    let role: String?
    let subrole: String?
    let label: String?
    let depth: Int
    let ancestors: String
    let ancestorIdentifiers: [String]
}

func toolbarControlIssues(
    probes: [AccessibilityProbe],
    identifier: String,
    expectedLabel: String
) -> [String] {
    let buttonRole = NSAccessibility.Role.button.rawValue
    let carriers = probes.filter { probe in probe.identifier == identifier }
    guard !carriers.isEmpty else {
        return ["no element carries identifier \(identifier)"]
    }
    var issues: [String] = []
    let outsideToolbar = carriers.filter { probe in !probe.ancestors.contains("AXToolbar") }
    if !outsideToolbar.isEmpty {
        issues.append("identifier outside toolbar: \(summarizeProbes(outsideToolbar))")
    }
    var rootIndexes: [Int] = []
    for (index, probe) in carriers.enumerated()
    where !probe.ancestorIdentifiers.contains(identifier) {
        rootIndexes.append(index)
    }
    guard rootIndexes.count == 1, let outermostIndex = rootIndexes.first else {
        issues.append(
            "expected one outermost carrier, found \(rootIndexes.count): \(summarizeProbes(carriers))"
        )
        return issues
    }
    let outermost = carriers[outermostIndex]
    if outermost.role != buttonRole {
        issues.append("outermost carrier role is \(outermost.role ?? "nil"), not \(buttonRole)")
    }
    if outermost.label != expectedLabel {
        issues.append(
            "outermost carrier label is \(outermost.label ?? "nil"), expected \(expectedLabel)"
        )
    }
    for (index, probe) in carriers.enumerated()
    where index != outermostIndex && probe.role != buttonRole {
        issues.append("nested carrier role is \(probe.role ?? "nil"), not \(buttonRole)")
    }
    return issues
}

func summarizeProbes(_ probes: [AccessibilityProbe]) -> String {
    probes.map { probe in
        "\(probe.role ?? "nil")|\(probe.label ?? "nil")|\(probe.ancestors)|"
            + probe.ancestorIdentifiers.joined(separator: ",")
    }
    .joined(separator: " ;; ")
}
