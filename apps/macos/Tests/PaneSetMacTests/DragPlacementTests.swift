import XCTest
@testable import PaneSetMacCore

final class DragPlacementTests: XCTestCase {
    private let primaryDisplay = DisplayArea(
        id: 1,
        name: "显示器 1（主屏）",
        workArea: Rect(x: 0, y: 40, width: 2560, height: 1400),
        bounds: Rect(x: 0, y: 0, width: 2560, height: 1440),
        scaleFactor: 2.0,
        isPrimary: true
    )

    private let secondaryDisplay = DisplayArea(
        id: 2,
        name: "显示器 2",
        workArea: Rect(x: 2560, y: 40, width: 1920, height: 1040),
        bounds: Rect(x: 2560, y: 0, width: 1920, height: 1080),
        scaleFactor: 1.0,
        isPrimary: false
    )

    private var samplePreDrag: PreDragSnapshot {
        PreDragSnapshot(
            bounds: Rect(x: 120, y: 120, width: 900, height: 700),
            normalBounds: nil,
            displayId: 1,
            maximized: false
        )
    }

    func testExactModifierMatchingSingleAndMultiModifier() {
        let opt: DragModifierMask = .option
        XCTAssertTrue(opt.matchesExact(activeFlags: .option, dragEnabled: true))
        XCTAssertFalse(opt.matchesExact(activeFlags: [], dragEnabled: true))
        XCTAssertFalse(opt.matchesExact(activeFlags: [.option, .shift], dragEnabled: true))
        XCTAssertFalse(opt.matchesExact(activeFlags: [.control, .option], dragEnabled: true))
        XCTAssertFalse(opt.matchesExact(activeFlags: .option, dragEnabled: false))

        let ctrlOpt: DragModifierMask = [.control, .option]
        XCTAssertTrue(ctrlOpt.matchesExact(activeFlags: [.control, .option], dragEnabled: true))
        XCTAssertFalse(ctrlOpt.matchesExact(activeFlags: .control, dragEnabled: true))
        XCTAssertFalse(ctrlOpt.matchesExact(activeFlags: .option, dragEnabled: true))
        XCTAssertFalse(ctrlOpt.matchesExact(activeFlags: [.control, .option, .shift], dragEnabled: true))
    }

