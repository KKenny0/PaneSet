import Darwin
import Foundation

public enum PaneSetRPCError: Error, Equatable, Sendable, LocalizedError {
    case transport(String)
    case incomplete(reason: String, recoveredOverview: Overview?, recoveredStatus: DaemonStatus?)
    case protocolError(String)
    case daemon(code: String, message: String)

    public var errorDescription: String? {
        switch self {
        case let .transport(msg):
            return "无法连接 panesetd：\(msg)"
        case let .incomplete(reason, _, _):
            return "请求发出后未收到完整结果，已重读桌面状态（\(reason)）"
        case let .protocolError(msg):
            return "IPC 协议错误：\(msg)"
        case let .daemon(code, message):
            return "\(message) [\(code)]"
        }
    }
}

public protocol PaneSetRPCClientProtocol: Sendable {
    func ping() throws
    func status() throws -> DaemonStatus
    func stageCheck(allow: [WindowId]) throws -> StageCheck
    func stageEnter(allow: [WindowId]) throws -> StageStatus
    func stageStatus() throws -> StageStatus
    func stageRelease(windowId: WindowId) throws -> StageStatus
    func stageExit() throws -> StageStatus
    func prepareReview(windowIds: [WindowId], displayId: DisplayId?, layout: ArrangementKind, gap: Int32?) throws -> ReviewBundle
    func restoreReview(bundle: ReviewBundle) throws -> OperationReport
    func hudOverview() throws -> Overview
    func overview() throws -> Overview
    func listSnapshots() throws -> [SnapshotSummary]
    func arrange(windowIds: [WindowId], displayId: DisplayId?, kind: ArrangementKind, gap: Int32?) throws -> OperationReport
    func arrangeMru(count: Int, displayId: DisplayId?, kind: ArrangementKind, gap: Int32?) throws -> OperationReport
    func arrangeScreen(displayId: DisplayId?, kind: ArrangementKind, gap: Int32?, fallbackDisplay: DisplayId?) throws -> OperationReport
    func placeWindow(
        windowId: WindowId,
        displayId: DisplayId,
        template: ZoneTemplate,
        zoneIndex: Int,
        gap: Int32?,
        preDrag: PreDragSnapshot?
    ) throws -> OperationReport
    func undo(steps: Int) throws -> OperationReport
    func liveGroupCreate(windowIds: [WindowId], displayId: DisplayId?, kind: ArrangementKind, gap: Int32?) throws -> (OperationReport, LiveGroupInfo?)
    func liveGroupGet() throws -> LiveGroupInfo?
    func liveGroupResize(seamIndex: Int, ratioBps: UInt16, commit: Bool) throws -> (OperationReport, LiveGroupInfo?)
    func liveGroupSwap() throws -> (OperationReport, LiveGroupInfo?)
    func liveGroupReplace(
        guard: ReplacementGuard?,
        groupId: UInt64,
        targetId: WindowId,
        windowId: WindowId,
        preDrag: PreDragSnapshot?
    ) throws -> LiveGroupInfo?
    func liveGroupDissolve(restore: Bool) throws -> (OperationReport, LiveGroupInfo?)
    func liveGroupSyncScroll(enabled: Bool) throws -> LiveGroupInfo?
    func shutdown() throws
}

public final class UnixSocketClient: PaneSetRPCClientProtocol, @unchecked Sendable {
    public let socketPath: String
    public let timeoutSeconds: TimeInterval
    private let idLock = NSLock()
    private var nextRequestId: UInt64 = 1

    public init(socketPath: String, timeoutSeconds: TimeInterval = 2.0) {
        self.socketPath = socketPath
        self.timeoutSeconds = timeoutSeconds
    }

    public static func defaultSocketPath() -> String {
        "/tmp/paneset-\(getuid()).sock"
    }

    private func allocateId() -> UInt64 {
        idLock.lock()
        defer { idLock.unlock() }
        let id = nextRequestId
        nextRequestId += 1
        return id
    }

