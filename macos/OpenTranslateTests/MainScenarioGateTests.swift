import XCTest

final class MainScenarioGateTests: XCTestCase {
    private static let expectedCoveredCount = 17
    private static let expectedGoogleSkipCount = 13

    private func repositoryMainScenarios() throws -> [Scenario] {
        let repositoryRoot = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent()
            .deletingLastPathComponent()
            .deletingLastPathComponent()
        let mainURL = repositoryRoot.appendingPathComponent("tests/parity/scenarios/main.json")
        let data = try Data(contentsOf: mainURL)
        return try ScenarioLibrary.parse(text: data, source: "main.json")
    }

    private func scenario(
        id: String,
        tags: [String] = [],
        routes: [JSONValue] = [],
        steps: [ScenarioStep] = []
    ) -> Scenario {
        Scenario(id: id, title: "gate stub \(id)", tags: tags, routes: routes, steps: steps)
    }

    private func step(
        _ verb: String,
        _ fields: [String: JSONValue] = [:],
        index: Int = 0
    ) -> ScenarioStep {
        var record: [String: JSONValue] = ["do": .string(verb)]
        for (key, value) in fields {
            record[key] = value
        }
        return ScenarioStep(verb: verb, index: index, fields: record)
    }

    private func configureStep(_ providers: [String: JSONValue]) -> ScenarioStep {
        step("configure-provider", [
            "payload": .object(["providers": .object(providers)]),
        ])
    }

    func testRealMainGroupIsCoveredOrGoogleSkippedWithNothingElse() throws {
        let scenarios = try repositoryMainScenarios()
        let origin = "http://127.0.0.1:43100"
        var covered: [String] = []
        var googleSkipped: [String] = []
        for entry in scenarios {
            let reason = ScenarioGate.skipReason(for: entry, fakeOrigin: origin)
            guard let reason else {
                covered.append(entry.id)
                continue
            }
            XCTAssertFalse(
                ScenarioGate.isUncoveredMainGap(reason),
                "\(entry.id): \(reason)"
            )
            XCTAssertFalse(
                reason.contains("not yet covered"),
                "\(entry.id) must not skip as not covered: \(reason)"
            )
            if reason == ScenarioGate.googleGapReason {
                googleSkipped.append(entry.id)
                continue
            }
            XCTFail("\(entry.id) skipped with a reason the main group must not need: \(reason)")
        }
        XCTAssertEqual(scenarios.map { entry in entry.id }.count, 30)
        XCTAssertEqual(
            Set(covered),
            ScenarioGate.coveredMainIds,
            "the gate must cover exactly the covered list"
        )
        XCTAssertEqual(covered.count, Self.expectedCoveredCount)
        XCTAssertEqual(googleSkipped.count, Self.expectedGoogleSkipCount)
        XCTAssertEqual(
            Set(covered).union(googleSkipped).count,
            scenarios.count,
            "every main scenario is covered xor google-skipped"
        )
    }

    func testNoCoveredIdIsMissingFromTheRealMainFile() throws {
        let fileIds = Set(try repositoryMainScenarios().map { entry in entry.id })
        for id in ScenarioGate.coveredMainIds {
            XCTAssertTrue(fileIds.contains(id), "\(id) is covered but absent from main.json")
        }
    }

    func testRealGoogleIdsSkipThroughEveryShapeTheFileUses() throws {
        let scenarios = try repositoryMainScenarios()
        let origin = "http://127.0.0.1:43100"
        let googleFromRoutes = scenarios.filter { entry in
            entry.routes.contains { route in
                route.object?["match"]?.string?.contains(ScenarioGate.googleRoutePrefix) ?? false
            }
        }
        XCTAssertFalse(googleFromRoutes.isEmpty)
        for entry in googleFromRoutes {
            XCTAssertEqual(
                ScenarioGate.skipReason(for: entry, fakeOrigin: origin),
                ScenarioGate.googleGapReason,
                "\(entry.id)"
            )
        }
    }

    func testMainScenarioWithoutRoutesRunsEvenWithNoFakeOrigin() {
        let emptyState = scenario(
            id: "main-01",
            steps: [
                step("launch", ["fresh": .bool(true)]),
                step("expect-text", ["text": .string("Provider has no languages")], index: 1),
            ]
        )
        XCTAssertNil(ScenarioGate.skipReason(for: emptyState, fakeOrigin: nil))
    }

    func testEnablingGoogleSkipsEvenWithoutAGoogleRoute() {
        let entry = scenario(
            id: "stub-google-enable",
            steps: [
                step("launch", ["fresh": .bool(true)]),
                configureStep([
                    "google": .object([
                        "enabled": .bool(true),
                        "authMode": .string("api-key"),
                    ]),
                ]),
            ]
        )
        XCTAssertEqual(
            ScenarioGate.skipReason(for: entry, fakeOrigin: "http://127.0.0.1:43100"),
            ScenarioGate.googleGapReason
        )
    }

    func testSelectingGoogleOptionSkipsWithoutEnablingIt() {
        let entry = scenario(
            id: "stub-google-select",
            steps: [
                step("select", [
                    "target": .object([
                        "role": .string("combobox"),
                        "name": .string("Translation provider"),
                    ]),
                    "option": .string(ScenarioGate.googleDisplayName),
                ]),
            ]
        )
        XCTAssertEqual(
            ScenarioGate.skipReason(for: entry, fakeOrigin: "http://127.0.0.1:43100"),
            ScenarioGate.googleGapReason
        )
    }

