import Foundation

public enum OverviewScope: Equatable, Sendable {
    case all
    case currentDisplay
}

public enum OverviewFocusArea: Equatable, Sendable {
    case grid
    case searchField
    case controls
}

public enum OverviewKeyInput: Equatable, Sendable {
    case character(String, command: Bool)
    case enter
    case escape
    case tab(shift: Bool)
    case arrowUp(command: Bool)
    case arrowDown(command: Bool)
    case arrowLeft
    case arrowRight
}

public enum OverviewKeyOutcome: Equatable, Sendable {
    case handled
    case passToIME
    case passToTextField
    case focusSearchField
    case openSettings
    case validationFailed(String)
    case submitted(OperationReport)
    case replacedLiveGroup(LiveGroupInfo?)
    case submissionFailed(String)
    case dismissedAndRestoreFocus(previousFrontmostPID: Int32?)
}

public struct OverviewReplacementSlot: Equatable, Sendable {
    public let slotIndex: Int
    public let window: WindowInfo
    public let bounds: Rect

    public init(slotIndex: Int, window: WindowInfo, bounds: Rect) {
        self.slotIndex = slotIndex
        self.window = window
        self.bounds = bounds
    }
}

public struct OverviewCardItem: Equatable, Sendable {
    public let window: WindowInfo
    public let displayName: String
    public let keyHint: String?
    public let selectionOrder: Int?
    public let isKeyboardFocused: Bool
    public let usesFallbackIconCard: Bool
}

public struct EditSnapshot: Equatable, Sendable {
    public let selectedIds: [WindowId]
    public let layout: ArrangementKind
    public let liveGroupEnabled: Bool
}

public final class OverviewViewModel {
    public private(set) var displays: [DisplayArea] = []
    public private(set) var allWindows: [WindowInfo] = []
    public private(set) var snapshots: [SnapshotSummary] = []
    public private(set) var activeLiveGroup: LiveGroupInfo?

    public private(set) var scope: OverviewScope = .all
    public private(set) var targetDisplayId: DisplayId?
    public private(set) var selectedIds: [WindowId] = []
    public private(set) var layout: ArrangementKind = .automatic
    public private(set) var layoutGap: Int32 = LayoutCalculator.defaultGap
    public private(set) var liveGroupEnabled: Bool = false
    public private(set) var isReplacingLiveGroupSlot: Bool = false
    public private(set) var selectedReplacementSlotIndex: Int = 0
    public private(set) var isSortSidebarOpen: Bool = false
    public private(set) var isSettingsOpen: Bool = false
    public private(set) var isMinimizedExpanded: Bool = false
    public private(set) var searchQuery: String = ""
    public private(set) var focusArea: OverviewFocusArea = .grid
    public private(set) var focusedCardIndex: Int = 0
    public private(set) var previousFrontmostPID: Int32?
    public private(set) var statusBanner: String?
    public var screenCaptureAuthorized: Bool = false

    private var editHistory: [EditSnapshot] = []
    private let maxHistory = 32

    public init() {}

    public func open(
        overview: Overview,
        scope: OverviewScope,
        previousFrontmostPID: Int32?,
        pointerLocation: Point?,
        screenCaptureAuthorized: Bool,
        activeLiveGroup: LiveGroupInfo? = nil,
        defaultLayout: ArrangementKind = .automatic,
        defaultGap: Int32 = LayoutCalculator.defaultGap,
        defaultCreateLiveGroup: Bool = false
    ) {
        self.displays = overview.displays
        self.allWindows = overview.windows
        self.snapshots = overview.snapshots
        self.activeLiveGroup = activeLiveGroup
        self.scope = scope
        self.previousFrontmostPID = previousFrontmostPID
        self.screenCaptureAuthorized = screenCaptureAuthorized
        self.searchQuery = ""
        self.isSortSidebarOpen = false
        self.isSettingsOpen = false
        self.isMinimizedExpanded = false
        self.isReplacingLiveGroupSlot = false
        self.selectedReplacementSlotIndex = 0
        self.layout = defaultLayout
        self.layoutGap = defaultGap
        self.liveGroupEnabled = defaultCreateLiveGroup
        self.focusArea = .grid
        self.focusedCardIndex = 0
        self.statusBanner = nil
        self.editHistory.removeAll()

        let eligible = overview.windows.filter { !$0.minimized && !$0.hiddenByPaneset }
        if let firstEligible = eligible.first {
            self.targetDisplayId = firstEligible.displayId
            self.selectedIds = [firstEligible.id]
        } else {
            self.selectedIds = []
            if let pointer = pointerLocation,
               let matchingDisplay = overview.displays.first(where: { $0.bounds.contains(pointer) })
            {
                self.targetDisplayId = matchingDisplay.id
            } else {
                self.targetDisplayId = overview.displays.first(where: \.isPrimary)?.id ?? overview.displays.first?.id
            }
        }
    }

