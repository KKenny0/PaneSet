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
}

public struct HotkeyRegistrationStatus: Equatable, Sendable {
    public let action: GlobalHotkeyAction
    public let registered: Bool
    public let conflictReason: String?

    public init(action: GlobalHotkeyAction, registered: Bool, conflictReason: String? = nil) {
        self.action = action
        self.registered = registered
        self.conflictReason = conflictReason
    }
}

@MainActor
public final class GlobalHotkeyManager {
    private var hotKeyRefs: [GlobalHotkeyAction: EventHotKeyRef] = [:]
    private var eventHandlerRef: EventHandlerRef?
    public private(set) var statuses: [GlobalHotkeyAction: HotkeyRegistrationStatus] = [:]
    public var onAction: ((GlobalHotkeyAction) -> Void)?

    private static let signature: OSType = 0x50534554 // 'PSET'

    public init() {}

    deinit {
        // Explicit unregister is expected on main thread via unregisterAll().
    }

    public func registerDefaults() -> [HotkeyRegistrationStatus] {
        unregisterAll()
        installHandlerIfNeeded()

        var results: [HotkeyRegistrationStatus] = []
        for action in GlobalHotkeyAction.allCases {
            var ref: EventHotKeyRef?
            let hotKeyID = EventHotKeyID(signature: Self.signature, id: action.rawValue)
            let status = RegisterEventHotKey(
                action.keyCode,
                action.carbonModifiers,
                hotKeyID,
                GetApplicationEventTarget(),
                0,
                &ref
            )
            if status == noErr, let ref {
                hotKeyRefs[action] = ref
                let item = HotkeyRegistrationStatus(action: action, registered: true)
                statuses[action] = item
                results.append(item)
            } else {
                let reason = "已被系统或其他应用占用（OSStatus \(status)）"
                let item = HotkeyRegistrationStatus(action: action, registered: false, conflictReason: reason)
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
