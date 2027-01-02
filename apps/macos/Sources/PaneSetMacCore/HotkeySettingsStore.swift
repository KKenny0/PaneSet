import AppKit
import Carbon
import Foundation

public enum SettingsSection: Int, CaseIterable, Codable, Sendable {
    case general = 0
    case hotkeys = 1
    case arrangement = 2
    case liveGroup = 3
    case appearance = 4
    case about = 5

    public var title: String {
        switch self {
        case .general: return "常规"
        case .hotkeys: return "快捷键"
        case .arrangement: return "窗口排布"
        case .liveGroup: return "活组"
        case .appearance: return "外观"
        case .about: return "关于与诊断"
        }
    }

    public var symbolName: String {
        switch self {
        case .general: return "gearshape"
        case .hotkeys: return "keyboard"
        case .arrangement: return "rectangle.split.2x2"
        case .liveGroup: return "link"
        case .appearance: return "circle.lefthalf.filled"
        case .about: return "info.circle"
        }
    }
}

public struct HotkeyCombo: Codable, Equatable, Hashable, Sendable {
    public let keyCode: UInt32
    public let carbonModifiers: UInt32
    public let keyCaps: [String]
    public let displayString: String

    public init(keyCode: UInt32, carbonModifiers: UInt32, keyCaps: [String], displayString: String) {
        self.keyCode = keyCode
        self.carbonModifiers = carbonModifiers
        self.keyCaps = keyCaps
        self.displayString = displayString
    }

    public init?(keyCode: UInt32, carbonModifiers: UInt32) {
        guard let keyLabel = Self.keyCapLabel(for: keyCode) else { return nil }
        var caps: [String] = []
        if (carbonModifiers & UInt32(controlKey)) != 0 { caps.append("⌃") }
        if (carbonModifiers & UInt32(optionKey)) != 0 { caps.append("⌥") }
        if (carbonModifiers & UInt32(shiftKey)) != 0 { caps.append("⇧") }
        if (carbonModifiers & UInt32(cmdKey)) != 0 { caps.append("⌘") }
        caps.append(keyLabel)
        self.keyCode = keyCode
        self.carbonModifiers = carbonModifiers
        self.keyCaps = caps
        self.displayString = caps.joined(separator: " ")
    }

    public var compactDisplay: String {
        keyCaps.joined()
    }

    public static func carbonModifiers(from flags: NSEvent.ModifierFlags) -> UInt32 {
        let masked = flags.intersection(.deviceIndependentFlagsMask)
        var mods: UInt32 = 0
        if masked.contains(.control) { mods |= UInt32(controlKey) }
        if masked.contains(.option) { mods |= UInt32(optionKey) }
        if masked.contains(.shift) { mods |= UInt32(shiftKey) }
        if masked.contains(.command) { mods |= UInt32(cmdKey) }
        return mods
    }

    public static func dragModifierMask(from carbonModifiers: UInt32) -> DragModifierMask {
        var mask: DragModifierMask = []
        if (carbonModifiers & UInt32(controlKey)) != 0 { mask.insert(.control) }
        if (carbonModifiers & UInt32(optionKey)) != 0 { mask.insert(.option) }
        if (carbonModifiers & UInt32(shiftKey)) != 0 { mask.insert(.shift) }
        if (carbonModifiers & UInt32(cmdKey)) != 0 { mask.insert(.command) }
        return mask
    }

    public static func isFunctionKey(_ keyCode: UInt32) -> Bool {
        let functionKeys: Set<Int> = [
            kVK_F1, kVK_F2, kVK_F3, kVK_F4, kVK_F5, kVK_F6,
            kVK_F7, kVK_F8, kVK_F9, kVK_F10, kVK_F11, kVK_F12,
        ]
        return functionKeys.contains(Int(keyCode))
    }

    public static func isValidGlobalShortcut(keyCode: UInt32, carbonModifiers: UInt32) -> Bool {
        let code = Int(keyCode)
        if code == kVK_Tab || code == kVK_Escape || code == kVK_Delete || code == kVK_ForwardDelete {
            return false
        }
        guard keyCapLabel(for: keyCode) != nil else { return false }
        let hasPrimaryMod = (carbonModifiers & UInt32(controlKey | optionKey | cmdKey)) != 0
        if hasPrimaryMod {
            return true
        }
        let hasShift = (carbonModifiers & UInt32(shiftKey)) != 0
        return hasShift && isFunctionKey(keyCode)
    }