    public static func columnCount(forPanelWidth width: Double) -> Int {
        if width >= 1180 { return 4 }
        if width < 760 { return 2 }
        return 3
    }

    public static func keyCaps(forColumns columns: Int) -> [String] {
        switch columns {
        case 4:
            return ["Q", "W", "E", "R", "A", "S", "D", "F", "Z", "X", "C", "V"]
        case 2:
            return ["Q", "W", "A", "S", "Z", "X"]
        default:
            return ["Q", "W", "E", "A", "S", "D", "Z", "X", "C"]
        }
    }

    public var eligibleWindows: [WindowInfo] {
        allWindows.filter { !$0.minimized && !$0.hiddenByPaneset }
    }

    public var minimizedWindows: [WindowInfo] {
        allWindows.filter { $0.minimized && !$0.hiddenByPaneset }
    }

    public var filteredWindows: [WindowInfo] {
        let query = searchQuery.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        return eligibleWindows.filter { win in
            if scope == .currentDisplay, let target = targetDisplayId, win.displayId != target {
                return false
            }
            if !query.isEmpty {
                let inTitle = win.title.lowercased().contains(query)
                let inApp = win.appName.lowercased().contains(query)
                if !inTitle && !inApp { return false }
            }
            return true
        }
    }

    public var targetDisplay: DisplayArea? {
        if let id = targetDisplayId, let match = displays.first(where: { $0.id == id }) {
            return match
        }
        return displays.first(where: \.isPrimary) ?? displays.first
    }

    public var selectedWindows: [WindowInfo] {
        selectedIds.compactMap { id in
            allWindows.first(where: { $0.id == id })
        }
    }

    public var canSubmit: Bool {
        selectedIds.count >= 2
    }

    public var replacementSlots: [OverviewReplacementSlot] {
        guard let group = activeLiveGroup,
              let targetId = targetDisplay?.id,
              group.displayId == targetId
        else {
            return []
        }
        return group.memberIds.enumerated().compactMap { index, memberId in
            guard let win = allWindows.first(where: { $0.id == memberId }) else { return nil }
            let bounds = index < group.memberBounds.count ? group.memberBounds[index] : win.bounds
            return OverviewReplacementSlot(slotIndex: index, window: win, bounds: bounds)
        }
    }

    public var canReplaceLiveGroupSlot: Bool {
        guard let group = activeLiveGroup,
              let targetId = targetDisplay?.id,
              group.displayId == targetId,
              selectedIds.count == 1,
              let sourceId = selectedIds.first,
              !group.memberIds.contains(sourceId),
              !replacementSlots.isEmpty
        else {
            return false
        }
        return true
    }

    public var previewRects: Result<[Rect], LayoutCalculatorError>? {
        guard selectedIds.count >= 2, let area = targetDisplay?.workArea else {
            return nil
        }
        do {
            let rects = try LayoutCalculator.arrange(
                area: area,
                count: selectedIds.count,
                kind: layout,
                gap: layoutGap
            )
            return .success(rects)
        } catch let err as LayoutCalculatorError {
            return .failure(err)
        } catch {
            return .failure(.invalidArea)
        }
    }

    public var previewBelowMinSizeWarning: Bool {
        guard case let .success(rects)? = previewRects else { return false }
        return !LayoutCalculator.validateMinSize(rects)
    }

    public func displayName(for displayId: DisplayId) -> String {
        guard let display = displays.first(where: { $0.id == displayId }) else {
            return "显示器"
        }
        if display.isPrimary { return "主屏" }
        if let idx = displays.firstIndex(where: { $0.id == displayId }) {
            return idx == 1 ? "副屏" : "屏幕 \(idx + 1)"
        }
        return display.name
    }

