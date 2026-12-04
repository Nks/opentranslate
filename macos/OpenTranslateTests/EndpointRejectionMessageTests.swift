import XCTest

final class SequencedGates: @unchecked Sendable {
    private let lock = NSLock()
    private var index = 0
    private let streams: [AsyncStream<Void>]
    private let continuations: [AsyncStream<Void>.Continuation]

    init(count: Int) {
        var builtStreams: [AsyncStream<Void>] = []
        var builtContinuations: [AsyncStream<Void>.Continuation] = []
        for _ in 0..<count {
            let (stream, continuation) = AsyncStream<Void>.makeStream()
            builtStreams.append(stream)
            builtContinuations.append(continuation)
        }
        streams = builtStreams
        continuations = builtContinuations
    }

    func next() -> AsyncStream<Void> {
        lock.lock()
        defer {
            lock.unlock()
        }
        let position = index
        index += 1
        return streams[position]
    }

    func release(_ position: Int) {
        continuations[position].yield(())
    }
}

@MainActor
final class EndpointRejectionMessageTests: XCTestCase {
    private static let rejectionMessage =
        "Invalid settings patch for provider \"libretranslate\": "
        + "endpoint must use http or https"

    private static let origin = "http://127.0.0.1:5000"

    private func makeSetup(
        saveMessageSleep: @escaping @Sendable (Duration) async throws -> Void = { _ in }
    ) -> (FakeCore, SettingsDataBridge, ProvidersSettingsViewModel, ProviderSettingsField) {
        let descriptor = makeDescriptor(
            id: ProviderFormValues.libretranslateId,
            settingsFields: [
                makeField(key: "enabled", type: .boolean),
                makeField(key: "endpoint", label: "Endpoint URL"),
            ]
        )
        let core = FakeCore()
        core.descriptorsValue = [descriptor]
        var snapshot = makeSnapshot(
            enabled: [ProviderFormValues.libretranslateId: true],
            active: makeSelection(providerId: ProviderFormValues.libretranslateId)
        )
        snapshot.providers = makeProvidersFile(
            libretranslate: makeLibreSettings(enabled: true, endpoint: Self.origin)
        )
        core.snapshotValue = snapshot
        core.settingsUpdateResponder = { patch in
            if !patch.providers.isEmpty {
                throw CoreError.InternalAppError(message: Self.rejectionMessage)
            }
            return core.snapshotValue
        }
        let bridge = SettingsDataBridge(
            core: core,
            picker: StubPicker(path: nil),
            session: ProviderSessionModel(core: core),
            saveMessageSleep: saveMessageSleep
        )
        let viewModel = ProvidersSettingsViewModel(bridge: bridge)
        let field = descriptor.settingsFields[1]
        return (core, bridge, viewModel, field)
    }

    private func gateSleep(gates: SequencedGates) -> @Sendable (Duration) async throws -> Void {
        { _ in
            for await _ in gates.next() {
                break
            }
        }
    }

    private func awaitClear(_ clearTask: Task<Void, Never>?) async {
        if let clearTask {
            await clearTask.value
        }
    }

    private func typeNonHttpEndpoint(
        viewModel: ProvidersSettingsViewModel,
        field: ProviderSettingsField
    ) async {
        let typed = "ftp://nope.example"
        var keystrokeTasks: [Task<Void, Never>] = []
        for offset in 1...typed.count {
            let prefix = String(typed.prefix(offset))
            keystrokeTasks.append(
                Task {
                    await viewModel.changeText(
                        providerId: ProviderFormValues.libretranslateId,
                        field: field,
                        text: prefix
                    )
                }
            )
        }
        for keystrokeTask in keystrokeTasks {
            await keystrokeTask.value
        }
    }

