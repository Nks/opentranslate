extension ClosedRange where Bound == UInt32 {
    func stepperValue(for stored: UInt32?) -> UInt32 {
        guard let stored else {
            return lowerBound
        }
        if stored < lowerBound {
            return lowerBound
        }
        if stored > upperBound {
            return upperBound
        }
        return stored
    }
}