    public func cardItems(columns: Int, visibleRange: Range<Int>? = nil) -> [OverviewCardItem] {
        let windows = filteredWindows
        let caps = Self.keyCaps(forColumns: columns)
        let activeRange = visibleRange ?? 0..<windows.count

        return windows.enumerated().map { index, win in
            let hint: String?
            if activeRange.contains(index) {
                let relative = index - activeRange.lowerBound
                hint = relative >= 0 && relative < caps.count ? caps[relative] : nil
            } else {
                hint = nil
            }
            let order = selectedIds.firstIndex(of: win.id).map { $0 + 1 }
            return OverviewCardItem(
                window: win,
                displayName: displayName(for: win.displayId),
                keyHint: hint,
                selectionOrder: order,
                isKeyboardFocused: focusArea == .grid && focusedCardIndex == index,
                usesFallbackIconCard: !screenCaptureAuthorized
            )
        }
    }

    private func recordEditHistory() {
        let snap = EditSnapshot(
            selectedIds: selectedIds,
            layout: layout,
            liveGroupEnabled: liveGroupEnabled
        )
        if editHistory.last == snap { return }
        editHistory.append(snap)
        if editHistory.count > maxHistory {
            editHistory.removeFirst()
        }
    }

    public func undoLastEdit() -> Bool {
        guard let previous = editHistory.popLast() else { return false }
        selectedIds = previous.selectedIds
        layout = previous.layout
        liveGroupEnabled = previous.liveGroupEnabled
        return true
    }

    public func setScope(_ newScope: OverviewScope) {
        scope = newScope
        focusedCardIndex = 0
    }

    public func setTargetDisplay(_ displayId: DisplayId) {
        targetDisplayId = displayId
        focusedCardIndex = 0
    }

    public func setSearchQuery(_ query: String) {
        searchQuery = query
        focusedCardIndex = 0
    }

    public func setFocusArea(_ area: OverviewFocusArea) {
        focusArea = area
    }

    public func toggleMinimizedDisclosure() {
        isMinimizedExpanded.toggle()
    }

    public func toggleWindowSelection(_ windowId: WindowId) {
        recordEditHistory()
        if let idx = selectedIds.firstIndex(of: windowId) {
            selectedIds.remove(at: idx)
        } else {
            selectedIds.append(windowId)
        }
        if !canReplaceLiveGroupSlot {
            isReplacingLiveGroupSlot = false
        }
        statusBanner = nil
    }

    public func beginOrCycleLiveGroupReplacement() -> Bool {
        guard canReplaceLiveGroupSlot else {
            isReplacingLiveGroupSlot = false
            return false
        }
        if !isReplacingLiveGroupSlot {
            isReplacingLiveGroupSlot = true
            isSortSidebarOpen = false
            selectedReplacementSlotIndex = 0
        } else {
            selectedReplacementSlotIndex = (selectedReplacementSlotIndex + 1) % replacementSlots.count
        }
        statusBanner = nil
        return true
    }

    public func selectReplacementSlot(_ index: Int) {
        guard index >= 0, index < replacementSlots.count else { return }
        selectedReplacementSlotIndex = index
    }

    public func cancelLiveGroupReplacement() {
        isReplacingLiveGroupSlot = false
    }

    public func selectRecent(count: Int) {
        let candidates = filteredWindows.prefix(count).map(\.id)
        guard !candidates.isEmpty else { return }
        recordEditHistory()
        selectedIds = Array(candidates)
        statusBanner = nil
    }

    public func setLayout(_ newLayout: ArrangementKind) {
        guard layout != newLayout else { return }
        recordEditHistory()
        layout = newLayout
    }

    public func toggleLiveGroup() {
        recordEditHistory()
        liveGroupEnabled.toggle()
    }

    public func setLiveGroup(_ enabled: Bool) {
        guard liveGroupEnabled != enabled else { return }
        recordEditHistory()
        liveGroupEnabled = enabled
    }

    public func toggleSortSidebar() {
        isSortSidebarOpen.toggle()
    }

    public func setSettingsOpen(_ open: Bool) {
        isSettingsOpen = open
    }