    public static func from(event: NSEvent) -> HotkeyCombo? {
        let keyCode = UInt32(event.keyCode)
        let mods = carbonModifiers(from: event.modifierFlags)
        guard isValidGlobalShortcut(keyCode: keyCode, carbonModifiers: mods) else {
            return nil
        }
        return HotkeyCombo(keyCode: keyCode, carbonModifiers: mods)
    }

    public static func keyCapLabel(for keyCode: UInt32) -> String? {
        switch Int(keyCode) {
        case kVK_ANSI_A: return "A"
        case kVK_ANSI_B: return "B"
        case kVK_ANSI_C: return "C"
        case kVK_ANSI_D: return "D"
        case kVK_ANSI_E: return "E"
        case kVK_ANSI_F: return "F"
        case kVK_ANSI_G: return "G"
        case kVK_ANSI_H: return "H"
        case kVK_ANSI_I: return "I"
        case kVK_ANSI_J: return "J"
        case kVK_ANSI_K: return "K"
        case kVK_ANSI_L: return "L"
        case kVK_ANSI_M: return "M"
        case kVK_ANSI_N: return "N"
        case kVK_ANSI_O: return "O"
        case kVK_ANSI_P: return "P"
        case kVK_ANSI_Q: return "Q"
        case kVK_ANSI_R: return "R"
        case kVK_ANSI_S: return "S"
        case kVK_ANSI_T: return "T"
        case kVK_ANSI_U: return "U"
        case kVK_ANSI_V: return "V"
        case kVK_ANSI_W: return "W"
        case kVK_ANSI_X: return "X"
        case kVK_ANSI_Y: return "Y"
        case kVK_ANSI_Z: return "Z"
        case kVK_ANSI_0: return "0"
        case kVK_ANSI_1: return "1"
        case kVK_ANSI_2: return "2"
        case kVK_ANSI_3: return "3"
        case kVK_ANSI_4: return "4"
        case kVK_ANSI_5: return "5"
        case kVK_ANSI_6: return "6"
        case kVK_ANSI_7: return "7"
        case kVK_ANSI_8: return "8"
        case kVK_ANSI_9: return "9"
        case kVK_Space: return "Space"
        case kVK_Return: return "Return"
        case kVK_ANSI_Minus: return "-"
        case kVK_ANSI_Equal: return "="
        case kVK_ANSI_LeftBracket: return "["
        case kVK_ANSI_RightBracket: return "]"
        case kVK_ANSI_Semicolon: return ";"
        case kVK_ANSI_Quote: return "'"
        case kVK_ANSI_Comma: return ","
        case kVK_ANSI_Period: return "."
        case kVK_ANSI_Slash: return "/"
        case kVK_ANSI_Backslash: return "\\"
        case kVK_ANSI_Grave: return "`"
        case kVK_UpArrow: return "↑"
        case kVK_DownArrow: return "↓"
        case kVK_LeftArrow: return "←"
        case kVK_RightArrow: return "→"
        case kVK_F1: return "F1"
        case kVK_F2: return "F2"
        case kVK_F3: return "F3"
        case kVK_F4: return "F4"
        case kVK_F5: return "F5"
        case kVK_F6: return "F6"
        case kVK_F7: return "F7"
        case kVK_F8: return "F8"
        case kVK_F9: return "F9"
        case kVK_F10: return "F10"
        case kVK_F11: return "F11"
        case kVK_F12: return "F12"
        default: return nil
        }
    }

    public static func digitValue(for keyCode: UInt32) -> Int? {
        switch Int(keyCode) {
        case kVK_ANSI_1: return 1
        case kVK_ANSI_2: return 2
        case kVK_ANSI_3: return 3
        case kVK_ANSI_4: return 4
        case kVK_ANSI_5: return 5
        case kVK_ANSI_6: return 6
        default: return nil
        }
    }
}

public struct HotkeyBinding: Codable, Equatable, Sendable {
    public var action: GlobalHotkeyAction
    public var combo: HotkeyCombo
    public var enabled: Bool

