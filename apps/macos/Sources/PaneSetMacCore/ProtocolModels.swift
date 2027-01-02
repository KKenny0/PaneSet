import Foundation

public struct Rect: Codable, Equatable, Hashable, Sendable {
    public var x: Int32
    public var y: Int32
    public var width: Int32
    public var height: Int32

    public init(x: Int32, y: Int32, width: Int32, height: Int32) {
        self.x = x
        self.y = y
        self.width = width
        self.height = height
    }

    public var right: Int64 { Int64(x) + Int64(width) }
    public var bottom: Int64 { Int64(y) + Int64(height) }

    public func contains(_ point: Point) -> Bool {
        guard width > 0, height > 0 else { return false }
        let px = Int64(point.x)
        let py = Int64(point.y)
        return px >= Int64(x) && py >= Int64(y) && px < right && py < bottom
    }
}

public struct Point: Codable, Equatable, Hashable, Sendable {
    public var x: Int32
    public var y: Int32

    public init(x: Int32, y: Int32) {
        self.x = x
        self.y = y
    }
}

public typealias DisplayId = UInt64
public typealias WindowId = UInt64

public struct DisplayArea: Codable, Equatable, Sendable {
    public var id: DisplayId
    public var name: String
    public var workArea: Rect
    public var bounds: Rect
    public var scaleFactor: Double
    public var isPrimary: Bool

    public init(
        id: DisplayId,
        name: String,
        workArea: Rect,
        bounds: Rect,
        scaleFactor: Double,
        isPrimary: Bool
    ) {
        self.id = id
        self.name = name
        self.workArea = workArea
        self.bounds = bounds
        self.scaleFactor = scaleFactor
        self.isPrimary = isPrimary
    }

    enum CodingKeys: String, CodingKey {
        case id
        case name
        case workArea = "work_area"
        case bounds
        case scaleFactor = "scale_factor"
        case isPrimary = "is_primary"
    }
}

public struct WindowIdentity: Codable, Equatable, Hashable, Sendable {
    public var id: WindowId
    public var pid: UInt32
    public var threadId: UInt32
    public var startedTicks: Int64
    public var className: String
    public var generation: UInt64

    public init(
        id: WindowId,
        pid: UInt32,
        threadId: UInt32,
        startedTicks: Int64,
        className: String,
        generation: UInt64
    ) {
        self.id = id
        self.pid = pid
        self.threadId = threadId
        self.startedTicks = startedTicks
        self.className = className
        self.generation = generation
    }

    public var instanceToken: UInt64 {
        let offsetBasis: UInt64 = 0xcbf29ce484222325
        let prime: UInt64 = 0x100000001b3
        var hash = offsetBasis

        func feed(_ bytes: [UInt8]) {
            for byte in bytes {
                hash ^= UInt64(byte)
                hash = hash &* prime
            }
        }

        func feedLE<T: FixedWidthInteger>(_ value: T) {
            var le = value.littleEndian
            withUnsafeBytes(of: &le) { raw in
                for byte in raw {
                    hash ^= UInt64(byte)
                    hash = hash &* prime
                }
            }
        }

        feedLE(id)
        feedLE(pid)
        feedLE(threadId)
        feedLE(startedTicks)
        feed(Array(className.utf8))
        feed([0xff])
        feedLE(generation)

        return hash == 0 ? 1 : hash
    }

    enum CodingKeys: String, CodingKey {
        case id
        case pid
        case threadId = "thread_id"
        case startedTicks = "started_ticks"
        case className = "class_name"
        case generation
    }
}

public struct WindowInfo: Codable, Equatable, Sendable {
    public var identity: WindowIdentity
    public var appName: String
    public var title: String
    public var bounds: Rect
    public var normalBounds: Rect?
    public var displayId: DisplayId
    public var maximized: Bool
    public var minimized: Bool
    public var elevated: Bool
    public var hiddenByPaneset: Bool

    public init(
        identity: WindowIdentity,
        appName: String,
        title: String,
        bounds: Rect,
        normalBounds: Rect? = nil,
        displayId: DisplayId,
        maximized: Bool = false,
        minimized: Bool = false,
        elevated: Bool = false,
        hiddenByPaneset: Bool = false
    ) {
        self.identity = identity
        self.appName = appName
        self.title = title
        self.bounds = bounds
        self.normalBounds = normalBounds
        self.displayId = displayId
        self.maximized = maximized
        self.minimized = minimized
        self.elevated = elevated
        self.hiddenByPaneset = hiddenByPaneset
    }

