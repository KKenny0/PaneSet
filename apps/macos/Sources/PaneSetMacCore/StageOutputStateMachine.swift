import Foundation

public enum StageBlackoutReason: Equatable, Sendable {
    case permissionDenied
    case streamStopped(detail: String)
    case daemonDisconnected
    case windowClosedOrIdentityChanged
    case shareableWindowMissing

    public var statusMessage: String {
        switch self {
        case .permissionDenied:
            return "屏幕录制权限未授予或已被撤销，演示输出已暂停并切换为纯黑画面（#000000）。"
        case let .streamStopped(detail):
            if detail.isEmpty {
                return "窗口采集流已停止，演示输出已暂停并切换为纯黑画面（#000000）。"
            }
            return "窗口采集流已停止（\(detail)），演示输出已暂停并切换为纯黑画面（#000000）。"
        case .daemonDisconnected:
            return "与 panesetd 守护进程断开连接，演示输出已暂停并切换为纯黑画面（#000000）。"
        case .windowClosedOrIdentityChanged:
            return "目标演示窗口已关闭、重建或身份发生变化，演示输出已暂停并切换为纯黑画面（#000000）。"
        case .shareableWindowMissing:
            return "未找到与已校验身份匹配的可采集窗口，演示输出已暂停并切换为纯黑画面（#000000）。"
        }
    }

    public var requiresPermissionAction: Bool {
        if case .permissionDenied = self {
            return true
        }
        return false
    }
}

public enum StageOutputRenderMode: Equatable, Sendable {
    case idle
    case awaitingFirstFrame(source: StageSource, sessionEpoch: UInt64)
    case streaming(source: StageSource, sessionEpoch: UInt64, frameCount: UInt64)
    case blackout(source: StageSource?, reason: StageBlackoutReason, sessionEpoch: UInt64)
}

public struct StageOutputStateMachine: Equatable, Sendable {
    public private(set) var mode: StageOutputRenderMode
    public private(set) var sessionEpoch: UInt64
    public private(set) var availableSources: [StageSource]
    public private(set) var activeSourceIndex: Int?

    public init(
        mode: StageOutputRenderMode = .idle,
        sessionEpoch: UInt64 = 0,
        availableSources: [StageSource] = [],
        activeSourceIndex: Int? = nil
    ) {
        self.mode = mode
        self.sessionEpoch = sessionEpoch
        self.availableSources = availableSources
        self.activeSourceIndex = activeSourceIndex
    }

    public var backgroundRGB: (UInt8, UInt8, UInt8) {
        (0, 0, 0)
    }

    public var hasVisibleFrame: Bool {
        if case .streaming = mode {
            return true
        }
        return false
    }

    public var shouldClearFrameContentsImmediately: Bool {
        !hasVisibleFrame
    }

    public var shouldStopCapturePipeline: Bool {
        switch mode {
        case .idle, .blackout:
            return true
        case .awaitingFirstFrame, .streaming:
            return false
        }
    }

    public var canSwitchSource: Bool {
        switch mode {
        case .idle:
            return false
        case .blackout(_, .daemonDisconnected, _):
            return false
        case .awaitingFirstFrame, .streaming, .blackout:
            return !availableSources.isEmpty
        }
    }

    public var activeSource: StageSource? {
        switch mode {
        case .idle:
            return nil
        case let .awaitingFirstFrame(source, _),
             let .streaming(source, _, _):
            return source
        case let .blackout(source, _, _):
            return source
        }
    }

    public var blackoutReason: StageBlackoutReason? {
        if case let .blackout(_, reason, _) = mode {
            return reason
        }
        return nil
    }

    public mutating func beginSession(source: StageSource, screenCaptureAuthorized: Bool) {
        beginSession(sources: [source], activeIndex: 0, screenCaptureAuthorized: screenCaptureAuthorized)
    }

    public mutating func beginSession(
        sources: [StageSource],
        activeIndex: Int = 0,
        screenCaptureAuthorized: Bool
    ) {
        guard !sources.isEmpty else {
            availableSources = []
            activeSourceIndex = nil
            mode = .idle
            return
        }
        availableSources = sources
        let clampedIndex = min(max(0, activeIndex), sources.count - 1)
        activeSourceIndex = clampedIndex
        activateSource(sources[clampedIndex], screenCaptureAuthorized: screenCaptureAuthorized)
    }

    @discardableResult
    public mutating func switchSource(to index: Int, screenCaptureAuthorized: Bool) -> StageSource? {
        guard canSwitchSource, index >= 0, index < availableSources.count else {
            return nil
        }
        activeSourceIndex = index
        let target = availableSources[index]
        activateSource(target, screenCaptureAuthorized: screenCaptureAuthorized)
        return target
    }

    private mutating func activateSource(_ source: StageSource, screenCaptureAuthorized: Bool) {
        sessionEpoch &+= 1
        if sessionEpoch == 0 {
            sessionEpoch = 1
        }
        if !screenCaptureAuthorized {
            mode = .blackout(source: source, reason: .permissionDenied, sessionEpoch: sessionEpoch)
            return
        }
        if source.token == 0
            || source.identity.generation == 0
            || source.identity.instanceToken != source.token
        {
            mode = .blackout(
                source: source,
                reason: .windowClosedOrIdentityChanged,
                sessionEpoch: sessionEpoch
            )
            return
        }
        mode = .awaitingFirstFrame(source: source, sessionEpoch: sessionEpoch)
    }

