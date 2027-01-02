import Foundation

public struct DragModifierMask: OptionSet, Codable, Equatable, Hashable, Sendable {
    public let rawValue: UInt8

    public init(rawValue: UInt8) {
        self.rawValue = rawValue
    }

    public static let control = DragModifierMask(rawValue: 1 << 0)
    public static let option = DragModifierMask(rawValue: 1 << 1)
    public static let shift = DragModifierMask(rawValue: 1 << 2)
    public static let command = DragModifierMask(rawValue: 1 << 3)

    public static let defaultMask: DragModifierMask = .option

    public var glyphs: [String] {
        var result: [String] = []
        if contains(.control) { result.append("⌃") }
        if contains(.option) { result.append("⌥") }
        if contains(.shift) { result.append("⇧") }
        if contains(.command) { result.append("⌘") }
        return result
    }

    public var displayLabel: String {
        var parts: [String] = []
        if contains(.control) { parts.append("⌃ Control") }
        if contains(.option) { parts.append("⌥ Option") }
        if contains(.shift) { parts.append("⇧ Shift") }
        if contains(.command) { parts.append("⌘ Command") }
        return parts.isEmpty ? "未设置" : parts.joined(separator: " + ")
    }

    public var compactLabel: String {
        let joined = glyphs.joined()
        return joined.isEmpty ? "未设置" : joined
    }

    public func matchesExact(activeFlags: DragModifierMask, dragEnabled: Bool) -> Bool {
        dragEnabled && !isEmpty && activeFlags == self
    }
}

public struct DragThumbSlot: Equatable, Sendable {
    public let rect: Rect
    public let template: ZoneTemplate

    public init(rect: Rect, template: ZoneTemplate) {
        self.rect = rect
        self.template = template
    }
}

public struct DragToolbar: Equatable, Sendable {
    public let bounds: Rect
    public let upperBarRect: Rect
    public let hintBarRect: Rect
    public let slots: [DragThumbSlot]

    public init(bounds: Rect, upperBarRect: Rect, hintBarRect: Rect, slots: [DragThumbSlot]) {
        self.bounds = bounds
        self.upperBarRect = upperBarRect
        self.hintBarRect = hintBarRect
        self.slots = slots
    }
}

public struct DragZoneView: Equatable, Sendable {
    public let displayId: DisplayId
    public let workArea: Rect
    public let template: ZoneTemplate
    public let gap: Int32
    public let zones: [Rect]
    public let captions: [String]
    public let toolbar: DragToolbar

    public init(
        displayId: DisplayId,
        workArea: Rect,
        template: ZoneTemplate,
        gap: Int32,
        zones: [Rect],
        captions: [String],
        toolbar: DragToolbar
    ) {
        self.displayId = displayId
        self.workArea = workArea
        self.template = template
        self.gap = gap
        self.zones = zones
        self.captions = captions
        self.toolbar = toolbar
    }