    public var id: WindowId { identity.id }

    enum CodingKeys: String, CodingKey {
        case identity
        case appName = "app_name"
        case title
        case bounds
        case normalBounds = "normal_bounds"
        case displayId = "display_id"
        case maximized
        case minimized
        case elevated
        case hiddenByPaneset = "hidden_by_paneset"
    }
}

public enum ArrangementKind: String, Codable, Equatable, CaseIterable, Sendable {
    case automatic = "automatic"
    case columns = "columns"
    case mainAndOthers = "main-and-others"
    case grid = "grid"

    public var displayName: String {
        switch self {
        case .automatic: return "自动"
        case .columns: return "等分"
        case .mainAndOthers: return "主辅"
        case .grid: return "网格"
        }
    }
}

public enum ZoneTemplate: String, Codable, Equatable, CaseIterable, Hashable, Sendable {
    case twoColumns = "two-columns"
    case threeColumns = "three-columns"
    case mainAndSide = "main-and-side"
    case sideAndMain = "side-and-main"
    case twoRows = "two-rows"
    case grid = "grid"

    public static let catalogOrder: [ZoneTemplate] = [
        .twoColumns,
        .mainAndSide,
        .grid,
        .threeColumns,
        .twoRows,
        .sideAndMain,
    ]

    public var label: String {
        switch self {
        case .twoColumns: return "两列"
        case .threeColumns: return "三列"
        case .mainAndSide: return "主辅"
        case .sideAndMain: return "辅主"
        case .twoRows: return "上下"
        case .grid: return "网格"
        }
    }

    public var catalogNumber: Int {
        (Self.catalogOrder.firstIndex(of: self) ?? 0) + 1
    }

    public func stepped(by steps: Int) -> ZoneTemplate {
        let count = Self.catalogOrder.count
        let idx = Self.catalogOrder.firstIndex(of: self) ?? 0
        let next = ((idx + steps) % count + count) % count
        return Self.catalogOrder[next]
    }
}

public struct PreDragSnapshot: Codable, Equatable, Sendable {
    public var bounds: Rect
    public var normalBounds: Rect?
    public var displayId: DisplayId
    public var maximized: Bool

    public init(bounds: Rect, normalBounds: Rect?, displayId: DisplayId, maximized: Bool) {
        self.bounds = bounds
        self.normalBounds = normalBounds
        self.displayId = displayId
        self.maximized = maximized
    }

    enum CodingKeys: String, CodingKey {
        case bounds
        case normalBounds = "normal_bounds"
        case displayId = "display_id"
        case maximized
    }
}

public struct ReplacementGuard: Codable, Equatable, Sendable {
    public var sourceInstance: UInt64
    public var targetInstance: UInt64
    public var targetBounds: Rect

    public init(sourceInstance: UInt64, targetInstance: UInt64, targetBounds: Rect) {
        self.sourceInstance = sourceInstance
        self.targetInstance = targetInstance
        self.targetBounds = targetBounds
    }

    enum CodingKeys: String, CodingKey {
        case sourceInstance = "source_instance"
        case targetInstance = "target_instance"
        case targetBounds = "target_bounds"
    }
}

public enum SnapshotKind: String, Codable, Equatable, Sendable {
    case arrange = "arrange"
    case singleDrop = "single-drop"
    case mruPair = "mru-pair"
    case liveGroup = "live-group"
    case stage = "stage"
}

public struct SnapshotSummary: Codable, Equatable, Sendable {
    public var id: UInt64
    public var createdUnixMs: UInt64
    public var label: String
    public var kind: SnapshotKind
    public var windowCount: Int

    public init(
        id: UInt64,
        createdUnixMs: UInt64,
        label: String,
        kind: SnapshotKind,
        windowCount: Int
    ) {
        self.id = id
        self.createdUnixMs = createdUnixMs
        self.label = label
        self.kind = kind
        self.windowCount = windowCount
    }

    enum CodingKeys: String, CodingKey {
        case id
        case createdUnixMs = "created_unix_ms"
        case label
        case kind
        case windowCount = "window_count"
    }
}