    public func rotateSelectionOrder() {
        guard selectedIds.count >= 2 else { return }
        recordEditHistory()
        let first = selectedIds.removeFirst()
        selectedIds.append(first)
    }

    public func moveSelected(at index: Int, delta: Int) {
        let target = index + delta
        guard index >= 0, index < selectedIds.count, target >= 0, target < selectedIds.count else {
            return
        }
        recordEditHistory()
        selectedIds.swapAt(index, target)
    }

    public func removeSelected(at index: Int) {
        guard index >= 0, index < selectedIds.count else { return }
        recordEditHistory()
        selectedIds.remove(at: index)
    }

    public func handleKey(
        _ input: OverviewKeyInput,
        isComposing: Bool,
        columns: Int,
        visibleRange: Range<Int>? = nil,
        rpcClient: PaneSetRPCClientProtocol? = nil
    ) -> OverviewKeyOutcome {
        if isComposing {
            return .passToIME
        }

        switch input {
        case .escape:
            if isReplacingLiveGroupSlot {
                isReplacingLiveGroupSlot = false
                return .handled
            }
            if !searchQuery.isEmpty {
                searchQuery = ""
                focusedCardIndex = 0
                return .handled
            }
            if isSettingsOpen {
                isSettingsOpen = false
                return .handled
            }
            if isSortSidebarOpen {
                isSortSidebarOpen = false
                return .handled
            }
            return .dismissedAndRestoreFocus(previousFrontmostPID: previousFrontmostPID)

        case .enter:
            if isReplacingLiveGroupSlot {
                return submitLiveGroupReplace(slotIndex: selectedReplacementSlotIndex, using: rpcClient)
            }
            return submit(using: rpcClient)

        case let .tab(shift):
            let order: [OverviewFocusArea] = [.grid, .searchField, .controls]
            if let idx = order.firstIndex(of: focusArea) {
                let nextIdx = shift ? (idx + order.count - 1) % order.count : (idx + 1) % order.count
                focusArea = order[nextIdx]
            }
            return .handled

        case let .arrowUp(command):
            if command {
                if let focusedId = focusedWindowId(), let selIdx = selectedIds.firstIndex(of: focusedId) {
                    moveSelected(at: selIdx, delta: -1)
                } else if selectedIds.count >= 2 {
                    moveSelected(at: selectedIds.count - 1, delta: -1)
                }
                return .handled
            }
            moveGridFocus(delta: -columns)
            return .handled

        case let .arrowDown(command):
            if command {
                if let focusedId = focusedWindowId(), let selIdx = selectedIds.firstIndex(of: focusedId) {
                    moveSelected(at: selIdx, delta: 1)
                } else if selectedIds.count >= 2 {
                    moveSelected(at: 0, delta: 1)
                }
                return .handled
            }
            moveGridFocus(delta: columns)
            return .handled

        case .arrowLeft:
            if isReplacingLiveGroupSlot, !replacementSlots.isEmpty {
                selectedReplacementSlotIndex = (selectedReplacementSlotIndex + replacementSlots.count - 1) % replacementSlots.count
                return .handled
            }
            moveGridFocus(delta: -1)
            return .handled

        case .arrowRight:
            if isReplacingLiveGroupSlot, !replacementSlots.isEmpty {
                selectedReplacementSlotIndex = (selectedReplacementSlotIndex + 1) % replacementSlots.count
                return .handled
            }
            moveGridFocus(delta: 1)
            return .handled

        case let .character(raw, command):
            let upper = raw.uppercased()
            if command {
                switch upper {
                case ",":
                    return .openSettings
                case "F":
                    focusArea = .searchField
                    return .focusSearchField
                case "0":
                    setLayout(.automatic)
                    return .handled
                case "1":
                    setLayout(.columns)
                    return .handled
                case "2":
                    setLayout(.mainAndOthers)
                    return .handled
                case "3":
                    setLayout(.grid)
                    return .handled
                case "G":
                    toggleLiveGroup()
                    return .handled
                case "O":
                    toggleSortSidebar()
                    return .handled
                case "R":
                    if beginOrCycleLiveGroupReplacement() {
                        return .handled
                    }
                    let msg = "需选中 1 扇当前屏活组外窗口才可替换槽位"
                    statusBanner = msg
                    return .validationFailed(msg)
                case "S":
                    rotateSelectionOrder()
                    return .handled
                case "Z":
                    if focusArea == .searchField {
                        return .passToTextField
                    }
                    _ = undoLastEdit()
                    return .handled
                default:
                    return focusArea == .searchField ? .passToTextField : .handled
                }
            }

            if focusArea == .searchField {
                return .passToTextField
            }

            if isReplacingLiveGroupSlot,
               let digit = Int(upper),
               digit >= 1,
               digit <= replacementSlots.count
            {
                selectedReplacementSlotIndex = digit - 1
                return submitLiveGroupReplace(slotIndex: digit - 1, using: rpcClient)
            }

            if upper == " " {
                if let focusedId = focusedWindowId() {
                    toggleWindowSelection(focusedId)
                    return .handled
                }
            }

            let items = cardItems(columns: columns, visibleRange: visibleRange)
            if let matched = items.first(where: { $0.keyHint == upper }) {
                if let idx = filteredWindows.firstIndex(where: { $0.id == matched.window.id }) {
                    focusedCardIndex = idx
                }
                toggleWindowSelection(matched.window.id)
                return .handled
            }
            return .handled
        }
    }

