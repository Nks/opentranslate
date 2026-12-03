import XCTest

@MainActor
final class DocumentsProviderChangeTests: XCTestCase {
    func testProviderSwitchResetsSelectionResultAndRechecks() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(
            providers: ["a", "b"],
            status: makeDocumentStatus(formats: [".pdf"]),
            panelPath: "/tmp/report.pdf"
        )
        await viewModel.pickDocument()
        XCTAssertEqual(viewModel.fileName, "report.pdf")
        let statusCallsBefore = core.documentOps.statusCalls

        await viewModel.switchProvider("b")
        XCTAssertNil(viewModel.filePath)
        XCTAssertNil(viewModel.outputPath)
        XCTAssertNil(viewModel.error)
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore + 1)
        XCTAssertEqual(viewModel.statusMessage, "Document translation available")
    }

    func testOwnFailedProviderSwitchStillClearsSelectionAndRechecks() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(
            providers: ["a", "b"],
            status: makeDocumentStatus(formats: [".pdf"]),
            panelPath: "/tmp/report.pdf"
        )
        await viewModel.pickDocument()
        XCTAssertEqual(viewModel.fileName, "report.pdf")
        core.switchErrors["b"] = makeCoreError(message: "provider b unreachable")
        let statusCallsBefore = core.documentOps.statusCalls

        await viewModel.switchProvider("b")
        XCTAssertNotNil(viewModel.providerError)
        XCTAssertNil(viewModel.filePath)
        XCTAssertNil(viewModel.outputPath)
        XCTAssertNil(viewModel.error)
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore + 1)
    }

    func testTwoConsecutiveForwardedProviderChangesEachRecheckOnce() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(providers: ["a", "b", "c"])
        let statusCallsBefore = core.documentOps.statusCalls

        await viewModel.session.switchProvider("b")
        await viewModel.activeProviderChanged()
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore + 1)

        await viewModel.session.switchProvider("c")
        await viewModel.activeProviderChanged()
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore + 2)
    }

    func testDisappearThenAppearRechecksOnceOnNextChange() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(providers: ["a", "b"])
        let statusCallsBefore = core.documentOps.statusCalls

        viewModel.onDisappear()
        await viewModel.onAppear()
        await viewModel.session.switchProvider("b")
        await viewModel.activeProviderChanged()
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore + 2)
    }

    func testDisappearDuringOwnSwitchIgnoresLaterForwardedChange() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(providers: ["a", "b"])
        core.switchDelayNanoseconds = 300_000_000
        let ownSwitch = Task {
            await viewModel.switchProvider("b")
        }
        await waitUntil("the in-flight switch reached the core") { core.switchCalls.count == 2 }
        viewModel.onDisappear()
        await ownSwitch.value

        let statusCallsBefore = core.documentOps.statusCalls
        await viewModel.session.switchProvider("a")
        await viewModel.activeProviderChanged()
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore)
    }

    func testWindowDisappearIgnoresForwardedProviderChanges() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(providers: ["a", "b"])
        let statusCallsBefore = core.documentOps.statusCalls
        viewModel.onDisappear()

        await viewModel.session.switchProvider("b")
        await viewModel.activeProviderChanged()
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore)
        XCTAssertNotNil(viewModel.status)

        await viewModel.onAppear()
        await viewModel.session.switchProvider("a")
        await viewModel.activeProviderChanged()
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore + 2)
    }

    func testProviderChangeWhileWindowIsOpenResetsSelectionAndRechecksSupport() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(
            providers: ["a", "b"],
            status: makeDocumentStatus(formats: [".pdf"]),
            panelPath: "/tmp/report.pdf"
        )
        await viewModel.pickDocument()
        XCTAssertEqual(viewModel.fileName, "report.pdf")
        let statusCallsBefore = core.documentOps.statusCalls

        await viewModel.session.switchProvider("b")
        await viewModel.activeProviderChanged()

        XCTAssertNil(viewModel.filePath)
        XCTAssertNil(viewModel.outputPath)
        XCTAssertNil(viewModel.error)
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore + 1)
    }

    func testForwardedChangeAfterOwnSwitchDoesNotRecheckTwice() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(providers: ["a", "b"])
        let statusCallsBefore = core.documentOps.statusCalls

        await viewModel.switchProvider("b")
        await viewModel.activeProviderChanged()
        XCTAssertEqual(core.documentOps.statusCalls, statusCallsBefore + 1)
    }

    func testProviderChangeWhileWindowIsClosedDoesNotResetSelection() async {
        let (viewModel, core, _, _) = await makeDocumentSetup(
            providers: ["a", "b"],
            status: makeDocumentStatus(formats: [".pdf"]),
            panelPath: "/tmp/report.pdf"
        )
        await viewModel.pickDocument()
        viewModel.onDisappear()

        await viewModel.session.switchProvider("b")
        await viewModel.activeProviderChanged()

        XCTAssertEqual(viewModel.fileName, "report.pdf")
        XCTAssertEqual(core.documentOps.statusCalls, 2)
    }
}