public struct PlatformCapabilities: Codable, Equatable, Sendable {
    public var os: String
    public var accessibilityTrusted: Bool
    public var cloakSupported: Bool
    public var notes: [String]

    enum CodingKeys: String, CodingKey {
        case os
        case accessibilityTrusted = "accessibility_trusted"
        case cloakSupported = "cloak_supported"
        case notes
    }
}

public struct DaemonStatus: Codable, Equatable, Sendable {
    public var version: String
    public var pid: UInt32
    public var uptimeMs: UInt64
    public var displayCount: Int
    public var windowCount: Int
    public var snapshotCount: Int
    public var hiddenCount: Int
    public var watchdogReady: Bool
    public var capabilities: PlatformCapabilities

    enum CodingKeys: String, CodingKey {
        case version
        case pid
        case uptimeMs = "uptime_ms"
        case displayCount = "display_count"
        case windowCount = "window_count"
        case snapshotCount = "snapshot_count"
        case hiddenCount = "hidden_count"
        case watchdogReady = "watchdog_ready"
        case capabilities
    }
}

public struct StageCheck: Codable, Equatable, Sendable {
    public var allowed: [WindowId]
    public var hideCandidates: [WindowId]
    public var elevated: [WindowId]
    public var unavailable: [WindowId]
    public var watchdogReady: Bool

    public init(
        allowed: [WindowId],
        hideCandidates: [WindowId],
        elevated: [WindowId],
        unavailable: [WindowId],
        watchdogReady: Bool
    ) {
        self.allowed = allowed
        self.hideCandidates = hideCandidates
        self.elevated = elevated
        self.unavailable = unavailable
        self.watchdogReady = watchdogReady
    }

    enum CodingKeys: String, CodingKey {
        case allowed
        case hideCandidates = "hide_candidates"
        case elevated
        case unavailable
        case watchdogReady = "watchdog_ready"
    }
}

public enum StagePhase: String, Codable, Equatable, Sendable {
    case idle = "idle"
    case active = "active"
    case recoveryPending = "recovery-pending"
}

public struct StageSource: Codable, Equatable, Hashable, Sendable {
    public var identity: WindowIdentity
    public var token: UInt64

    public init(identity: WindowIdentity, token: UInt64) {
        self.identity = identity
        self.token = token
    }
}

public struct StageStatus: Codable, Equatable, Sendable {
    public var sources: [StageSource]
    public var phase: StagePhase
    public var allowed: [WindowId]
    public var hidden: [WindowId]
    public var blocked: [WindowId]

    public init(
        sources: [StageSource],
        phase: StagePhase,
        allowed: [WindowId],
        hidden: [WindowId],
        blocked: [WindowId]
    ) {
        self.sources = sources
        self.phase = phase
        self.allowed = allowed
        self.hidden = hidden
        self.blocked = blocked
    }

    enum CodingKeys: String, CodingKey {
        case sources
        case phase
        case allowed
        case hidden
        case blocked
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.sources = try container.decodeIfPresent([StageSource].self, forKey: .sources) ?? []
        self.phase = try container.decode(StagePhase.self, forKey: .phase)
        self.allowed = try container.decode([WindowId].self, forKey: .allowed)
        self.hidden = try container.decode([WindowId].self, forKey: .hidden)
        self.blocked = try container.decodeIfPresent([WindowId].self, forKey: .blocked) ?? []
    }
}

public struct ReviewWindow: Codable, Equatable, Sendable {
    public var identity: WindowIdentity
    public var instance: UInt64?

    public init(identity: WindowIdentity, instance: UInt64?) {
        self.identity = identity
        self.instance = instance
    }

    // Why: Rust ReviewWindow uses #[serde(flatten)] on identity under ReviewBundle's #[serde(deny_unknown_fields)].
    private enum CodingKeys: String, CodingKey {
        case id
        case pid
        case threadId = "thread_id"
        case startedTicks = "started_ticks"
        case className = "class_name"
        case generation
        case instance
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        let id = try container.decode(WindowId.self, forKey: .id)
        let pid = try container.decode(UInt32.self, forKey: .pid)
        let threadId = try container.decode(UInt32.self, forKey: .threadId)
        let startedTicks = try container.decode(Int64.self, forKey: .startedTicks)
        let className = try container.decode(String.self, forKey: .className)
        let generation = try container.decode(UInt64.self, forKey: .generation)
        self.identity = WindowIdentity(
            id: id,
            pid: pid,
            threadId: threadId,
            startedTicks: startedTicks,
            className: className,
            generation: generation
        )
        self.instance = try container.decodeIfPresent(UInt64.self, forKey: .instance)
    }

