import XCTest

final class ErrorCategoryLabelTests: XCTestCase {
    func testRateLimitedErrorShowsRateLimitedCategoryLabel() {
        let formatted = formatError(
            error: CoreError.RateLimited(ErrorParts(
                name: "AppError",
                message: "Rate limited by the provider",
                appText: "Rate limited by the provider",
                detail: "HTTP 429 from the endpoint"
            ))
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
            error: CoreError.EndpointUnreachable(ErrorParts(
                name: "AppError",
                message: "Provider endpoint unreachable",
                appText: "Provider endpoint unreachable",
                detail: "Connection refused by 127.0.0.1:5000"
            ))
        )
        XCTAssertEqual(formatted.category, "endpoint_unreachable")
        XCTAssertEqual(errorCategoryLabel(categoryId: formatted.category), "Endpoint unreachable")
        XCTAssertEqual(
            formatted.short,
            "Could not reach the translation provider. Check the endpoint URL in Settings."
        )
    }
}
