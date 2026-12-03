import AppKit
import SwiftUI
import XCTest

@MainActor
final class AccessibilityDetailValueExposureTests: XCTestCase {
    private static let panelSize = CGSize(width: 640, height: 360)

    private func openDetails(in hosting: NSHostingView<some View>) async -> [NSObject] {
        let objects = AccessibilityHostingProbe.objects(of: hosting)
        let toggle = AccessibilityHostingProbe.carriers(
            in: objects,
            identifier: "Show error details"
        ).first
        if let toggle {
            AccessibilityHostingProbe.press(toggle)
        } else {
            XCTFail("no Show error details toggle found")
        }
        try? await Task.sleep(nanoseconds: 300_000_000)
        await AccessibilityHostingProbe.settle(
            of: hosting,
            readyIdentifiers: ["Full error detail"]
        )
        return AccessibilityHostingProbe.objects(of: hosting)
    }

    private func statusViewModel(detail: String) async -> MainViewModel {
        let core = FakeCore()
        core.descriptorsValue = [makeDescriptor(id: "libretranslate")]
        core.snapshotValue = makeSnapshot(
            enabled: ["libretranslate": true],
            active: makeSelection(providerId: "libretranslate")
        )
        core.switchResponses = [
            "libretranslate": makeSwitchResponse(
                languages: [makeLanguage(code: "en", name: "English")]
            ),
        ]
        let (main, _) = makeMainFlow(core: core)
        await main.bootstrap()
        main.translationError = "Rate limited by the provider"
        main.translationErrorDetail = detail
        return main
    }

    func testStatusFullErrorDetailCarriesValue() async {
        let first = await statusViewModel(detail: "HTTP 429 from LibreTranslate")
        let (hostingFirst, _) = await AccessibilityHostingProbe.hostedObjects(
            rootView: StatusBarView(viewModel: first),
            title: "ValueStatusFirst",
            size: Self.panelSize,
            readyIdentifiers: ["Show error details"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hostingFirst) }
        let afterFirst = await openDetails(in: hostingFirst)
        assertAccessibilityCarriers(
            in: afterFirst,
            identifier: "Full error detail",
            label: "Full error detail",
            value: "HTTP 429 from LibreTranslate"
        )

        let second = await statusViewModel(detail: "HTTP 429 retry after 30 seconds")
        let (hostingSecond, _) = await AccessibilityHostingProbe.hostedObjects(
            rootView: StatusBarView(viewModel: second),
            title: "ValueStatusSecond",
            size: Self.panelSize,
            readyIdentifiers: ["Show error details"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hostingSecond) }
        let afterSecond = await openDetails(in: hostingSecond)
        assertAccessibilityCarriers(
            in: afterSecond,
            identifier: "Full error detail",
            label: "Full error detail",
            value: "HTTP 429 retry after 30 seconds"
        )
    }

    func testDocumentPanelCategoryAndDetailCarryValues() async {
        let rateLimited = formatError(
            error: CoreError.RateLimited(ErrorParts(
                name: "AppError",
                message: "Rate limited by the provider",
                appText: "Rate limited by the provider",
                detail: "HTTP 429 from the endpoint"
            ))
        )
        let (hostingRate, objectsRate) = await AccessibilityHostingProbe.hostedObjects(
            rootView: DocumentsErrorPanelView(error: rateLimited, onDismiss: {}),
            title: "ValuePanelRate",
            size: Self.panelSize,
            readyIdentifiers: ["Error category", "Show error details"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hostingRate) }
        assertAccessibilityCarriers(
            in: objectsRate,
            identifier: "Error category",
            label: "Error category",
            value: errorCategoryLabel(categoryId: rateLimited.category)
        )
        let afterRate = await openDetails(in: hostingRate)
        assertAccessibilityCarriers(
            in: afterRate,
            identifier: "Full error detail",
            label: "Full error detail",
            value: rateLimited.detail
        )

        let unreachable = formatError(
            error: CoreError.EndpointUnreachable(ErrorParts(
                name: "AppError",
                message: "Provider endpoint unreachable",
                appText: "Provider endpoint unreachable",
                detail: "Connection refused by 127.0.0.1:5000"
            ))
        )
        let (hostingDown, objectsDown) = await AccessibilityHostingProbe.hostedObjects(
            rootView: DocumentsErrorPanelView(error: unreachable, onDismiss: {}),
            title: "ValuePanelDown",
            size: Self.panelSize,
            readyIdentifiers: ["Error category"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hostingDown) }
        assertAccessibilityCarriers(
            in: objectsDown,
            identifier: "Error category",
            label: "Error category",
            value: errorCategoryLabel(categoryId: unreachable.category)
        )
        let afterDown = await openDetails(in: hostingDown)
        assertAccessibilityCarriers(
            in: afterDown,
            identifier: "Full error detail",
            label: "Full error detail",
            value: unreachable.detail
        )
    }

    func testSelectedDocumentCarriesFileNameValue() async {
        let (hostingFirst, objectsFirst) = await AccessibilityHostingProbe.hostedObjects(
            rootView: DocumentsDropZoneView(disabled: false, fileName: "report.pdf", onPick: {}),
            title: "ValueDropFirst",
            size: Self.panelSize,
            readyIdentifiers: ["Selected document"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hostingFirst) }
        assertAccessibilityCarriers(
            in: objectsFirst,
            identifier: "Selected document",
            label: "Selected document",
            value: "report.pdf"
        )

        let (hostingSecond, objectsSecond) = await AccessibilityHostingProbe.hostedObjects(
            rootView: DocumentsDropZoneView(
                disabled: false,
                fileName: "notes-en.txt",
                onPick: {}
            ),
            title: "ValueDropSecond",
            size: Self.panelSize,
            readyIdentifiers: ["Selected document"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hostingSecond) }
        assertAccessibilityCarriers(
            in: objectsSecond,
            identifier: "Selected document",
            label: "Selected document",
            value: "notes-en.txt"
        )
    }

    func testHistoryErrorCarriesMessageAsValue() async {
        let core = FakeCore()
        core.historyOps.listError = makeCoreError(message: "History database is locked")
        let history = HistoryViewModel(core: core) { _ in }
        await history.loadEntries()
        let (hostingFirst, objectsFirst) = await AccessibilityHostingProbe.hostedObjects(
            rootView: HistoryView(viewModel: history),
            title: "ValueHistoryLocked",
            size: Self.panelSize,
            readyIdentifiers: ["History error"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hostingFirst) }
        assertAccessibilityCarriers(
            in: objectsFirst,
            identifier: "History error",
            label: "History error",
            value: "History database is locked"
        )

        let secondCore = FakeCore()
        secondCore.historyOps.listError = makeCoreError(message: "History row decode failed")
        let secondHistory = HistoryViewModel(core: secondCore) { _ in }
        await secondHistory.loadEntries()
        let (hostingSecond, objectsSecond) = await AccessibilityHostingProbe.hostedObjects(
            rootView: HistoryView(viewModel: secondHistory),
            title: "ValueHistoryDecode",
            size: Self.panelSize,
            readyIdentifiers: ["History error"]
        )
        defer { AccessibilityHostingProbe.teardownStage(hostingSecond) }
        assertAccessibilityCarriers(
            in: objectsSecond,
            identifier: "History error",
            label: "History error",
            value: "History row decode failed"
        )
    }
}