    public func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(identity.id, forKey: .id)
        try container.encode(identity.pid, forKey: .pid)
        try container.encode(identity.threadId, forKey: .threadId)
        try container.encode(identity.startedTicks, forKey: .startedTicks)
        try container.encode(identity.className, forKey: .className)
        try container.encode(identity.generation, forKey: .generation)
        try container.encodeIfPresent(instance, forKey: .instance)
    }
}

public struct ReviewBundle: Codable, Equatable, Sendable {
    public var version: UInt32
    public var windows: [ReviewWindow]
    public var displayId: DisplayId
    public var displayName: String
    public var layout: ArrangementKind
    public var gap: Int32?

    public init(
        version: UInt32,
        windows: [ReviewWindow],
        displayId: DisplayId,
        displayName: String,
        layout: ArrangementKind,
        gap: Int32?
    ) {
        self.version = version
        self.windows = windows
        self.displayId = displayId
        self.displayName = displayName
        self.layout = layout
        self.gap = gap
    }

    enum CodingKeys: String, CodingKey {
        case version
        case windows
        case displayId = "display_id"
        case displayName = "display_name"
        case layout
        case gap
    }
}

public struct LiveGroupSeam: Codable, Equatable, Sendable {
    public var index: Int
    public var x: Int32
    public var y: Int32
    public var height: Int32
    public var ratioBps: UInt16
    public var leftWidth: Int32
    public var rightWidth: Int32
    public var detentLabel: String?

    public init(
        index: Int,
        x: Int32,
        y: Int32,
        height: Int32,
        ratioBps: UInt16,
        leftWidth: Int32,
        rightWidth: Int32,
        detentLabel: String?
    ) {
        self.index = index
        self.x = x
        self.y = y
        self.height = height
        self.ratioBps = ratioBps
        self.leftWidth = leftWidth
        self.rightWidth = rightWidth
        self.detentLabel = detentLabel
    }

    enum CodingKeys: String, CodingKey {
        case index
        case x
        case y
        case height
        case ratioBps = "ratio_bps"
        case leftWidth = "left_width"
        case rightWidth = "right_width"
        case detentLabel = "detent_label"
    }
}

public struct LiveGroupInfo: Codable, Equatable, Sendable {
    public var id: UInt64
    public var displayId: DisplayId
    public var workArea: Rect
    public var kind: ArrangementKind
    public var gap: Int32
    public var memberIds: [WindowId]
    public var memberBounds: [Rect]
    public var boundingBox: Rect
    public var seams: [LiveGroupSeam]
    public var syncScroll: Bool
    public var syncScrollEligible: Bool
    public var syncScrollReason: String?
    public var originSnapshotId: UInt64?

    public init(
        id: UInt64,
        displayId: DisplayId,
        workArea: Rect,
        kind: ArrangementKind,
        gap: Int32,
        memberIds: [WindowId],
        memberBounds: [Rect],
        boundingBox: Rect,
        seams: [LiveGroupSeam],
        syncScroll: Bool,
        syncScrollEligible: Bool,
        syncScrollReason: String?,
        originSnapshotId: UInt64?
    ) {
        self.id = id
        self.displayId = displayId
        self.workArea = workArea
        self.kind = kind
        self.gap = gap
        self.memberIds = memberIds
        self.memberBounds = memberBounds
        self.boundingBox = boundingBox
        self.seams = seams
        self.syncScroll = syncScroll
        self.syncScrollEligible = syncScrollEligible
        self.syncScrollReason = syncScrollReason
        self.originSnapshotId = originSnapshotId
    }

    enum CodingKeys: String, CodingKey {
        case id
        case displayId = "display_id"
        case workArea = "work_area"
        case kind
        case gap
        case memberIds = "member_ids"
        case memberBounds = "member_bounds"
        case boundingBox = "bounding_box"
        case seams
        case syncScroll = "sync_scroll"
        case syncScrollEligible = "sync_scroll_eligible"
        case syncScrollReason = "sync_scroll_reason"
        case originSnapshotId = "origin_snapshot_id"
    }
}