    @discardableResult
    public mutating func validateShareableWindow(
        windowId: WindowId,
        ownerPID: UInt32,
        sessionEpoch: UInt64
    ) -> Bool {
        let source: StageSource
        let currentEpoch: UInt64
        switch mode {
        case let .awaitingFirstFrame(s, e), let .streaming(s, e, _):
            source = s
            currentEpoch = e
        case .idle, .blackout:
            return false
        }
        guard sessionEpoch == currentEpoch else {
            return false
        }
        if windowId == source.identity.id && ownerPID == source.identity.pid {
            return true
        }
        mode = .blackout(
            source: source,
            reason: .shareableWindowMissing,
            sessionEpoch: currentEpoch
        )
        return false
    }

    public mutating func reportShareableWindowMissing(sessionEpoch: UInt64) {
        switch mode {
        case let .awaitingFirstFrame(source, currentEpoch),
             let .streaming(source, currentEpoch, _):
            guard sessionEpoch == currentEpoch else { return }
            mode = .blackout(
                source: source,
                reason: .shareableWindowMissing,
                sessionEpoch: currentEpoch
            )
        case .idle, .blackout:
            return
        }
    }

    @discardableResult
    public mutating func acceptFrame(
        windowId: WindowId,
        instanceToken: UInt64,
        sessionEpoch: UInt64,
        screenCaptureAuthorized: Bool
    ) -> Bool {
        switch mode {
        case .idle, .blackout:
            return false
        case let .awaitingFirstFrame(source, currentEpoch):
            if !screenCaptureAuthorized {
                mode = .blackout(
                    source: source,
                    reason: .permissionDenied,
                    sessionEpoch: currentEpoch
                )
                return false
            }
            guard sessionEpoch == currentEpoch,
                  windowId == source.identity.id,
                  instanceToken == source.token,
                  source.identity.instanceToken == source.token
            else {
                return false
            }
            mode = .streaming(source: source, sessionEpoch: currentEpoch, frameCount: 1)
            return true
        case let .streaming(source, currentEpoch, frameCount):
            if !screenCaptureAuthorized {
                mode = .blackout(
                    source: source,
                    reason: .permissionDenied,
                    sessionEpoch: currentEpoch
                )
                return false
            }
            guard sessionEpoch == currentEpoch,
                  windowId == source.identity.id,
                  instanceToken == source.token,
                  source.identity.instanceToken == source.token
            else {
                return false
            }
            mode = .streaming(
                source: source,
                sessionEpoch: currentEpoch,
                frameCount: frameCount &+ 1
            )
            return true
        }
    }

    public mutating func reconcileScreenCapturePermission(authorized: Bool) {
        guard !authorized else { return }
        switch mode {
        case .idle:
            return
        case let .awaitingFirstFrame(source, epoch),
             let .streaming(source, epoch, _):
            mode = .blackout(source: source, reason: .permissionDenied, sessionEpoch: epoch)
        case let .blackout(source, _, epoch):
            mode = .blackout(source: source, reason: .permissionDenied, sessionEpoch: epoch)
        }
    }

    public mutating func handleStreamError(_ detail: String) {
        switch mode {
        case .idle:
            return
        case let .awaitingFirstFrame(source, epoch),
             let .streaming(source, epoch, _):
            mode = .blackout(
                source: source,
                reason: .streamStopped(detail: detail),
                sessionEpoch: epoch
            )
        case let .blackout(source, _, epoch):
            mode = .blackout(
                source: source,
                reason: .streamStopped(detail: detail),
                sessionEpoch: epoch
            )
        }
    }

    public mutating func handleDaemonDisconnected() {
        availableSources = []
        activeSourceIndex = nil
        switch mode {
        case .idle:
            return
        case let .awaitingFirstFrame(source, epoch),
             let .streaming(source, epoch, _):
            mode = .blackout(source: source, reason: .daemonDisconnected, sessionEpoch: epoch)
        case let .blackout(source, _, epoch):
            mode = .blackout(source: source, reason: .daemonDisconnected, sessionEpoch: epoch)
        }
    }

    public mutating func reconcileDaemonStageStatus(_ status: StageStatus) {
        if status.phase == .idle {
            availableSources = []
            activeSourceIndex = nil
            mode = .idle
            return
        }
        availableSources = status.sources
        switch mode {
        case .idle:
            return
        case let .awaitingFirstFrame(source, epoch),
             let .streaming(source, epoch, _):
            if status.phase == .active,
               let matchedIndex = status.sources.firstIndex(where: {
                   $0.identity == source.identity && $0.token == source.token
               })
            {
                activeSourceIndex = matchedIndex
            } else {
                // Why: never silently jump to another window if the active source disappears.
                activeSourceIndex = nil
                mode = .blackout(
                    source: source,
                    reason: .windowClosedOrIdentityChanged,
                    sessionEpoch: epoch
                )
            }
        case let .blackout(source, reason, epoch):
            if status.phase == .active,
               let src = source,
               let matchedIndex = status.sources.firstIndex(where: {
                   $0.identity == src.identity && $0.token == src.token
               })
            {
                activeSourceIndex = matchedIndex
            } else {
                activeSourceIndex = nil
                if reason != .permissionDenied {
                    mode = .blackout(
                        source: source,
                        reason: .windowClosedOrIdentityChanged,
                        sessionEpoch: epoch
                    )
                }
            }
        }
    }

    public mutating func stopSession() {
        availableSources = []
        activeSourceIndex = nil
        mode = .idle
    }
}