    public func send(_ command: RPCCommand) throws -> RPCResponsePayload {
        let reqId = allocateId()
        let request = RPCRequest(id: reqId, command: command)
        let encoded: Data
        do {
            var data = try JSONEncoder().encode(request)
            data.append(0x0A)
            encoded = data
        } catch {
            throw PaneSetRPCError.protocolError("请求编码失败：\(error.localizedDescription)")
        }

        let responseLine: Data
        do {
            responseLine = try roundTrip(payload: encoded)
        } catch let err as SocketStageError {
            switch err {
            case let .connectFailed(msg):
                throw PaneSetRPCError.transport(msg)
            case let .incompleteAfterWrite(msg):
                // Never blindly retry mutating requests after bytes were sent; read back state once.
                if command.isMutating {
                    let recoveredOverview = try? fetchOverviewWithoutRetry()
                    let recoveredStatus = recoveredOverview == nil ? (try? fetchStatusWithoutRetry()) : nil
                    throw PaneSetRPCError.incomplete(
                        reason: msg,
                        recoveredOverview: recoveredOverview,
                        recoveredStatus: recoveredStatus
                    )
                }
                throw PaneSetRPCError.incomplete(
                    reason: msg,
                    recoveredOverview: nil,
                    recoveredStatus: nil
                )
            }
        }

        let response: RPCResponse
        do {
            response = try JSONDecoder().decode(RPCResponse.self, from: responseLine)
        } catch {
            throw PaneSetRPCError.protocolError("响应解码失败：\(error.localizedDescription)")
        }

        guard response.id == reqId else {
            throw PaneSetRPCError.protocolError("响应编号 \(response.id) 与请求编号 \(reqId) 不一致")
        }

        switch response.payload {
        case let .ok(payload):
            return payload
        case let .err(err):
            throw PaneSetRPCError.daemon(code: err.code, message: err.message)
        }
    }

    private func fetchOverviewWithoutRetry() throws -> Overview {
        if case let .overview(view) = try send(.overview) {
            return view
        }
        throw PaneSetRPCError.protocolError("重读 overview 返回类型异常")
    }

    private func fetchStatusWithoutRetry() throws -> DaemonStatus {
        if case let .status(st) = try send(.status) {
            return st
        }
        throw PaneSetRPCError.protocolError("重读 status 返回类型异常")
    }

    public func ping() throws {
        guard case .pong = try send(.ping) else {
            throw PaneSetRPCError.protocolError("ping 返回非 pong 载荷")
        }
    }

    public func status() throws -> DaemonStatus {
        guard case let .status(status) = try send(.status) else {
            throw PaneSetRPCError.protocolError("status 返回类型异常")
        }
        return status
    }

    public func stageCheck(allow: [WindowId]) throws -> StageCheck {
        guard case let .stageCheck(check) = try send(.stageCheck(allow: allow)) else {
            throw PaneSetRPCError.protocolError("stage-check 返回类型异常")
        }
        return check
    }

    public func stageEnter(allow: [WindowId]) throws -> StageStatus {
        guard case let .stage(status) = try send(.stageEnter(allow: allow)) else {
            throw PaneSetRPCError.protocolError("stage-enter 返回类型异常")
        }
        return status
    }

    public func stageStatus() throws -> StageStatus {
        guard case let .stage(status) = try send(.stageStatus) else {
            throw PaneSetRPCError.protocolError("stage-status 返回类型异常")
        }
        return status
    }

    public func stageRelease(windowId: WindowId) throws -> StageStatus {
        guard case let .stage(status) = try send(.stageRelease(windowId: windowId)) else {
            throw PaneSetRPCError.protocolError("stage-release 返回类型异常")
        }
        return status
    }

    public func stageExit() throws -> StageStatus {
        guard case let .stage(status) = try send(.stageExit) else {
            throw PaneSetRPCError.protocolError("stage-exit 返回类型异常")
        }
        return status
    }

    public func prepareReview(
        windowIds: [WindowId],
        displayId: DisplayId?,
        layout: ArrangementKind,
        gap: Int32?
    ) throws -> ReviewBundle {
        guard case let .review(bundle) = try send(.prepareReview(
            windowIds: windowIds,
            displayId: displayId,
            layout: layout,
            gap: gap
        )) else {
            throw PaneSetRPCError.protocolError("prepare-review 返回类型异常")
        }
        return bundle
    }

    public func restoreReview(bundle: ReviewBundle) throws -> OperationReport {
        guard case let .operation(report) = try send(.restoreReview(bundle: bundle)) else {
            throw PaneSetRPCError.protocolError("restore-review 返回类型异常")
        }
        return report
    }

    public func hudOverview() throws -> Overview {
        do {
            guard case let .overview(view) = try send(.hudOverview) else {
                throw PaneSetRPCError.protocolError("hud-overview 返回类型异常")
            }
            return view
        } catch let PaneSetRPCError.daemon(code, _) where code == "invalid-request" {
            return try overview()
        }
    }

