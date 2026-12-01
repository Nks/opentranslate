import Foundation

enum ChordKeyTable {
    static let namesByMacKeyCode: [UInt16: String] = [
        0: "A", 1: "S", 2: "D", 3: "F", 4: "H", 5: "G", 6: "Z", 7: "X",
        8: "C", 9: "V", 11: "B", 12: "Q", 13: "W", 14: "E", 15: "R",
        16: "Y", 17: "T", 31: "O", 32: "U", 34: "I", 35: "P", 37: "L",
        38: "J", 40: "K", 45: "N", 46: "M",
        18: "1", 19: "2", 20: "3", 21: "4", 23: "5", 22: "6",
        26: "7", 28: "8", 25: "9", 29: "0",
        24: "Equal", 27: "Minus", 30: "BracketRight", 33: "BracketLeft",
        39: "Quote", 41: "Semicolon", 42: "Backslash", 43: "Comma",
        44: "Slash", 47: "Period", 50: "Backquote",
        36: "Enter", 48: "Tab", 49: "Space", 51: "Backspace",
        53: "Escape", 57: "CapsLock", 117: "Delete",
        115: "Home", 116: "PageUp", 119: "End", 121: "PageDown",
        123: "ArrowLeft", 124: "ArrowRight", 125: "ArrowDown", 126: "ArrowUp",
        122: "F1", 120: "F2", 99: "F3", 118: "F4", 96: "F5", 97: "F6",
        98: "F7", 100: "F8", 101: "F9", 109: "F10", 103: "F11", 111: "F12",
        105: "F13", 107: "F14", 113: "F15", 106: "F16", 64: "F17",
        79: "F18", 80: "F19", 90: "F20",
        82: "Numpad0", 83: "Numpad1", 84: "Numpad2", 85: "Numpad3",
        86: "Numpad4", 87: "Numpad5", 88: "Numpad6", 89: "Numpad7",
        91: "Numpad8", 92: "Numpad9", 65: "NumpadDecimal",
        67: "NumpadMultiply", 69: "NumpadAdd", 75: "NumpadDivide",
        76: "NumpadEnter", 78: "NumpadSubtract",
    ]

    private static let supportedKeys = Set(namesByMacKeyCode.values)

    static func name(macKeyCode: UInt16) -> String? {
        namesByMacKeyCode[macKeyCode]
    }

    static func supports(key: String) -> Bool {
        supportedKeys.contains(key)
    }
}
