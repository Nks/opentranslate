import Foundation

enum ExpectValueRule {
    static func matched(
        expected: String,
        exists: Bool,
        channels: [String],
        value: String?
    ) -> Bool {
        guard exists else {
            return false
        }
        if !expected.isEmpty {
            return channels.contains(expected)
        }
        guard let read = value else {
            return false
        }
        return read.isEmpty
    }
}