public struct Overview: Codable, Equatable, Sendable {
    public var displays: [DisplayArea]
    public var windows: [WindowInfo]
    public var snapshots: [SnapshotSummary]

    public init(displays: [DisplayArea], windows: [WindowInfo], snapshots: [SnapshotSummary]) {
        self.displays = displays
        self.windows = windows
        self.snapshots = snapshots
    }
}

public struct WindowOutcome: Codable, Equatable, Sendable {
    public var windowId: WindowId
    public var title: String
    public var success: Bool
    public var message: String

    enum CodingKeys: String, CodingKey {
        case windowId = "window_id"
        case title
        case success
        case message
    }
}

public struct OperationReport: Codable, Equatable, Sendable {
    public var outcomes: [WindowOutcome]
    public var snapshotId: UInt64?
    public var notice: String

    public init(outcomes: [WindowOutcome], snapshotId: UInt64?, notice: String) {
        self.outcomes = outcomes
        self.snapshotId = snapshotId
        self.notice = notice
    }

    public var allSucceeded: Bool {
        !outcomes.isEmpty && outcomes.allSatisfy(\.success)
    }

    enum CodingKeys: String, CodingKey {
        case outcomes
        case snapshotId = "snapshot_id"
        case notice
    }
}

public struct ErrorPayload: Codable, Equatable, Sendable {
    public var code: String
    public var message: String
}

public struct RPCRequest: Encodable, Sendable {
    public let id: UInt64
    public let command: RPCCommand

    public init(id: UInt64, command: RPCCommand) {
        self.id = id
        self.command = command
    }
}

public enum RPCCommand: Encodable, Equatable, Sendable {
    case ping
    case status
    case listDisplays
    case stageCheck(allow: [WindowId])
    case overview
    case hudOverview
    case stageEnter(allow: [WindowId])
    case stageStatus
    case stageRelease(windowId: WindowId)
    case stageExit
    case listWindows(displayId: DisplayId?, includeMinimized: Bool)
    case prepareReview(windowIds: [WindowId], displayId: DisplayId?, layout: ArrangementKind, gap: Int32?)
    case restoreReview(bundle: ReviewBundle)
    case listSnapshots
    case arrange(windowIds: [WindowId], displayId: DisplayId?, kind: ArrangementKind, gap: Int32?)
    case arrangeMru(count: Int, displayId: DisplayId?, kind: ArrangementKind, gap: Int32?)
    case arrangeScreen(displayId: DisplayId?, kind: ArrangementKind, gap: Int32?, fallbackDisplay: DisplayId?)
    case placeWindow(
        windowId: WindowId,
        displayId: DisplayId,
        template: ZoneTemplate,
        zoneIndex: Int,
        gap: Int32?,
        preDrag: PreDragSnapshot?
    )
    case undo(steps: Int)
    case liveGroupCreate(windowIds: [WindowId], displayId: DisplayId?, kind: ArrangementKind, gap: Int32?)
    case liveGroupGet
    case liveGroupResize(seamIndex: Int, ratioBps: UInt16, commit: Bool)
    case liveGroupSwap
    case liveGroupReplace(
        guard: ReplacementGuard?,
        groupId: UInt64,
        targetId: WindowId,
        windowId: WindowId,
        preDrag: PreDragSnapshot?
    )
    case liveGroupDissolve(restore: Bool)
    case liveGroupSyncScroll(enabled: Bool)
    case shutdown

    public var isMutating: Bool {
        switch self {
        case .stageEnter, .stageRelease, .stageExit, .restoreReview,
             .arrange, .arrangeMru, .arrangeScreen, .placeWindow, .undo,
             .liveGroupCreate, .liveGroupSwap, .liveGroupReplace, .liveGroupDissolve, .liveGroupSyncScroll:
            return true
        case let .liveGroupResize(_, _, commit):
            return commit
        case .ping, .status, .listDisplays, .stageCheck, .overview, .hudOverview, .stageStatus,
             .listWindows, .prepareReview, .listSnapshots, .liveGroupGet, .shutdown:
            return false
        }
    }

