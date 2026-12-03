import XCTest

@MainActor
final class SettingsSliceJSONTests: XCTestCase {
    private func visibleKeys(
        gatingEndpointOn dependency: ProviderFieldDependency,
        providers: ProvidersFile
    ) async -> [String] {
        let descriptor = makeDescriptor(
            id: ProviderFormValues.libretranslateId,
            settingsFields: [
                makeField(key: "enabled", type: .boolean),
                makeField(
                    key: "endpoint",
                    label: "Endpoint URL",
                    dependsOn: dependency
                ),
            ]
        )
        let (_, bridge) = makeProvidersSetup(
            descriptors: [descriptor],
            providers: providers
        )
        await bridge.loadIfNeeded()
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        return viewModel.visibleFields(descriptor, group: .general).map { field in field.key }
    }

    func testTextDependencyMatchesStoredTextOnly() async {
        let providers = makeProvidersFile(
            libretranslate: makeLibreSettings(endpoint: "https://libretranslate.com")
        )
        let matching = await visibleKeys(
            gatingEndpointOn: makeDependency(
                key: "endpoint",
                equals: .text(text: "https://libretranslate.com")
            ),
            providers: providers
        )
        XCTAssertEqual(matching, ["enabled", "endpoint"])
        let different = await visibleKeys(
            gatingEndpointOn: makeDependency(
                key: "endpoint",
                equals: .text(text: "https://other.example")
            ),
            providers: providers
        )
        XCTAssertEqual(different, ["enabled"])
    }

    func testNumberDependencyMatchesTheSameWholeNumberOnly() async {
        let providers = makeProvidersFile(
            libretranslate: makeLibreSettings(requestTimeoutMs: 15_000)
        )
        let matching = await visibleKeys(
            gatingEndpointOn: makeDependency(
                key: "requestTimeoutMs",
                equals: .number(value: 15_000)
            ),
            providers: providers
        )
        XCTAssertEqual(matching, ["enabled", "endpoint"])
        let different = await visibleKeys(
            gatingEndpointOn: makeDependency(
                key: "requestTimeoutMs",
                equals: .number(value: 15_001)
            ),
            providers: providers
        )
        XCTAssertEqual(different, ["enabled"])
    }

    func testBooleanDependencyMatchesStoredBoolean() async {
        let providers = makeProvidersFile(
            libretranslate: makeLibreSettings(enabled: true)
        )
        let matching = await visibleKeys(
            gatingEndpointOn: makeDependency(key: "enabled", equals: .boolean(value: true)),
            providers: providers
        )
        XCTAssertEqual(matching, ["enabled", "endpoint"])
        let falseProviders = makeProvidersFile(
            libretranslate: makeLibreSettings(enabled: false)
        )
        let different = await visibleKeys(
            gatingEndpointOn: makeDependency(key: "enabled", equals: .boolean(value: true)),
            providers: falseProviders
        )
        XCTAssertEqual(different, ["enabled"])
    }

    func testEquivalentNumberNeverMatchesBooleanDependency() async {
        let providers = makeProvidersFile(
            libretranslate: makeLibreSettings(requestTimeoutMs: 1)
        )
        let hidden = await visibleKeys(
            gatingEndpointOn: makeDependency(key: "requestTimeoutMs", equals: .boolean(value: true)),
            providers: providers
        )
        XCTAssertEqual(hidden, ["enabled"])
    }

    func testMissingStoredValueNeverMatchesEvenClear() async {
        let providers = makeProvidersFile(
            libretranslate: makeLibreSettings(endpoint: "https://libretranslate.com")
        )
        let hidden = await visibleKeys(
            gatingEndpointOn: makeDependency(key: "location", equals: .clear),
            providers: providers
        )
        XCTAssertEqual(hidden, ["enabled"])
    }
}