    public func overview() throws -> Overview {
        guard case let .overview(view) = try send(.overview) else {
            throw PaneSetRPCError.protocolError("overview 返回类型异常")
        }
        return view
    }

    public func listSnapshots() throws -> [SnapshotSummary] {
        guard case let .snapshots(list) = try send(.listSnapshots) else {
            throw PaneSetRPCError.protocolError("list-snapshots 返回类型异常")
        }
        return list
    }

    public func arrange(
        windowIds: [WindowId],
        displayId: DisplayId?,
        kind: ArrangementKind,
        gap: Int32?
    ) throws -> OperationReport {
        guard case let .operation(report) = try send(.arrange(
            windowIds: windowIds,
            displayId: displayId,
            kind: kind,
            gap: gap
        )) else {
            throw PaneSetRPCError.protocolError("arrange 返回类型异常")
        }
        return report
    }

    public func arrangeMru(
        count: Int,
        displayId: DisplayId?,
        kind: ArrangementKind,
        gap: Int32?
    ) throws -> OperationReport {
        guard case let .operation(report) = try send(.arrangeMru(
            count: count,
            displayId: displayId,
            kind: kind,
            gap: gap
        )) else {
            throw PaneSetRPCError.protocolError("arrange-mru 返回类型异常")
        }
        return report
    }

    public func arrangeScreen(
        displayId: DisplayId?,
        kind: ArrangementKind,
        gap: Int32?,
        fallbackDisplay: DisplayId?
    ) throws -> OperationReport {
        guard case let .operation(report) = try send(.arrangeScreen(
            displayId: displayId,
            kind: kind,
            gap: gap,
            fallbackDisplay: fallbackDisplay
        )) else {
            throw PaneSetRPCError.protocolError("arrange-screen 返回类型异常")
        }
        return report
    }

    public func placeWindow(
        windowId: WindowId,
        displayId: DisplayId,
        template: ZoneTemplate,
        zoneIndex: Int,
        gap: Int32?,
        preDrag: PreDragSnapshot?
    ) throws -> OperationReport {
        guard case let .operation(report) = try send(.placeWindow(
            windowId: windowId,
            displayId: displayId,
            template: template,
            zoneIndex: zoneIndex,
            gap: gap,
            preDrag: preDrag
        )) else {
            throw PaneSetRPCError.protocolError("place-window 返回类型异常")
        }
        return report
    }

    public func undo(steps: Int) throws -> OperationReport {
        guard case let .operation(report) = try send(.undo(steps: steps)) else {
            throw PaneSetRPCError.protocolError("undo 返回类型异常")
        }
        return report
    }

    public func liveGroupCreate(
        windowIds: [WindowId],
        displayId: DisplayId?,
        kind: ArrangementKind,
        gap: Int32?
    ) throws -> (OperationReport, LiveGroupInfo?) {
        guard case let .liveGroupOperation(report, group) = try send(.liveGroupCreate(
            windowIds: windowIds,
            displayId: displayId,
            kind: kind,
            gap: gap
        )) else {
            throw PaneSetRPCError.protocolError("live-group-create 返回类型异常")
        }
        return (report, group)
    }

    public func liveGroupGet() throws -> LiveGroupInfo? {
        guard case let .liveGroup(group) = try send(.liveGroupGet) else {
            throw PaneSetRPCError.protocolError("live-group-get 返回类型异常")
        }
        return group
    }

    public func liveGroupResize(
        seamIndex: Int,
        ratioBps: UInt16,
        commit: Bool
    ) throws -> (OperationReport, LiveGroupInfo?) {
        guard case let .liveGroupOperation(report, group) = try send(.liveGroupResize(
            seamIndex: seamIndex,
            ratioBps: ratioBps,
            commit: commit
        )) else {
            throw PaneSetRPCError.protocolError("live-group-resize 返回类型异常")
        }
        return (report, group)
    }

    public func liveGroupSwap() throws -> (OperationReport, LiveGroupInfo?) {
        guard case let .liveGroupOperation(report, group) = try send(.liveGroupSwap) else {
            throw PaneSetRPCError.protocolError("live-group-swap 返回类型异常")
        }
        return (report, group)
    }

    public func liveGroupReplace(
        guard replacementGuard: ReplacementGuard?,
        groupId: UInt64,
        targetId: WindowId,
        windowId: WindowId,
        preDrag: PreDragSnapshot?
    ) throws -> LiveGroupInfo? {
        guard case let .liveGroup(group) = try send(.liveGroupReplace(
            guard: replacementGuard,
            groupId: groupId,
            targetId: targetId,
            windowId: windowId,
            preDrag: preDrag
        )) else {
            throw PaneSetRPCError.protocolError("live-group-replace 返回类型异常")
        }
        return group
    }