    private enum CodingKeys: String, CodingKey {
        case type
        case allow
        case displayId = "display_id"
        case includeMinimized = "include_minimized"
        case windowIds = "window_ids"
        case windowId = "window_id"
        case layout
        case bundle
        case kind
        case gap
        case count
        case fallbackDisplay = "fallback_display"
        case template
        case zoneIndex = "zone_index"
        case preDrag = "pre_drag"
        case steps
        case seamIndex = "seam_index"
        case ratioBps = "ratio_bps"
        case commit
        case replacementGuard = "guard"
        case groupId = "group_id"
        case targetId = "target_id"
        case restore
        case enabled
    }

    public func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .ping:
            try container.encode("ping", forKey: .type)
        case .status:
            try container.encode("status", forKey: .type)
        case .listDisplays:
            try container.encode("list-displays", forKey: .type)
        case let .stageCheck(allow):
            try container.encode("stage-check", forKey: .type)
            try container.encode(allow, forKey: .allow)
        case .overview:
            try container.encode("overview", forKey: .type)
        case .hudOverview:
            try container.encode("hud-overview", forKey: .type)
        case let .stageEnter(allow):
            try container.encode("stage-enter", forKey: .type)
            try container.encode(allow, forKey: .allow)
        case .stageStatus:
            try container.encode("stage-status", forKey: .type)
        case let .stageRelease(windowId):
            try container.encode("stage-release", forKey: .type)
            try container.encode(windowId, forKey: .windowId)
        case .stageExit:
            try container.encode("stage-exit", forKey: .type)
        case let .listWindows(displayId, includeMinimized):
            try container.encode("list-windows", forKey: .type)
            try container.encode(displayId, forKey: .displayId)
            try container.encode(includeMinimized, forKey: .includeMinimized)
        case let .prepareReview(windowIds, displayId, layout, gap):
            try container.encode("prepare-review", forKey: .type)
            try container.encode(windowIds, forKey: .windowIds)
            try container.encode(displayId, forKey: .displayId)
            try container.encode(layout, forKey: .layout)
            try container.encode(gap, forKey: .gap)
        case let .restoreReview(bundle):
            try container.encode("restore-review", forKey: .type)
            try container.encode(bundle, forKey: .bundle)
        case .listSnapshots:
            try container.encode("list-snapshots", forKey: .type)
        case let .arrange(windowIds, displayId, kind, gap):
            try container.encode("arrange", forKey: .type)
            try container.encode(windowIds, forKey: .windowIds)
            try container.encode(displayId, forKey: .displayId)
            try container.encode(kind, forKey: .kind)
            try container.encode(gap, forKey: .gap)
        case let .arrangeMru(count, displayId, kind, gap):
            try container.encode("arrange-mru", forKey: .type)
            try container.encode(count, forKey: .count)
            try container.encode(displayId, forKey: .displayId)
            try container.encode(kind, forKey: .kind)
            try container.encodeIfPresent(gap, forKey: .gap)
        case let .arrangeScreen(displayId, kind, gap, fallbackDisplay):
            try container.encode("arrange-screen", forKey: .type)
            try container.encode(displayId, forKey: .displayId)
            try container.encode(kind, forKey: .kind)
            try container.encodeIfPresent(gap, forKey: .gap)
            try container.encodeIfPresent(fallbackDisplay, forKey: .fallbackDisplay)
        case let .placeWindow(windowId, displayId, template, zoneIndex, gap, preDrag):
            try container.encode("place-window", forKey: .type)
            try container.encode(windowId, forKey: .windowId)
            try container.encode(displayId, forKey: .displayId)
            try container.encode(template, forKey: .template)
            try container.encode(zoneIndex, forKey: .zoneIndex)
            try container.encodeIfPresent(gap, forKey: .gap)
            try container.encodeIfPresent(preDrag, forKey: .preDrag)
        case let .undo(steps):
            try container.encode("undo", forKey: .type)
            try container.encode(steps, forKey: .steps)
        case let .liveGroupCreate(windowIds, displayId, kind, gap):
            try container.encode("live-group-create", forKey: .type)
            try container.encode(windowIds, forKey: .windowIds)
            try container.encode(displayId, forKey: .displayId)
            try container.encode(kind, forKey: .kind)
            try container.encode(gap, forKey: .gap)
        case .liveGroupGet:
            try container.encode("live-group-get", forKey: .type)
        case let .liveGroupResize(seamIndex, ratioBps, commit):
            try container.encode("live-group-resize", forKey: .type)
            try container.encode(seamIndex, forKey: .seamIndex)
            try container.encode(ratioBps, forKey: .ratioBps)
            try container.encode(commit, forKey: .commit)
        case .liveGroupSwap:
            try container.encode("live-group-swap", forKey: .type)
        case let .liveGroupReplace(replacementGuard, groupId, targetId, windowId, preDrag):
            try container.encode("live-group-replace", forKey: .type)
            try container.encodeIfPresent(replacementGuard, forKey: .replacementGuard)
            try container.encode(groupId, forKey: .groupId)
            try container.encode(targetId, forKey: .targetId)
            try container.encode(windowId, forKey: .windowId)
            try container.encodeIfPresent(preDrag, forKey: .preDrag)
        case let .liveGroupDissolve(restore):
            try container.encode("live-group-dissolve", forKey: .type)
            try container.encode(restore, forKey: .restore)
        case let .liveGroupSyncScroll(enabled):
            try container.encode("live-group-sync-scroll", forKey: .type)
            try container.encode(enabled, forKey: .enabled)
        case .shutdown:
            try container.encode("shutdown", forKey: .type)
        }
    }
}

