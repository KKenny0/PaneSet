import Foundation
import ServiceManagement

public enum LoginItemRegistrationState: Equatable, Sendable {
    case notRegistered
    case enabled
    case requiresApproval
    case notFound
    case error(String)

    public var isSwitchOn: Bool {
        switch self {
        case .enabled, .requiresApproval:
            return true
        case .notRegistered, .notFound, .error:
            return false
        }
    }

    public var statusDescription: String {
        switch self {
        case .notRegistered:
            return "未开启（默认关闭，不会自动写入系统登录项）"
        case .enabled:
            return "已注册为登录启动项，下次登录自动在菜单栏就绪"
        case .requiresApproval:
            return "已提交注册，需在「系统设置 → 通用 → 登录项」中允许"
        case .notFound:
            return "当前未从签名应用包运行，无法写入系统登录项"
        case let .error(message):
            return "登录项操作未生效：\(message)"
        }
    }
}

public protocol LoginItemManaging: Sendable {
    func currentState() -> LoginItemRegistrationState
    func setEnabled(_ enabled: Bool) -> LoginItemRegistrationState
    func openSystemLoginItemsSettings()
}

public final class SystemLoginItemManager: LoginItemManaging {
    public init() {}

    public func currentState() -> LoginItemRegistrationState {
        Self.mapStatus(SMAppService.mainApp.status)
    }

    public func setEnabled(_ enabled: Bool) -> LoginItemRegistrationState {
        if enabled {
            do {
                try SMAppService.mainApp.register()
                return currentState()
            } catch {
                return .error(error.localizedDescription)
            }
        }

        let status = SMAppService.mainApp.status
        guard status == .enabled || status == .requiresApproval else {
            return .notRegistered
        }
        do {
            try SMAppService.mainApp.unregister()
            return currentState()
        } catch {
            return .error(error.localizedDescription)
        }
    }

    public func openSystemLoginItemsSettings() {
        SMAppService.openSystemSettingsLoginItems()
    }

    private static func mapStatus(_ status: SMAppService.Status) -> LoginItemRegistrationState {
        switch status {
        case .notRegistered:
            return .notRegistered
        case .enabled:
            return .enabled
        case .requiresApproval:
            return .requiresApproval
        case .notFound:
            return .notFound
        @unknown default:
            return .notRegistered
        }
    }
}