    public func liveGroupDissolve(restore: Bool) throws -> (OperationReport, LiveGroupInfo?) {
        guard case let .liveGroupOperation(report, group) = try send(.liveGroupDissolve(restore: restore)) else {
            throw PaneSetRPCError.protocolError("live-group-dissolve 返回类型异常")
        }
        return (report, group)
    }

    public func liveGroupSyncScroll(enabled: Bool) throws -> LiveGroupInfo? {
        guard case let .liveGroup(group) = try send(.liveGroupSyncScroll(enabled: enabled)) else {
            throw PaneSetRPCError.protocolError("live-group-sync-scroll 返回类型异常")
        }
        return group
    }

    public func shutdown() throws {
        guard case .ack = try send(.shutdown) else {
            throw PaneSetRPCError.protocolError("shutdown 返回类型异常")
        }
    }

    private enum SocketStageError: Error {
        case connectFailed(String)
        case incompleteAfterWrite(String)
    }

    private func roundTrip(payload: Data) throws -> Data {
        let fd = socket(AF_UNIX, SOCK_STREAM, 0)
        guard fd >= 0 else {
            throw SocketStageError.connectFailed(String(cString: strerror(errno)))
        }
        defer { _ = Darwin.close(fd) }

        var noSigPipe: Int32 = 1
        _ = setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &noSigPipe, socklen_t(MemoryLayout<Int32>.size))

        let sec = Int(timeoutSeconds)
        let usec = Int32((timeoutSeconds - Double(sec)) * 1_000_000)
        var tv = timeval(tv_sec: sec, tv_usec: usec)
        _ = setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &tv, socklen_t(MemoryLayout<timeval>.size))
        _ = setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &tv, socklen_t(MemoryLayout<timeval>.size))

        var addr = sockaddr_un()
        addr.sun_family = sa_family_t(AF_UNIX)
        let pathBytes = socketPath.utf8CString
        let maxLen = MemoryLayout.size(ofValue: addr.sun_path)
        guard pathBytes.count <= maxLen else {
            throw SocketStageError.connectFailed("Unix socket 路径过长：\(socketPath)")
        }
        withUnsafeMutablePointer(to: &addr.sun_path) { ptr in
            ptr.withMemoryRebound(to: CChar.self, capacity: maxLen) { dest in
                for i in 0..<pathBytes.count {
                    dest[i] = pathBytes[i]
                }
            }
        }

        let addrLen = socklen_t(MemoryLayout<sockaddr_un>.size)
        let connectResult = withUnsafePointer(to: &addr) { ptr in
            ptr.withMemoryRebound(to: sockaddr.self, capacity: 1) { sockPtr in
                Darwin.connect(fd, sockPtr, addrLen)
            }
        }
        guard connectResult == 0 else {
            throw SocketStageError.connectFailed(String(cString: strerror(errno)))
        }

        try payload.withUnsafeBytes { rawBuf in
            guard let base = rawBuf.baseAddress else { return }
            var totalSent = 0
            while totalSent < payload.count {
                let n = Darwin.write(fd, base.advanced(by: totalSent), payload.count - totalSent)
                if n > 0 {
                    totalSent += n
                } else if n < 0 && errno == EINTR {
                    continue
                } else {
                    let msg = String(cString: strerror(errno))
                    if totalSent == 0 {
                        throw SocketStageError.connectFailed(msg)
                    } else {
                        throw SocketStageError.incompleteAfterWrite("写入中断：\(msg)")
                    }
                }
            }
        }

        var response = Data()
        var chunk = [UInt8](repeating: 0, count: 4096)
        while true {
            let n = Darwin.read(fd, &chunk, chunk.count)
            if n > 0 {
                if let nlIdx = chunk[0..<n].firstIndex(of: 0x0A) {
                    response.append(contentsOf: chunk[0..<nlIdx])
                    return response
                }
                response.append(contentsOf: chunk[0..<n])
            } else if n == 0 {
                throw SocketStageError.incompleteAfterWrite("对端提前关闭连接")
            } else if errno == EINTR {
                continue
            } else {
                throw SocketStageError.incompleteAfterWrite(String(cString: strerror(errno)))
            }
        }
    }
}