public enum RPCResponsePayload: Equatable, Sendable {
    case pong
    case overview(Overview)
    case review(ReviewBundle)
    case status(DaemonStatus)
    case stageCheck(StageCheck)
    case stage(StageStatus)
    case displays([DisplayArea])
    case windows([WindowInfo])
    case operation(OperationReport)
    case snapshots([SnapshotSummary])
    case liveGroup(LiveGroupInfo?)
    case liveGroupOperation(report: OperationReport, group: LiveGroupInfo?)
    case ack
}

private struct LiveGroupOperationData: Decodable {
    let report: OperationReport
    let group: LiveGroupInfo?
}

extension RPCResponsePayload: Decodable {
    private enum CodingKeys: String, CodingKey {
        case type
        case data
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        let type = try container.decode(String.self, forKey: .type)
        switch type {
        case "pong":
            self = .pong
        case "overview":
            self = .overview(try container.decode(Overview.self, forKey: .data))
        case "review":
            self = .review(try container.decode(ReviewBundle.self, forKey: .data))
        case "status":
            self = .status(try container.decode(DaemonStatus.self, forKey: .data))
        case "stage-check":
            self = .stageCheck(try container.decode(StageCheck.self, forKey: .data))
        case "stage":
            self = .stage(try container.decode(StageStatus.self, forKey: .data))
        case "displays":
            self = .displays(try container.decode([DisplayArea].self, forKey: .data))
        case "windows":
            self = .windows(try container.decode([WindowInfo].self, forKey: .data))
        case "operation":
            self = .operation(try container.decode(OperationReport.self, forKey: .data))
        case "snapshots":
            self = .snapshots(try container.decode([SnapshotSummary].self, forKey: .data))
        case "live-group":
            self = .liveGroup(try container.decodeIfPresent(LiveGroupInfo.self, forKey: .data))
        case "live-group-operation":
            let op = try container.decode(LiveGroupOperationData.self, forKey: .data)
            self = .liveGroupOperation(report: op.report, group: op.group)
        case "ack":
            self = .ack
        default:
            throw DecodingError.dataCorruptedError(
                forKey: .type,
                in: container,
                debugDescription: "未知的响应类型: \(type)"
            )
        }
    }
}

public enum RPCResultPayload: Decodable, Equatable, Sendable {
    case ok(RPCResponsePayload)
    case err(ErrorPayload)

    private enum CodingKeys: String, CodingKey {
        case ok = "Ok"
        case err = "Err"
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        if let value = try container.decodeIfPresent(RPCResponsePayload.self, forKey: .ok) {
            self = .ok(value)
        } else if let error = try container.decodeIfPresent(ErrorPayload.self, forKey: .err) {
            self = .err(error)
        } else {
            throw DecodingError.dataCorrupted(
                DecodingError.Context(
                    codingPath: decoder.codingPath,
                    debugDescription: "响应缺少 Ok 或 Err 字段"
                )
            )
        }
    }
}

public struct RPCResponse: Decodable, Equatable, Sendable {
    public let id: UInt64
    public let payload: RPCResultPayload
}
