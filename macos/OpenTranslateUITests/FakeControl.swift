import Foundation

struct FakeControl {
    let origin: String
    private static let requestTimeout: TimeInterval = 15

    func reset() async throws {
        try await post(path: "/__reset", body: JSONValue.object([:]))
    }

    func applyRoutes(_ routes: [JSONValue]) async throws {
        try await post(
            path: "/__routes",
            body: .object(["routes": .array(routes)])
        )
    }

    private func post(path: String, body: JSONValue) async throws {
        guard let url = URL(string: origin + path) else {
            throw ScenarioFailure.gap("runner gap: fake provider origin is not a URL")
        }
        var request = URLRequest(url: url)
        request.httpMethod = "POST"
        request.timeoutInterval = Self.requestTimeout
        request.setValue("application/json", forHTTPHeaderField: "content-type")
        request.httpBody = try JSONEncoder().encode(body)
        let (data, response) = try await URLSession.shared.data(for: request)
        guard let http = response as? HTTPURLResponse else {
            throw ScenarioFailure.appFinding("fake provider \(path): non-http response")
        }
        guard (200..<300).contains(http.statusCode) else {
            throw ScenarioFailure.appFinding(
                "fake provider \(path): status \(http.statusCode) body-length=\(data.count)"
            )
        }
    }
}