    public static func build(
        displayId: DisplayId,
        workArea: Rect,
        template: ZoneTemplate,
        gap: Int32
    ) -> DragZoneView {
        let computedZones = (try? LayoutCalculator.zones(area: workArea, template: template, gap: gap)) ?? []
        let captions = LayoutCalculator.zoneCaptions(for: template)

        let slotWidth: Int32 = 76
        let slotHeight: Int32 = 52
        let slotGap: Int32 = 8
        let padX: Int32 = 12
        let padY: Int32 = 8
        let count = Int32(ZoneTemplate.catalogOrder.count)

        let idealUpperW = count * slotWidth + (count - 1) * slotGap + padX * 2
        let upperW = min(max(240, workArea.width - 24), idealUpperW)
        let upperH = slotHeight + padY * 2
        let upperX = workArea.x + (workArea.width - upperW) / 2
        let upperY = workArea.y + 12

        let effectiveSlotW = max(32, (upperW - padX * 2 - (count - 1) * slotGap) / count)
        var slots: [DragThumbSlot] = []
        slots.reserveCapacity(ZoneTemplate.catalogOrder.count)
        for (idx, item) in ZoneTemplate.catalogOrder.enumerated() {
            let sx = upperX + padX + Int32(idx) * (effectiveSlotW + slotGap)
            let rect = Rect(x: sx, y: upperY + padY, width: effectiveSlotW, height: slotHeight)
            slots.append(DragThumbSlot(rect: rect, template: item))
        }

        let jointGap: Int32 = Int32(PaneSetTokens.Shape.jointTight)
        let hintW = min(upperW, max(220, upperW - 24))
        let hintH: Int32 = 34
        let hintX = workArea.x + (workArea.width - hintW) / 2
        let hintY = upperY + upperH + jointGap

        let upperRect = Rect(x: upperX, y: upperY, width: upperW, height: upperH)
        let hintRect = Rect(x: hintX, y: hintY, width: hintW, height: hintH)
        let boundsX = min(upperRect.x, hintRect.x)
        let boundsRight = max(upperRect.right, hintRect.right)
        let bounds = Rect(
            x: boundsX,
            y: upperRect.y,
            width: Int32(boundsRight - Int64(boundsX)),
            height: Int32(hintRect.bottom - Int64(upperRect.y))
        )

        return DragZoneView(
            displayId: displayId,
            workArea: workArea,
            template: template,
            gap: gap,
            zones: computedZones,
            captions: captions,
            toolbar: DragToolbar(
                bounds: bounds,
                upperBarRect: upperRect,
                hintBarRect: hintRect,
                slots: slots
            )
        )
    }

    public func zoneIndex(at pointer: Point) -> Int? {
        guard workArea.contains(pointer), !toolbar.bounds.contains(pointer) else {
            return nil
        }
        return zones.firstIndex { $0.contains(pointer) }
    }
}

public enum DragDropBlockReason: Equatable, Sendable {
    case unconfirmed
    case windowChanged
    case displayChanged
    case toolbar
    case gap

    public var notice: String {
        switch self {
        case .unconfirmed:
            return "未能确认拖动窗口状态，已跳过投放"
        case .windowChanged:
            return "拖动目标窗口已变化，已取消投放"
        case .displayChanged:
            return "目标屏幕已变化，已取消投放"
        case .toolbar:
            return "松开位置在模板条上，未执行排布"
        case .gap:
            return "松开位置在分区缝隙中，未执行排布"
        }
    }
}

public struct DragReplacementSlot: Equatable, Sendable {
    public let groupId: UInt64
    public let displayId: DisplayId
    public let workArea: Rect
    public let slotIndex: Int
    public let targetId: WindowId
    public let targetTitle: String
    public let guardValue: ReplacementGuard

    public init(
        groupId: UInt64,
        displayId: DisplayId,
        workArea: Rect,
        slotIndex: Int,
        targetId: WindowId,
        targetTitle: String,
        guardValue: ReplacementGuard
    ) {
        self.groupId = groupId
        self.displayId = displayId
        self.workArea = workArea
        self.slotIndex = slotIndex
        self.targetId = targetId
        self.targetTitle = targetTitle
        self.guardValue = guardValue
    }
}

public enum DragSessionDecision: Equatable, Sendable {
    case none
    case commit(
        windowId: WindowId,
        displayId: DisplayId,
        template: ZoneTemplate,
        zoneIndex: Int,
        zone: Rect,
        preDrag: PreDragSnapshot
    )
    case replaceLiveGroupSlot(
        groupId: UInt64,
        targetId: WindowId,
        sourceId: WindowId,
        slotIndex: Int,
        guardValue: ReplacementGuard,
        preDrag: PreDragSnapshot
    )
    case blocked(DragDropBlockReason)
    case passthrough
    case cancelled
}

public final class DragPlacementStateMachine {
    public private(set) var activeTemplate: ZoneTemplate = .twoColumns
    public private(set) var isSessionActive: Bool = false
    public private(set) var isOverlayVisible: Bool = false
    public private(set) var isCancelled: Bool = false
    public private(set) var isResizingWindow: Bool = false
    public private(set) var hasMovedWindow: Bool = false
    public private(set) var windowId: WindowId?
    public private(set) var preDrag: PreDragSnapshot?
    public private(set) var startBounds: Rect?
    public private(set) var currentView: DragZoneView?
    public private(set) var hoveredTemplate: ZoneTemplate?
    public private(set) var hitZoneIndex: Int?
    public private(set) var replacementSlots: [DragReplacementSlot] = []
    public private(set) var hitReplacementSlotIndex: Int?
    public private(set) var lastPointer: Point?
    public private(set) var lastModifierMatched: Bool = false

