import Carbon
import Foundation

public enum GlobalHotkeyAction: UInt32, CaseIterable, Codable, Sendable {
    case currentScreenSelect = 1
    case openOverview = 2
    case arrangeCurrentScreen = 3
    case arrangeMruTwo = 4
    case undoLastArrange = 5

    public var title: String {
        switch self {
        case .currentScreenSelect: return "本屏选窗"
        case .openOverview: return "打开窗口总览"
        case .arrangeCurrentScreen: return "排布当前屏幕"
        case .arrangeMruTwo: return "最近两窗并排"
        case .undoLastArrange: return "撤销上次排布"
        }
    }

    public var scopeDescription: String {
        switch self {
        case .currentScreenSelect:
            return "全局可用：仅列出当前屏幕的普通窗口，按字母键多选后回车排布。"
        case .openOverview:
            return "全局可用：跨屏列出全部普通窗口，支持搜索、换槽与创建活组。"
        case .arrangeCurrentScreen:
            return "全局可用：按默认布局直接排布当前屏幕上的全部普通窗口。"
        case .arrangeMruTwo:
            return "全局可用：将最近使用的两扇窗口并排至当前屏幕。"
        case .undoLastArrange:
            return "全局可用：恢复最近一次排布、拖动投放或活组换窗前的窗口位置。"
        }
    }

    public var keyCaps: [String] {
        switch self {
        case .currentScreenSelect: return ["⌃", "⇧", "2"]
        case .openOverview: return ["⌃", "⌥", "Space"]
        case .arrangeCurrentScreen: return ["⌃", "⇧", "1"]
        case .arrangeMruTwo: return ["⌃", "⌥", "2"]
        case .undoLastArrange: return ["⌃", "⌥", "Z"]
        }
    }

    public var keyCode: UInt32 {
        switch self {
        case .currentScreenSelect: return UInt32(kVK_ANSI_2)
        case .openOverview: return UInt32(kVK_Space)
        case .arrangeCurrentScreen: return UInt32(kVK_ANSI_1)
        case .arrangeMruTwo: return UInt32(kVK_ANSI_2)
        case .undoLastArrange: return UInt32(kVK_ANSI_Z)
        }
    }

    public var carbonModifiers: UInt32 {
        switch self {
        case .currentScreenSelect, .arrangeCurrentScreen:
            return UInt32(controlKey | shiftKey)
        case .openOverview, .arrangeMruTwo, .undoLastArrange:
            return UInt32(controlKey | optionKey)
        }
    }

    public var defaultCombo: HotkeyCombo {
        HotkeyCombo(
            keyCode: keyCode,
            carbonModifiers: carbonModifiers,
            keyCaps: keyCaps,
            displayString: keyCaps.joined(separator: " ")
        )
    }
}

public struct HotkeyRegistrationStatus: Equatable, Sendable {
    public let action: GlobalHotkeyAction
    public let registered: Bool
    public let disabled: Bool
    public let conflictReason: String?

    public init(
        action: GlobalHotkeyAction,
        registered: Bool,
        disabled: Bool = false,
        conflictReason: String? = nil
    ) {
        self.action = action
        self.registered = registered
        self.disabled = disabled
        self.conflictReason = conflictReason
    }
}

@MainActor
public final class GlobalHotkeyManager {
    private var hotKeyRefs: [GlobalHotkeyAction: EventHotKeyRef] = [:]
    private var eventHandlerRef: EventHandlerRef?
    public private(set) var statuses: [GlobalHotkeyAction: HotkeyRegistrationStatus] = [:]
    public var onAction: ((GlobalHotkeyAction) -> Void)?

    private static let signature: OSType = 0x50534554

    public init() {}

    deinit {
    }

    public func registerDefaults() -> [HotkeyRegistrationStatus] {
        register(HotkeySettingsStore.defaultBindings())
    }

    public func register(_ bindings: [HotkeyBinding]) -> [HotkeyRegistrationStatus] {
        unregisterAll()
        installHandlerIfNeeded()

        var seen: [String: GlobalHotkeyAction] = [:]
        var duplicateActions: [GlobalHotkeyAction: GlobalHotkeyAction] = [:]
        for binding in bindings where binding.enabled {
            let key = "\(binding.combo.keyCode):\(binding.combo.carbonModifiers)"
            if let existing = seen[key] {
                duplicateActions[binding.action] = existing
                duplicateActions[existing] = binding.action
            } else {
                seen[key] = binding.action
            }
        }

        var results: [HotkeyRegistrationStatus] = []
        for binding in bindings {
            let action = binding.action
            if !binding.enabled {
                let item = HotkeyRegistrationStatus(
                    action: action,
                    registered: false,
                    disabled: true,
                    conflictReason: "已禁用"
                )
                statuses[action] = item
                results.append(item)
                continue
            }

            if let conflictWith = duplicateActions[action] {
                let item = HotkeyRegistrationStatus(
                    action: action,
                    registered: false,
                    disabled: false,
                    conflictReason: "与「\(conflictWith.title)」快捷键重复"
                )
                statuses[action] = item
                results.append(item)
                continue
            }

            var ref: EventHotKeyRef?
            let hotKeyID = EventHotKeyID(signature: Self.signature, id: action.rawValue)
            let status = RegisterEventHotKey(
                binding.combo.keyCode,
                binding.combo.carbonModifiers,
                hotKeyID,
                GetApplicationEventTarget(),
                0,
                &ref
            )
            if status == noErr, let ref {
                hotKeyRefs[action] = ref
                let item = HotkeyRegistrationStatus(action: action, registered: true, disabled: false, conflictReason: nil)
                statuses[action] = item
                results.append(item)
            } else {
                let reason = "已被系统或其他应用占用（OSStatus \(status)）"
                let item = HotkeyRegistrationStatus(
                    action: action,
                    registered: false,
                    disabled: false,
                    conflictReason: reason
                )
                statuses[action] = item
                results.append(item)
            }
        }
        return results
    }

    public func unregisterAll() {
        for (_, ref) in hotKeyRefs {
            UnregisterEventHotKey(ref)
        }
        hotKeyRefs.removeAll()
        if let handler = eventHandlerRef {
            RemoveEventHandler(handler)
            eventHandlerRef = nil
        }
    }

    private func installHandlerIfNeeded() {
        guard eventHandlerRef == nil else { return }
        var eventType = EventTypeSpec(
            eventClass: OSType(kEventClassKeyboard),
            eventKind: UInt32(kEventHotKeyPressed)
        )
        let userData = Unmanaged.passUnretained(self).toOpaque()
        InstallEventHandler(
            GetApplicationEventTarget(),
            { _, event, userData in
                guard let event, let userData else { return OSStatus(eventNotHandledErr) }
                var hotKeyID = EventHotKeyID()
                let status = GetEventParameter(
                    event,
                    EventParamName(kEventParamDirectObject),
                    EventParamType(typeEventHotKeyID),
                    nil,
                    MemoryLayout<EventHotKeyID>.size,
                    nil,
                    &hotKeyID
                )
                guard status == noErr,
                      hotKeyID.signature == GlobalHotkeyManager.signature,
                      let action = GlobalHotkeyAction(rawValue: hotKeyID.id)
                else {
                    return OSStatus(eventNotHandledErr)
                }
                let manager = Unmanaged<GlobalHotkeyManager>.fromOpaque(userData).takeUnretainedValue()
                MainActor.assumeIsolated {
                    manager.onAction?(action)
                }
                return noErr
            },
            1,
            &eventType,
            userData,
            &eventHandlerRef
        )
    }
}