    func testLibreTranslateOnlyScenarioRunsOnlyWithAFakeOrigin() {
        let entry = scenario(
            id: "main-27",
            routes: [.object(["match": .string("GET /languages")])],
            steps: [
                step("launch", ["fresh": .bool(true)]),
                configureStep(["libretranslate": .object(["enabled": .bool(true)])]),
            ]
        )
        XCTAssertNil(ScenarioGate.skipReason(for: entry, fakeOrigin: "http://127.0.0.1:43100"))
        XCTAssertEqual(
            ScenarioGate.skipReason(for: entry, fakeOrigin: nil),
            "runner gap: no fake provider origin in the test environment"
        )
    }

    func testEnvDependentTagKeepsItsOwnReason() {
        let tagged = scenario(
            id: "main-98",
            tags: ["env-dependent", "env-reason:needs a window manager"],
            steps: [step("launch")]
        )
        XCTAssertEqual(
            ScenarioGate.skipReason(for: tagged, fakeOrigin: "http://127.0.0.1:43100"),
            "needs a window manager"
        )
        let plain = scenario(id: "main-99", tags: ["env-dependent"], steps: [step("launch")])
        XCTAssertEqual(
            ScenarioGate.skipReason(for: plain, fakeOrigin: "http://127.0.0.1:43100"),
            "env-dependent"
        )
    }

    func testUnsupportedVerbNamesTheVerb() {
        let entry = scenario(
            id: "main-97",
            steps: [step("launch"), step("clipboard-set", ["text": .string("x")], index: 1)]
        )
        let reason = ScenarioGate.skipReason(
            for: entry,
            fakeOrigin: "http://127.0.0.1:43100"
        ) ?? ""
        XCTAssertTrue(reason.contains("clipboard-set"), reason)
        XCTAssertTrue(reason.hasPrefix("runner gap:"), reason)
    }

    func testMainIdMissingFromCoverageFailsLoudlyInsteadOfRunningUncovered() {
        let entry = scenario(
            id: "main-31",
            steps: [step("launch", ["fresh": .bool(true)])]
        )
        let reason = ScenarioGate.skipReason(
            for: entry,
            fakeOrigin: "http://127.0.0.1:43100"
        ) ?? ""
        XCTAssertTrue(ScenarioGate.isUncoveredMainGap(reason), reason)
        XCTAssertTrue(reason.contains("main-31"), reason)
    }

    func testUncoveredMainGapMarkerMatchesOnlyItsOwnMessage() {
        XCTAssertFalse(ScenarioGate.isUncoveredMainGap(ScenarioGate.googleGapReason))
        XCTAssertFalse(ScenarioGate.isUncoveredMainGap("runner gap: main scenario main-31"))
        XCTAssertFalse(
            ScenarioGate.isUncoveredMainGap(
                "not yet covered: the macOS scenario runner covers the main group; "
                    + "settings-01 is in the settings group"
            )
        )
    }

    func testOtherGroupsAreSkippedAsTheirOwnGroupNotAsMainRoundOne() {
        for id in ["settings-01", "history-03", "window-05", "documents-02", "qt-11"] {
            let entry = scenario(id: id, steps: [step("launch")])
            let reason = ScenarioGate.skipReason(
                for: entry,
                fakeOrigin: "http://127.0.0.1:43100"
            ) ?? ""
            let expectedGroup = ScenarioGate.group(of: id)
            XCTAssertTrue(
                reason.hasPrefix(
                    "not yet covered: the macOS scenario runner covers the main group"
                ),
                reason
            )
            XCTAssertTrue(reason.contains("is in the \(expectedGroup) group"), reason)
            XCTAssertFalse(reason.contains("round 1"), reason)
            XCTAssertFalse(ScenarioGate.isUncoveredMainGap(reason), reason)
        }
    }

    func testGroupParsingHandlesEveryScenarioFilePrefix() {
        XCTAssertEqual(ScenarioGate.group(of: "main-05"), "main")
        XCTAssertEqual(ScenarioGate.group(of: "settings-13b"), "settings")
        XCTAssertEqual(ScenarioGate.group(of: "qt-01"), "qt")
    }

    func testMissingOutcomeOfACoveredScenarioNamesTheAbort() {
        let entry = scenario(id: "main-05", steps: [step("launch")])
        let reason = ScenarioGate.outcomeMissingReason(
            for: entry,
            fakeOrigin: "http://127.0.0.1:43100"
        )
        XCTAssertTrue(reason.hasPrefix("runner: covered scenario main-05"), reason)
        XCTAssertTrue(reason.contains("did not record an outcome"), reason)
        XCTAssertFalse(reason.contains("not yet covered"), reason)
    }

    func testMissingOutcomeOfASkippableScenarioKeepsItsGateReason() {
        let google = scenario(
            id: "main-04",
            routes: [.object(["match": .string("GET /language/translate/v2/languages")])],
            steps: [step("launch")]
        )
        XCTAssertEqual(
            ScenarioGate.outcomeMissingReason(for: google, fakeOrigin: "http://127.0.0.1:43100"),
            ScenarioGate.googleGapReason
        )
        let settings = scenario(id: "settings-01", steps: [step("launch")])
        XCTAssertTrue(
            ScenarioGate.outcomeMissingReason(
                for: settings,
                fakeOrigin: "http://127.0.0.1:43100"
            )
            .contains("is in the settings group")
        )
    }

    func testMissingOutcomeOfAnUncoveredMainIdStaysALoudGap() {
        let entry = scenario(id: "main-31", steps: [step("launch")])
        XCTAssertTrue(
            ScenarioGate.isUncoveredMainGap(
                ScenarioGate.outcomeMissingReason(
                    for: entry,
                    fakeOrigin: "http://127.0.0.1:43100"
                )
            )
        )
    }
}