    public init(action: GlobalHotkeyAction, combo: HotkeyCombo, enabled: Bool) {
        self.action = action
        self.combo = combo
        self.enabled = enabled
    }
}

public struct HotkeyConflictHint: Equatable, Sendable {
    public let message: String
    public let suggestedCombo: HotkeyCombo?
    public let suggestionTitle: String?

    public init(message: String, suggestedCombo: HotkeyCombo?, suggestionTitle: String?) {
        self.message = message
        self.suggestedCombo = suggestedCombo
        self.suggestionTitle = suggestionTitle
    }
}

public final class HotkeySettingsStore {
    private enum Keys {
        static let bindings = "paneset.hotkeyBindings.v1"
        static let dragEnabled = "paneset.dragEnabled"
        static let dragModifier = "paneset.dragModifier"
        static let defaultGap = "paneset.defaultGap"
        static let defaultArrangement = "paneset.defaultArrangement"
        static let defaultCreateLiveGroup = "paneset.defaultCreateLiveGroup"
        static let showMenuBarIcon = "paneset.showMenuBarIcon"
        static let launchAtLogin = "paneset.launchAtLogin"
        static let themeMode = "paneset.themeMode"
        static let usePaperInLight = "paneset.usePaperInLight"
        static let backgroundTransparencyPercent = "paneset.backgroundTransparencyPercent"
    }

    public let userDefaults: UserDefaults
    public private(set) var bindings: [HotkeyBinding]
    public private(set) var dragEnabled: Bool
    public private(set) var dragModifier: DragModifierMask
    public private(set) var defaultGap: Int32
    public private(set) var defaultArrangement: ArrangementKind
    public private(set) var defaultCreateLiveGroup: Bool
    public private(set) var showMenuBarIcon: Bool
    public private(set) var launchAtLogin: Bool
    public private(set) var themeMode: ThemeMode
    public private(set) var usePaperInLight: Bool
    public private(set) var backgroundTransparencyPercent: Int

    public var onChange: (() -> Void)?

    public init(userDefaults: UserDefaults = .standard) {
        self.userDefaults = userDefaults

        if let data = userDefaults.data(forKey: Keys.bindings),
           let decoded = try? JSONDecoder().decode([HotkeyBinding].self, from: data)
        {
            self.bindings = Self.normalizeBindings(decoded)
        } else {
            self.bindings = Self.defaultBindings()
        }

        if userDefaults.object(forKey: Keys.dragEnabled) != nil {
            self.dragEnabled = userDefaults.bool(forKey: Keys.dragEnabled)
        } else {
            self.dragEnabled = true
        }

        if userDefaults.object(forKey: Keys.dragModifier) != nil {
            let raw = UInt8(clamping: userDefaults.integer(forKey: Keys.dragModifier))
            let mask = DragModifierMask(rawValue: raw)
            self.dragModifier = mask.isEmpty ? .defaultMask : mask
        } else {
            self.dragModifier = .defaultMask
        }

        if userDefaults.object(forKey: Keys.defaultGap) != nil {
            self.defaultGap = Self.clampGap(Int32(userDefaults.integer(forKey: Keys.defaultGap)))
        } else {
            self.defaultGap = LayoutCalculator.defaultGap
        }

        if let rawArr = userDefaults.string(forKey: Keys.defaultArrangement),
           let parsed = ArrangementKind(rawValue: rawArr)
        {
            self.defaultArrangement = parsed
        } else {
            self.defaultArrangement = .automatic
        }

        self.defaultCreateLiveGroup = userDefaults.bool(forKey: Keys.defaultCreateLiveGroup)

        if userDefaults.object(forKey: Keys.showMenuBarIcon) != nil {
            self.showMenuBarIcon = userDefaults.bool(forKey: Keys.showMenuBarIcon)
        } else {
            self.showMenuBarIcon = true
        }

        self.launchAtLogin = userDefaults.bool(forKey: Keys.launchAtLogin)

        if let rawTheme = userDefaults.string(forKey: Keys.themeMode),
           let parsedTheme = ThemeMode(rawValue: rawTheme)
        {
            self.themeMode = parsedTheme
        } else {
            self.themeMode = .system
        }

        self.usePaperInLight = userDefaults.bool(forKey: Keys.usePaperInLight)

        if userDefaults.object(forKey: Keys.backgroundTransparencyPercent) != nil {
            self.backgroundTransparencyPercent = Self.clampTransparency(
                userDefaults.integer(forKey: Keys.backgroundTransparencyPercent)
            )
        } else {
            self.backgroundTransparencyPercent = 0
        }
    }