    func testTypedNonHttpEndpointBurstEndsWithTheCoreRejectionOnScreen() async {
        let (core, bridge, viewModel, field) = makeSetup()
        await bridge.loadIfNeeded()
        await typeNonHttpEndpoint(viewModel: viewModel, field: field)
        XCTAssertEqual(core.settingsPatches.count, "ftp://nope.example".count)
        XCTAssertEqual(bridge.saveMessage, "Error: \(Self.rejectionMessage)")
        XCTAssertEqual(
            bridge.providerSlices[ProviderFormValues.libretranslateId]?["endpoint"],
            .text(text: "ftp://nope.example")
        )
    }

    func testAwaitedEndpointEditsEndWithTheCoreRejectionOnScreen() async {
        let (_, bridge, viewModel, field) = makeSetup()
        await bridge.loadIfNeeded()
        for prefix in ["f", "ftp:", "ftp://", "ftp://nope.example"] {
            await viewModel.changeText(
                providerId: ProviderFormValues.libretranslateId,
                field: field,
                text: prefix
            )
        }
        XCTAssertEqual(bridge.saveMessage, "Error: \(Self.rejectionMessage)")
    }

    func testTimedClearOfSavedNeverErasesALaterRejection() async {
        let gates = SequencedGates(count: 1)
        let (_, bridge, viewModel, field) = makeSetup(saveMessageSleep: gateSleep(gates: gates))
        await bridge.loadIfNeeded()
        await bridge.saveAppKeys([.theme])
        let clearTask = bridge.saveMessageClearTask
        XCTAssertEqual(bridge.saveMessage, "Saved")
        await viewModel.changeText(
            providerId: ProviderFormValues.libretranslateId,
            field: field,
            text: "ftp://nope.example"
        )
        XCTAssertEqual(bridge.saveMessage, "Error: \(Self.rejectionMessage)")
        gates.release(0)
        await awaitClear(clearTask)
        XCTAssertEqual(
            bridge.saveMessage,
            "Error: \(Self.rejectionMessage)",
            "the timed clear of an earlier Saved erased the endpoint rejection"
        )
    }

    func testFailedSleepEndsTheClearTimerWithoutTouchingTheMessage() async {
        let gates = SequencedGates(count: 1)
        let sleep: @Sendable (Duration) async throws -> Void = { _ in
            for await _ in gates.next() {
                break
            }
            throw CancellationError()
        }
        let (_, bridge, _, _) = makeSetup(saveMessageSleep: sleep)
        await bridge.loadIfNeeded()
        await bridge.saveAppKeys([.theme])
        let clearTask = bridge.saveMessageClearTask
        XCTAssertEqual(bridge.saveMessage, "Saved")
        gates.release(0)
        await awaitClear(clearTask)
        XCTAssertEqual(bridge.saveMessage, "Saved")
    }

    func testClearingTheSavedItWasScheduledFor() async {
        let gates = SequencedGates(count: 1)
        let (_, bridge, _, _) = makeSetup(saveMessageSleep: gateSleep(gates: gates))
        await bridge.loadIfNeeded()
        await bridge.saveAppKeys([.theme])
        let clearTask = bridge.saveMessageClearTask
        XCTAssertEqual(bridge.saveMessage, "Saved")
        gates.release(0)
        await awaitClear(clearTask)
        XCTAssertNil(bridge.saveMessage)
    }

    func testNewerSaveCancelsTheOlderClearBeforeItCanEraseTheNewerSaved() async {
        let gates = SequencedGates(count: 2)
        let (_, bridge, _, _) = makeSetup(saveMessageSleep: gateSleep(gates: gates))
        await bridge.loadIfNeeded()
        await bridge.saveAppKeys([.theme])
        let olderClearTask = bridge.saveMessageClearTask
        await bridge.saveAppKeys([.historyEnabled])
        gates.release(0)
        await awaitClear(olderClearTask)
        XCTAssertEqual(
            bridge.saveMessage,
            "Saved",
            "the older timer erased the newer Saved"
        )
        gates.release(1)
        await awaitClear(bridge.saveMessageClearTask)
        XCTAssertNil(bridge.saveMessage)
    }
}