    private var windowChangedDuringDrag: Bool = false

    public init() {}

    public func enrichPreDrag(_ updatedPreDrag: PreDragSnapshot) {
        guard isSessionActive else { return }
        self.preDrag = updatedPreDrag
    }

    public func configureReplacementSlots(
        sourceWindow: WindowInfo,
        group: LiveGroupInfo?,
        allWindows: [WindowInfo]
    ) {
        guard isSessionActive,
              let group,
              !sourceWindow.elevated,
              !sourceWindow.minimized,
              !group.memberIds.contains(sourceWindow.id),
              group.memberIds.count == group.memberBounds.count,
              group.memberIds.count >= 2
        else {
            replacementSlots = []
            hitReplacementSlotIndex = nil
            return
        }

        let sourceToken = sourceWindow.identity.instanceToken
        var built: [DragReplacementSlot] = []
        built.reserveCapacity(group.memberIds.count)

        for (index, targetId) in group.memberIds.enumerated() {
            guard let targetWin = allWindows.first(where: {
                $0.id == targetId && !$0.elevated && !$0.minimized
            }) else {
                replacementSlots = []
                hitReplacementSlotIndex = nil
                return
            }
            let targetBounds = group.memberBounds[index]
            let title = targetWin.title.isEmpty ? targetWin.appName : targetWin.title
            built.append(
                DragReplacementSlot(
                    groupId: group.id,
                    displayId: group.displayId,
                    workArea: group.workArea,
                    slotIndex: index,
                    targetId: targetId,
                    targetTitle: title,
                    guardValue: ReplacementGuard(
                        sourceInstance: sourceToken,
                        targetInstance: targetWin.identity.instanceToken,
                        targetBounds: targetBounds
                    )
                )
            )
        }
        replacementSlots = built
        if isOverlayVisible, let ptr = lastPointer, let view = currentView {
            updateDestinationHits(pointer: ptr, view: view)
        }
    }

    public func beginDrag(
        windowId: WindowId,
        preDrag: PreDragSnapshot,
        pointer: Point,
        activeModifiers: DragModifierMask,
        configuredModifier: DragModifierMask,
        dragEnabled: Bool,
        display: DisplayArea,
        gap: Int32
    ) {
        self.isSessionActive = true
        self.isOverlayVisible = false
        self.isCancelled = false
        self.isResizingWindow = false
        self.hasMovedWindow = false
        self.windowChangedDuringDrag = false
        self.windowId = windowId
        self.preDrag = preDrag
        self.startBounds = preDrag.bounds
        self.hoveredTemplate = nil
        self.hitZoneIndex = nil
        self.replacementSlots = []
        self.hitReplacementSlotIndex = nil
        self.lastPointer = pointer
        self.lastModifierMatched = configuredModifier.matchesExact(
            activeFlags: activeModifiers,
            dragEnabled: dragEnabled
        )
        self.currentView = DragZoneView.build(
            displayId: display.id,
            workArea: display.workArea,
            template: activeTemplate,
            gap: gap
        )
    }

    public func updateDrag(
        windowId currentWindowId: WindowId,
        windowBounds: Rect,
        pointer: Point,
        activeModifiers: DragModifierMask,
        configuredModifier: DragModifierMask,
        dragEnabled: Bool,
        display: DisplayArea,
        gap: Int32
    ) {
        guard isSessionActive else { return }
        lastPointer = pointer

        if isCancelled || isResizingWindow {
            suspendOverlay()
            return
        }

        if let trackedId = windowId, currentWindowId != trackedId {
            windowChangedDuringDrag = true
            suspendOverlay()
            return
        }

        if let start = startBounds {
            let translated = windowBounds.x != start.x || windowBounds.y != start.y
            let sizeChanged = windowBounds.width != start.width || windowBounds.height != start.height
            if preDrag?.maximized == true && translated {
                startBounds = windowBounds
                hasMovedWindow = true
            } else if sizeChanged {
                isResizingWindow = true
                suspendOverlay()
                return
            } else if translated {
                hasMovedWindow = true
            }
        }

        let exactMatch = configuredModifier.matchesExact(
            activeFlags: activeModifiers,
            dragEnabled: dragEnabled
        )
        lastModifierMatched = exactMatch

        ensureView(for: display, gap: gap)

        guard hasMovedWindow, exactMatch, display.workArea.contains(pointer) else {
            suspendOverlay()
            return
        }

        isOverlayVisible = true
        applyHoverAndHitTest(pointer: pointer, display: display, gap: gap)
    }