    public func submit(using rpcClient: PaneSetRPCClientProtocol?) -> OverviewKeyOutcome {
        guard selectedIds.count >= 2 else {
            let msg = "至少选择 2 扇窗口才能排布"
            statusBanner = msg
            return .validationFailed(msg)
        }
        guard let client = rpcClient else {
            let report = OperationReport(outcomes: [], snapshotId: nil, notice: "已提交排布")
            return .submitted(report)
        }
        do {
            let report: OperationReport
            if liveGroupEnabled {
                let (groupReport, _) = try client.liveGroupCreate(
                    windowIds: selectedIds,
                    displayId: targetDisplayId,
                    kind: layout,
                    gap: layoutGap
                )
                report = groupReport
            } else {
                report = try client.arrange(
                    windowIds: selectedIds,
                    displayId: targetDisplayId,
                    kind: layout,
                    gap: layoutGap
                )
            }
            if !report.outcomes.isEmpty && !report.outcomes.contains(where: \.success) {
                let detail = report.outcomes.first(where: { !$0.message.isEmpty })?.message ?? report.notice
                statusBanner = detail
                return .submissionFailed(detail)
            }
            return .submitted(report)
        } catch {
            let msg = error.localizedDescription
            statusBanner = msg
            return .submissionFailed(msg)
        }
    }

    public func submitLiveGroupReplace(
        slotIndex: Int,
        using rpcClient: PaneSetRPCClientProtocol?
    ) -> OverviewKeyOutcome {
        let slots = replacementSlots
        guard canReplaceLiveGroupSlot,
              let group = activeLiveGroup,
              let sourceId = selectedIds.first,
              let source = allWindows.first(where: { $0.id == sourceId }),
              slotIndex >= 0,
              slotIndex < slots.count
        else {
            let msg = "当前无法替换活组槽位"
            statusBanner = msg
            return .validationFailed(msg)
        }
        let targetSlot = slots[slotIndex]
        let guardValue = ReplacementGuard(
            sourceInstance: source.identity.instanceToken,
            targetInstance: targetSlot.window.identity.instanceToken,
            targetBounds: targetSlot.bounds
        )
        guard let client = rpcClient else {
            return .replacedLiveGroup(group)
        }
        do {
            let updated = try client.liveGroupReplace(
                guard: guardValue,
                groupId: group.id,
                targetId: targetSlot.window.id,
                windowId: source.id,
                preDrag: nil
            )
            isReplacingLiveGroupSlot = false
            statusBanner = nil
            return .replacedLiveGroup(updated)
        } catch {
            let msg = error.localizedDescription
            statusBanner = msg
            return .submissionFailed(msg)
        }
    }

    private func focusedWindowId() -> WindowId? {
        let list = filteredWindows
        guard focusedCardIndex >= 0, focusedCardIndex < list.count else { return nil }
        return list[focusedCardIndex].id
    }

    private func moveGridFocus(delta: Int) {
        let count = filteredWindows.count
        guard count > 0 else { return }
        focusArea = .grid
        focusedCardIndex = max(0, min(count - 1, focusedCardIndex + delta))
    }
}