    public static func defaultBindings() -> [HotkeyBinding] {
        GlobalHotkeyAction.allCases.map { action in
            HotkeyBinding(action: action, combo: action.defaultCombo, enabled: true)
        }
    }

    private static func normalizeBindings(_ raw: [HotkeyBinding]) -> [HotkeyBinding] {
        let byAction = Dictionary(uniqueKeysWithValues: raw.map { ($0.action, $0) })
        return GlobalHotkeyAction.allCases.map { action in
            byAction[action] ?? HotkeyBinding(action: action, combo: action.defaultCombo, enabled: true)
        }
    }

    private static func clampGap(_ gap: Int32) -> Int32 {
        min(48, max(0, gap))
    }

    private static func clampTransparency(_ value: Int) -> Int {
        min(60, max(0, value))
    }

    public func binding(for action: GlobalHotkeyAction) -> HotkeyBinding {
        bindings.first(where: { $0.action == action })
            ?? HotkeyBinding(action: action, combo: action.defaultCombo, enabled: true)
    }

    public func setCombo(_ combo: HotkeyCombo, for action: GlobalHotkeyAction) {
        if let idx = bindings.firstIndex(where: { $0.action == action }) {
            bindings[idx].combo = combo
            bindings[idx].enabled = true
        }
        persistBindings()
        onChange?()
    }

    public func setEnabled(_ enabled: Bool, for action: GlobalHotkeyAction) {
        if let idx = bindings.firstIndex(where: { $0.action == action }) {
            bindings[idx].enabled = enabled
        }
        persistBindings()
        onChange?()
    }

    public func setDragEnabled(_ enabled: Bool) {
        dragEnabled = enabled
        userDefaults.set(enabled, forKey: Keys.dragEnabled)
        onChange?()
    }

    public func setDragModifier(_ modifier: DragModifierMask) {
        guard !modifier.isEmpty else { return }
        dragModifier = modifier
        userDefaults.set(Int(modifier.rawValue), forKey: Keys.dragModifier)
        onChange?()
    }

    public func toggleDragModifierBit(_ bit: DragModifierMask) {
        var next = dragModifier
        if next.contains(bit) {
            next.remove(bit)
        } else {
            next.insert(bit)
        }
        guard !next.isEmpty else { return }
        setDragModifier(next)
    }

    public func setDefaultGap(_ gap: Int32) {
        let clamped = Self.clampGap(gap)
        defaultGap = clamped
        userDefaults.set(Int(clamped), forKey: Keys.defaultGap)
        onChange?()
    }

    public func setDefaultArrangement(_ kind: ArrangementKind) {
        defaultArrangement = kind
        userDefaults.set(kind.rawValue, forKey: Keys.defaultArrangement)
        onChange?()
    }

    public func setDefaultCreateLiveGroup(_ enabled: Bool) {
        defaultCreateLiveGroup = enabled
        userDefaults.set(enabled, forKey: Keys.defaultCreateLiveGroup)
        onChange?()
    }

    public func setShowMenuBarIcon(_ show: Bool) {
        showMenuBarIcon = show
        userDefaults.set(show, forKey: Keys.showMenuBarIcon)
        onChange?()
    }

    public func setLaunchAtLogin(_ enabled: Bool) {
        launchAtLogin = enabled
        userDefaults.set(enabled, forKey: Keys.launchAtLogin)
        onChange?()
    }

    public func setThemeMode(_ mode: ThemeMode) {
        themeMode = mode
        userDefaults.set(mode.rawValue, forKey: Keys.themeMode)
        onChange?()
    }

    public func setUsePaperInLight(_ enabled: Bool) {
        usePaperInLight = enabled
        userDefaults.set(enabled, forKey: Keys.usePaperInLight)
        onChange?()
    }