    public func updateModifiers(
        activeModifiers: DragModifierMask,
        configuredModifier: DragModifierMask,
        dragEnabled: Bool,
        pointer: Point,
        display: DisplayArea,
        gap: Int32
    ) {
        guard isSessionActive else { return }
        lastPointer = pointer

        let exactMatch = configuredModifier.matchesExact(
            activeFlags: activeModifiers,
            dragEnabled: dragEnabled
        )
        lastModifierMatched = exactMatch

        if isCancelled || isResizingWindow || windowChangedDuringDrag || !hasMovedWindow {
            suspendOverlay()
            return
        }

        ensureView(for: display, gap: gap)

        guard exactMatch, display.workArea.contains(pointer) else {
            suspendOverlay()
            return
        }

        isOverlayVisible = true
        applyHoverAndHitTest(pointer: pointer, display: display, gap: gap)
    }

    @discardableResult
    public func stepTemplate(delta: Int, pointer: Point, gap: Int32) -> Bool {
        guard isSessionActive, isOverlayVisible, !isCancelled, let view = currentView else {
            return false
        }
        let next = activeTemplate.stepped(by: delta)
        guard next != activeTemplate else { return false }
        replacementSlots = []
        hitReplacementSlotIndex = nil
        activeTemplate = next
        let rebuilt = DragZoneView.build(
            displayId: view.displayId,
            workArea: view.workArea,
            template: activeTemplate,
            gap: gap
        )
        currentView = rebuilt
        updateDestinationHits(pointer: pointer, view: rebuilt)
        return true
    }

    @discardableResult
    public func selectTemplateByDigit(
        _ digit: Int,
        isComposing: Bool,
        pointer: Point,
        gap: Int32
    ) -> Bool {
        guard !isComposing,
              isSessionActive,
              isOverlayVisible,
              !isCancelled,
              digit >= 1,
              digit <= ZoneTemplate.catalogOrder.count,
              let view = currentView
        else {
            return false
        }
        let next = ZoneTemplate.catalogOrder[digit - 1]
        replacementSlots = []
        hitReplacementSlotIndex = nil
        activeTemplate = next
        let rebuilt = DragZoneView.build(
            displayId: view.displayId,
            workArea: view.workArea,
            template: activeTemplate,
            gap: gap
        )
        currentView = rebuilt
        updateDestinationHits(pointer: pointer, view: rebuilt)
        return true
    }

    public func cancelByEscape() {
        guard isSessionActive else { return }
        isCancelled = true
        suspendOverlay()
    }

    public func cancelBySecondaryClick() {
        guard isSessionActive else { return }
        isCancelled = true
        suspendOverlay()
    }

