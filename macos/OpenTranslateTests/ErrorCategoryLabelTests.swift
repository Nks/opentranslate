import XCTest

final class ErrorCategoryLabelTests: XCTestCase {
    func testRateLimitedErrorShowsRateLimitedCategoryLabel() {
        let formatted = formatError(
            error: CoreError.RateLimited(message: "Rate limited by the provider")
        )
        XCTAssertEqual(formatted.category, "rate_limited")
        XCTAssertEqual(errorCategoryLabel(categoryId: formatted.category), "Rate limited")
        XCTAssertEqual(
            formatted.short,
            "Provider rate-limited the request. Wait a moment and retry."
        )
    }

    func testUnreachableErrorShowsEndpointUnreachableCategoryLabel() {
        let formatted = formatError(
            error: CoreError.EndpointUnreachable(message: "Provider endpoint unreachable")
        )
        XCTAssertEqual(formatted.category, "endpoint_unreachable")
        XCTAssertEqual(errorCategoryLabel(categoryId: formatted.category), "Endpoint unreachable")
        XCTAssertEqual(
            formatted.short,
            "Could not reach the translation provider. Check the endpoint URL in Settings."
        )
    }
}