    func testReleaseOrderMouseFirstCommitsModifierFirstPassthrough() {
        let sm = DragPlacementStateMachine()
        let start = samplePreDrag.bounds
        let moved = Rect(x: 220, y: 200, width: start.width, height: start.height)
        let leftZonePointer = Point(x: 400, y: 600)

        sm.beginDrag(
            windowId: 101,
            preDrag: samplePreDrag,
            pointer: Point(x: 160, y: 140),
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        sm.updateDrag(
            windowId: 101,
            windowBounds: moved,
            pointer: leftZonePointer,
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        XCTAssertTrue(sm.isOverlayVisible)
        XCTAssertEqual(sm.hitZoneIndex, 0)

        let commitDecision = sm.finishDrag(
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            pointer: leftZonePointer,
            currentDisplayId: 1,
            currentWindowId: 101
        )
        guard case let .commit(wid, did, template, zoneIdx, zone, preDrag) = commitDecision else {
            return XCTFail("expected commit decision, got \(commitDecision)")
        }
        XCTAssertEqual(wid, 101)
        XCTAssertEqual(did, 1)
        XCTAssertEqual(template, .twoColumns)
        XCTAssertEqual(zoneIdx, 0)
        XCTAssertEqual(zone.width, 1274)
        XCTAssertEqual(preDrag, samplePreDrag)

        sm.beginDrag(
            windowId: 101,
            preDrag: samplePreDrag,
            pointer: Point(x: 160, y: 140),
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        sm.updateDrag(
            windowId: 101,
            windowBounds: moved,
            pointer: leftZonePointer,
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        XCTAssertTrue(sm.isOverlayVisible)

        sm.updateModifiers(
            activeModifiers: [],
            configuredModifier: .option,
            dragEnabled: true,
            pointer: leftZonePointer,
            display: primaryDisplay,
            gap: 12
        )
        XCTAssertFalse(sm.isOverlayVisible)

        let passthrough = sm.finishDrag(
            activeModifiers: [],
            configuredModifier: .option,
            dragEnabled: true,
            pointer: leftZonePointer,
            currentDisplayId: 1,
            currentWindowId: 101
        )
        XCTAssertEqual(passthrough, .passthrough)
    }

    func testExtraModifierDuringDragSuspendsOverlayAndPassthroughs() {
        let sm = DragPlacementStateMachine()
        let moved = Rect(x: 240, y: 200, width: 900, height: 700)
        let pointer = Point(x: 500, y: 600)

        sm.beginDrag(
            windowId: 101,
            preDrag: samplePreDrag,
            pointer: Point(x: 160, y: 140),
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        sm.updateDrag(
            windowId: 101,
            windowBounds: moved,
            pointer: pointer,
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        XCTAssertTrue(sm.isOverlayVisible)

        sm.updateModifiers(
            activeModifiers: [.option, .shift],
            configuredModifier: .option,
            dragEnabled: true,
            pointer: pointer,
            display: primaryDisplay,
            gap: 12
        )
        XCTAssertFalse(sm.isOverlayVisible)

        let decision = sm.finishDrag(
            activeModifiers: [.option, .shift],
            configuredModifier: .option,
            dragEnabled: true,
            pointer: pointer,
            currentDisplayId: 1,
            currentWindowId: 101
        )
        XCTAssertEqual(decision, .passthrough)
    }

    func testTopBarHoverWheelAndDigitsSwitchStickyTemplatesAndRespectIME() {
        let sm = DragPlacementStateMachine()
        let moved = Rect(x: 200, y: 180, width: 900, height: 700)

        sm.beginDrag(
            windowId: 101,
            preDrag: samplePreDrag,
            pointer: Point(x: 150, y: 140),
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        sm.updateDrag(
            windowId: 101,
            windowBounds: moved,
            pointer: Point(x: 400, y: 600),
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )

        guard let view = sm.currentView else {
            return XCTFail("expected currentView")
        }
        XCTAssertEqual(view.toolbar.slots.map(\.template), ZoneTemplate.catalogOrder)
        XCTAssertEqual(
            ZoneTemplate.catalogOrder.map(\.label),
            ["两列", "主辅", "网格", "三列", "上下", "辅主"]
        )

        for slot in view.toolbar.slots {
            let center = Point(x: slot.rect.x + slot.rect.width / 2, y: slot.rect.y + slot.rect.height / 2)
            sm.updateDrag(
                windowId: 101,
                windowBounds: moved,
                pointer: center,
                activeModifiers: .option,
                configuredModifier: .option,
                dragEnabled: true,
                display: primaryDisplay,
                gap: 12
            )
            XCTAssertEqual(sm.activeTemplate, slot.template)
        }

        XCTAssertFalse(sm.selectTemplateByDigit(1, isComposing: true, pointer: Point(x: 400, y: 600), gap: 12))
        XCTAssertEqual(sm.activeTemplate, .sideAndMain)

        XCTAssertTrue(sm.selectTemplateByDigit(2, isComposing: false, pointer: Point(x: 400, y: 600), gap: 12))
        XCTAssertEqual(sm.activeTemplate, .mainAndSide)

        XCTAssertTrue(sm.stepTemplate(delta: 1, pointer: Point(x: 400, y: 600), gap: 12))
        XCTAssertEqual(sm.activeTemplate, .grid)

        _ = sm.finishDrag(
            activeModifiers: [],
            configuredModifier: .option,
            dragEnabled: true,
            pointer: Point(x: 400, y: 600),
            currentDisplayId: 1,
            currentWindowId: 101
        )
        XCTAssertEqual(sm.activeTemplate, .grid)
    }

    func testToolbarAndGapExclusionsResizeAbortCancelLatchAndCrossDisplayRecompute() {
        let sm = DragPlacementStateMachine()
        let moved = Rect(x: 200, y: 180, width: 900, height: 700)

        sm.beginDrag(
            windowId: 101,
            preDrag: samplePreDrag,
            pointer: Point(x: 150, y: 140),
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        sm.updateDrag(
            windowId: 101,
            windowBounds: moved,
            pointer: Point(x: 400, y: 600),
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        let toolbarCenter = Point(
            x: sm.currentView!.toolbar.bounds.x + sm.currentView!.toolbar.bounds.width / 2,
            y: sm.currentView!.toolbar.bounds.y + sm.currentView!.toolbar.bounds.height / 2
        )
        let blockedToolbar = sm.finishDrag(
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            pointer: toolbarCenter,
            currentDisplayId: 1,
            currentWindowId: 101
        )
        XCTAssertEqual(blockedToolbar, .blocked(.toolbar))

        sm.beginDrag(
            windowId: 101,
            preDrag: samplePreDrag,
            pointer: Point(x: 150, y: 140),
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        let gapPoint = Point(x: 1278, y: 700)
        sm.updateDrag(
            windowId: 101,
            windowBounds: moved,
            pointer: gapPoint,
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        XCTAssertNil(sm.hitZoneIndex)
        let blockedGap = sm.finishDrag(
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            pointer: gapPoint,
            currentDisplayId: 1,
            currentWindowId: 101
        )
        XCTAssertEqual(blockedGap, .blocked(.gap))

        sm.beginDrag(
            windowId: 101,
            preDrag: samplePreDrag,
            pointer: Point(x: 150, y: 140),
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        let resized = Rect(x: 120, y: 120, width: 980, height: 700)
        sm.updateDrag(
            windowId: 101,
            windowBounds: resized,
            pointer: Point(x: 400, y: 600),
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        XCTAssertTrue(sm.isResizingWindow)
        XCTAssertFalse(sm.isOverlayVisible)
        XCTAssertEqual(
            sm.finishDrag(
                activeModifiers: .option,
                configuredModifier: .option,
                dragEnabled: true,
                pointer: Point(x: 400, y: 600),
                currentDisplayId: 1,
                currentWindowId: 101
            ),
            .passthrough
        )

        sm.beginDrag(
            windowId: 101,
            preDrag: samplePreDrag,
            pointer: Point(x: 150, y: 140),
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        sm.updateDrag(
            windowId: 101,
            windowBounds: moved,
            pointer: Point(x: 400, y: 600),
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        sm.cancelByEscape()
        XCTAssertFalse(sm.isOverlayVisible)
        sm.updateDrag(
            windowId: 101,
            windowBounds: Rect(x: 260, y: 220, width: 900, height: 700),
            pointer: Point(x: 420, y: 620),
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        XCTAssertFalse(sm.isOverlayVisible)
        XCTAssertEqual(
            sm.finishDrag(
                activeModifiers: .option,
                configuredModifier: .option,
                dragEnabled: true,
                pointer: Point(x: 420, y: 620),
                currentDisplayId: 1,
                currentWindowId: 101
            ),
            .cancelled
        )

        sm.beginDrag(
            windowId: 101,
            preDrag: samplePreDrag,
            pointer: Point(x: 150, y: 140),
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        sm.updateDrag(
            windowId: 101,
            windowBounds: moved,
            pointer: Point(x: 400, y: 600),
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        sm.cancelBySecondaryClick()
        XCTAssertEqual(
            sm.finishDrag(
                activeModifiers: .option,
                configuredModifier: .option,
                dragEnabled: true,
                pointer: Point(x: 400, y: 600),
                currentDisplayId: 1,
                currentWindowId: 101
            ),
            .cancelled
        )

        sm.beginDrag(
            windowId: 101,
            preDrag: samplePreDrag,
            pointer: Point(x: 150, y: 140),
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        let secondaryPointer = Point(x: 3800, y: 500)
        sm.updateDrag(
            windowId: 101,
            windowBounds: Rect(x: 3400, y: 300, width: 900, height: 700),
            pointer: secondaryPointer,
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: secondaryDisplay,
            gap: 12
        )
        XCTAssertEqual(sm.currentView?.displayId, 2)
        XCTAssertEqual(sm.hitZoneIndex, 1)
        let crossCommit = sm.finishDrag(
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            pointer: secondaryPointer,
            currentDisplayId: 2,
            currentWindowId: 101
        )
        guard case let .commit(_, did, _, zoneIdx, zone, _) = crossCommit else {
            return XCTFail("expected cross-display commit, got \(crossCommit)")
        }
        XCTAssertEqual(did, 2)
        XCTAssertEqual(zoneIdx, 1)
        XCTAssertGreaterThanOrEqual(zone.x, secondaryDisplay.workArea.x)
    }

    func testDragIntoActiveLiveGroupReplacesSlotOrSwitchesToTemplateOnToolbarHover() {
        let sm = DragPlacementStateMachine()
        let win1 = WindowInfo(
            identity: WindowIdentity(id: 101, pid: 2001, threadId: 1, startedTicks: 20_000, className: "Win", generation: 1),
            appName: "Preview",
            title: "Doc A",
            bounds: Rect(x: 0, y: 40, width: 1274, height: 1400),
            displayId: 1
        )
        let win2 = WindowInfo(
            identity: WindowIdentity(id: 102, pid: 2002, threadId: 1, startedTicks: 20_001, className: "Win", generation: 1),
            appName: "Safari",
            title: "Doc B",
            bounds: Rect(x: 1286, y: 40, width: 1274, height: 1400),
            displayId: 1
        )
        let sourceWin = WindowInfo(
            identity: WindowIdentity(id: 103, pid: 2003, threadId: 1, startedTicks: 20_002, className: "Win", generation: 1),
            appName: "Notes",
            title: "Doc C",
            bounds: samplePreDrag.bounds,
            displayId: 1
        )
        let group = LiveGroupInfo(
            id: 42,
            displayId: 1,
            workArea: primaryDisplay.workArea,
            kind: .columns,
            gap: 12,
            memberIds: [101, 102],
            memberBounds: [win1.bounds, win2.bounds],
            boundingBox: primaryDisplay.workArea,
            seams: [],
            syncScroll: false,
            syncScrollEligible: false,
            syncScrollReason: nil,
            originSnapshotId: 1
        )

        sm.beginDrag(
            windowId: 103,
            preDrag: samplePreDrag,
            pointer: Point(x: 200, y: 200),
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        sm.configureReplacementSlots(sourceWindow: sourceWin, group: group, allWindows: [win1, win2, sourceWin])
        let moved = Rect(x: 240, y: 240, width: samplePreDrag.bounds.width, height: samplePreDrag.bounds.height)
        let rightSlotPtr = Point(x: 1600, y: 600)
        sm.updateDrag(
            windowId: 103,
            windowBounds: moved,
            pointer: rightSlotPtr,
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        XCTAssertTrue(sm.isOverlayVisible)
        XCTAssertEqual(sm.hitReplacementSlotIndex, 1)
        XCTAssertNil(sm.hitZoneIndex)

        let replaceDecision = sm.finishDrag(
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            pointer: rightSlotPtr,
            currentDisplayId: 1,
            currentWindowId: 103
        )
        guard case let .replaceLiveGroupSlot(gid, tid, sid, slotIdx, guardVal, preDrag) = replaceDecision else {
            return XCTFail("expected replaceLiveGroupSlot, got \(replaceDecision)")
        }
        XCTAssertEqual(gid, 42)
        XCTAssertEqual(tid, 102)
        XCTAssertEqual(sid, 103)
        XCTAssertEqual(slotIdx, 1)
        XCTAssertEqual(guardVal.sourceInstance, sourceWin.identity.instanceToken)
        XCTAssertEqual(guardVal.targetInstance, win2.identity.instanceToken)
        XCTAssertEqual(preDrag, samplePreDrag)

        sm.beginDrag(
            windowId: 103,
            preDrag: samplePreDrag,
            pointer: Point(x: 200, y: 200),
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        sm.configureReplacementSlots(sourceWindow: sourceWin, group: group, allWindows: [win1, win2, sourceWin])
        sm.updateDrag(
            windowId: 103,
            windowBounds: moved,
            pointer: rightSlotPtr,
            activeModifiers: .option,
            configuredModifier: .option,
            dragEnabled: true,
            display: primaryDisplay,
            gap: 12
        )
        XCTAssertEqual(sm.replacementSlots.count, 2)
        XCTAssertTrue(sm.selectTemplateByDigit(4, isComposing: false, pointer: rightSlotPtr, gap: 12))
        XCTAssertTrue(sm.replacementSlots.isEmpty)
        XCTAssertNil(sm.hitReplacementSlotIndex)
        XCTAssertNotNil(sm.hitZoneIndex)
    }
}