    public func finishDrag(
        activeModifiers: DragModifierMask,
        configuredModifier: DragModifierMask,
        dragEnabled: Bool,
        pointer: Point,
        currentDisplayId: DisplayId?,
        currentWindowId: WindowId?
    ) -> DragSessionDecision {
        defer { resetSessionKeepingTemplate() }

        guard isSessionActive else {
            return .none
        }
        if isCancelled {
            return .cancelled
        }
        if isResizingWindow || !hasMovedWindow {
            return .passthrough
        }
        let exactMatch = configuredModifier.matchesExact(
            activeFlags: activeModifiers,
            dragEnabled: dragEnabled
        )
        if !exactMatch || !isOverlayVisible {
            return .passthrough
        }
        if windowChangedDuringDrag {
            return .blocked(.windowChanged)
        }
        guard let wid = windowId, let snap = preDrag, let view = currentView else {
            return .blocked(.unconfirmed)
        }
        if let currentWindowId, currentWindowId != wid {
            return .blocked(.windowChanged)
        }
        if let currentDisplayId, currentDisplayId != view.displayId {
            return .blocked(.displayChanged)
        }
        if view.toolbar.bounds.contains(pointer) {
            return .blocked(.toolbar)
        }
        if let slot = replacementSlot(at: pointer, in: view) {
            return .replaceLiveGroupSlot(
                groupId: slot.groupId,
                targetId: slot.targetId,
                sourceId: wid,
                slotIndex: slot.slotIndex,
                guardValue: slot.guardValue,
                preDrag: snap
            )
        }
        if activeReplacementSlots(for: view).isEmpty,
           let idx = view.zoneIndex(at: pointer),
           idx >= 0,
           idx < view.zones.count
        {
            return .commit(
                windowId: wid,
                displayId: view.displayId,
                template: view.template,
                zoneIndex: idx,
                zone: view.zones[idx],
                preDrag: snap
            )
        }
        return .blocked(.gap)
    }

    private func ensureView(for display: DisplayArea, gap: Int32) {
        if let existing = currentView,
           existing.displayId == display.id,
           existing.workArea == display.workArea,
           existing.template == activeTemplate,
           existing.gap == gap
        {
            return
        }
        currentView = DragZoneView.build(
            displayId: display.id,
            workArea: display.workArea,
            template: activeTemplate,
            gap: gap
        )
    }

    private func applyHoverAndHitTest(pointer: Point, display: DisplayArea, gap: Int32) {
        guard let view = currentView else {
            hitZoneIndex = nil
            hitReplacementSlotIndex = nil
            return
        }
        let hover = view.toolbar.slots.first(where: { $0.rect.contains(pointer) })?.template
        if hover != nil {
            replacementSlots = []
            hitReplacementSlotIndex = nil
        }
        if hover != hoveredTemplate {
            hoveredTemplate = hover
            if let next = hover, next != activeTemplate {
                activeTemplate = next
                currentView = DragZoneView.build(
                    displayId: display.id,
                    workArea: display.workArea,
                    template: activeTemplate,
                    gap: gap
                )
            }
        }
        if let refreshedView = currentView {
            updateDestinationHits(pointer: pointer, view: refreshedView)
        }
    }

    private func activeReplacementSlots(for view: DragZoneView) -> [DragReplacementSlot] {
        replacementSlots.filter {
            $0.displayId == view.displayId && $0.workArea == view.workArea
        }
    }

    private func replacementSlot(at pointer: Point, in view: DragZoneView) -> DragReplacementSlot? {
        guard view.workArea.contains(pointer), !view.toolbar.bounds.contains(pointer) else {
            return nil
        }
        return activeReplacementSlots(for: view).first {
            $0.guardValue.targetBounds.contains(pointer)
        }
    }

    private func updateDestinationHits(pointer: Point, view: DragZoneView) {
        let slotsOnScreen = activeReplacementSlots(for: view)
        if !slotsOnScreen.isEmpty {
            hitZoneIndex = nil
            hitReplacementSlotIndex = replacementSlot(at: pointer, in: view)?.slotIndex
        } else {
            hitReplacementSlotIndex = nil
            hitZoneIndex = view.zoneIndex(at: pointer)
        }
    }

    private func suspendOverlay() {
        isOverlayVisible = false
        hoveredTemplate = nil
        hitZoneIndex = nil
        hitReplacementSlotIndex = nil
    }

    private func resetSessionKeepingTemplate() {
        isSessionActive = false
        isOverlayVisible = false
        isCancelled = false
        isResizingWindow = false
        hasMovedWindow = false
        windowChangedDuringDrag = false
        windowId = nil
        preDrag = nil
        startBounds = nil
        currentView = nil
        hoveredTemplate = nil
        hitZoneIndex = nil
        replacementSlots = []
        hitReplacementSlotIndex = nil
        lastPointer = nil
        lastModifierMatched = false
    }
}