    public func setBackgroundTransparencyPercent(_ value: Int) {
        let clamped = Self.clampTransparency(value)
        backgroundTransparencyPercent = clamped
        userDefaults.set(clamped, forKey: Keys.backgroundTransparencyPercent)
        onChange?()
    }

    public func duplicateConflict(for action: GlobalHotkeyAction, combo: HotkeyCombo) -> GlobalHotkeyAction? {
        for item in bindings where item.action != action && item.enabled {
            if item.combo.keyCode == combo.keyCode && item.combo.carbonModifiers == combo.carbonModifiers {
                return item.action
            }
        }
        return nil
    }

    public func conflictHint(for action: GlobalHotkeyAction) -> HotkeyConflictHint? {
        let current = binding(for: action)
        guard current.enabled else { return nil }

        if let duplicate = duplicateConflict(for: action, combo: current.combo) {
            return HotkeyConflictHint(
                message: "与「\(duplicate.title)」快捷键重复",
                suggestedCombo: nil,
                suggestionTitle: nil
            )
        }

        if dragEnabled,
           !dragModifier.isEmpty,
           HotkeyCombo.digitValue(for: current.combo.keyCode) != nil,
           HotkeyCombo.dragModifierMask(from: current.combo.carbonModifiers) == dragModifier
        {
            return HotkeyConflictHint(
                message: "与拖动排布修饰键（\(dragModifier.compactLabel)）+ 1–6 模板切换键位重叠",
                suggestedCombo: nil,
                suggestionTitle: nil
            )
        }

        let isCtrlOptZ = current.combo.keyCode == UInt32(kVK_ANSI_Z)
            && current.combo.carbonModifiers == UInt32(controlKey | optionKey)
        let isCmdZ = current.combo.keyCode == UInt32(kVK_ANSI_Z)
            && current.combo.carbonModifiers == UInt32(cmdKey)
        if isCtrlOptZ || isCmdZ {
            let suggestion = HotkeyCombo(
                keyCode: UInt32(kVK_ANSI_Z),
                carbonModifiers: UInt32(controlKey | shiftKey)
            )
            return HotkeyConflictHint(
                message: "\(current.combo.compactDisplay) 可能与常见编辑软件冲突",
                suggestedCombo: suggestion,
                suggestionTitle: "改用 ⌃⇧Z"
            )
        }

        return nil
    }

    public func resetSectionDefaults(_ section: SettingsSection) {
        switch section {
        case .general:
            showMenuBarIcon = true
            launchAtLogin = false
            userDefaults.set(true, forKey: Keys.showMenuBarIcon)
            userDefaults.set(false, forKey: Keys.launchAtLogin)
        case .hotkeys:
            bindings = Self.defaultBindings()
            persistBindings()
            dragEnabled = true
            dragModifier = .defaultMask
            userDefaults.set(true, forKey: Keys.dragEnabled)
            userDefaults.set(Int(DragModifierMask.defaultMask.rawValue), forKey: Keys.dragModifier)
        case .arrangement:
            defaultArrangement = .automatic
            defaultGap = LayoutCalculator.defaultGap
            dragEnabled = true
            dragModifier = .defaultMask
            userDefaults.set(ArrangementKind.automatic.rawValue, forKey: Keys.defaultArrangement)
            userDefaults.set(Int(LayoutCalculator.defaultGap), forKey: Keys.defaultGap)
            userDefaults.set(true, forKey: Keys.dragEnabled)
            userDefaults.set(Int(DragModifierMask.defaultMask.rawValue), forKey: Keys.dragModifier)
        case .liveGroup:
            defaultCreateLiveGroup = false
            userDefaults.set(false, forKey: Keys.defaultCreateLiveGroup)
        case .appearance:
            themeMode = .system
            usePaperInLight = false
            backgroundTransparencyPercent = 0
            userDefaults.set(ThemeMode.system.rawValue, forKey: Keys.themeMode)
            userDefaults.set(false, forKey: Keys.usePaperInLight)
            userDefaults.set(0, forKey: Keys.backgroundTransparencyPercent)
        case .about:
            break
        }
        onChange?()
    }

    private func persistBindings() {
        if let encoded = try? JSONEncoder().encode(bindings) {
            userDefaults.set(encoded, forKey: Keys.bindings)
        }
    }
}
