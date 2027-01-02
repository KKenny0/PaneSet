import XCTest
@testable import PaneSetMacCore

final class OverviewStateTests: XCTestCase {
    private func makeSampleOverview() -> Overview {
        let displays = [
            DisplayArea(
                id: 1,
                name: "主屏",
                workArea: Rect(x: 0, y: 40, width: 2560, height: 1400),
                bounds: Rect(x: 0, y: 0, width: 2560, height: 1440),
                scaleFactor: 2.0,
                isPrimary: true
            ),
            DisplayArea(
                id: 2,
                name: "副屏",
                workArea: Rect(x: 2560, y: 40, width: 1920, height: 1040),
                bounds: Rect(x: 2560, y: 0, width: 1920, height: 1080),
                scaleFactor: 1.0,
                isPrimary: false
            ),
        ]
        let windows = [
            WindowInfo(
                identity: WindowIdentity(id: 101, pid: 1001, threadId: 1, startedTicks: 1, className: "Preview", generation: 0),
                appName: "Preview",
                title: "Spec.pdf",
                bounds: Rect(x: 100, y: 100, width: 900, height: 700),
                displayId: 1
            ),
            WindowInfo(
                identity: WindowIdentity(id: 102, pid: 1001, threadId: 1, startedTicks: 1, className: "Preview", generation: 0),
                appName: "Preview",
                title: "Appendix.pdf",
                bounds: Rect(x: 200, y: 150, width: 900, height: 700),
                displayId: 1
            ),
            WindowInfo(
                identity: WindowIdentity(id: 103, pid: 1002, threadId: 1, startedTicks: 2, className: "Safari", generation: 0),
                appName: "Safari",
                title: "Release Notes",
                bounds: Rect(x: 300, y: 180, width: 1000, height: 760),
                displayId: 2
            ),
            WindowInfo(
                identity: WindowIdentity(id: 104, pid: 1003, threadId: 1, startedTicks: 3, className: "Notes", generation: 0),
                appName: "Notes",
                title: "Minimized Memo",
                bounds: Rect(x: 400, y: 200, width: 600, height: 500),
                displayId: 1,
                minimized: true
            ),
        ]
        return Overview(displays: displays, windows: windows, snapshots: [])
    }

    func testIMECompositionGuardsEnterEscapeAndLetterKeys() {
        let vm = OverviewViewModel()
        vm.open(
            overview: makeSampleOverview(),
            scope: .all,
            previousFrontmostPID: 999,
            pointerLocation: Point(x: 500, y: 500),
            screenCaptureAuthorized: false
        )

        XCTAssertEqual(vm.selectedIds, [101])
        XCTAssertEqual(vm.handleKey(.enter, isComposing: true, columns: 3), .passToIME)
        XCTAssertEqual(vm.handleKey(.escape, isComposing: true, columns: 3), .passToIME)
        XCTAssertEqual(vm.handleKey(.character("w", command: false), isComposing: true, columns: 3), .passToIME)
        XCTAssertEqual(vm.selectedIds, [101])
    }

    func testKeyboardSelectionLayoutLiveGroupSidebarAndUndoFlow() {
        let vm = OverviewViewModel()
        vm.open(
            overview: makeSampleOverview(),
            scope: .all,
            previousFrontmostPID: 555,
            pointerLocation: nil,
            screenCaptureAuthorized: false
        )

        XCTAssertEqual(vm.focusArea, .grid)
        XCTAssertEqual(vm.selectedIds, [101])
        XCTAssertEqual(vm.minimizedWindows.count, 1)

        XCTAssertEqual(vm.handleKey(.character("w", command: false), isComposing: false, columns: 3), .handled)
        XCTAssertEqual(vm.handleKey(.character("e", command: false), isComposing: false, columns: 3), .handled)
        XCTAssertEqual(vm.selectedIds, [101, 102, 103])

        XCTAssertEqual(vm.handleKey(.character("2", command: true), isComposing: false, columns: 3), .handled)
        XCTAssertEqual(vm.layout, .mainAndOthers)

        XCTAssertEqual(vm.handleKey(.character("g", command: true), isComposing: false, columns: 3), .handled)
        XCTAssertTrue(vm.liveGroupEnabled)

        XCTAssertEqual(vm.handleKey(.character("o", command: true), isComposing: false, columns: 3), .handled)
        XCTAssertTrue(vm.isSortSidebarOpen)

        XCTAssertEqual(vm.handleKey(.arrowUp(command: true), isComposing: false, columns: 3), .handled)
        XCTAssertEqual(vm.selectedIds, [101, 103, 102])

        XCTAssertEqual(vm.handleKey(.character("z", command: true), isComposing: false, columns: 3), .handled)
        XCTAssertEqual(vm.selectedIds, [101, 102, 103])

        XCTAssertEqual(vm.handleKey(.character("z", command: true), isComposing: false, columns: 3), .handled)
        XCTAssertFalse(vm.liveGroupEnabled)
    }

    func testLayeredEscapeAndSearchPreservesHiddenSelection() {
        let vm = OverviewViewModel()
        vm.open(
            overview: makeSampleOverview(),
            scope: .all,
            previousFrontmostPID: 777,
            pointerLocation: nil,
            screenCaptureAuthorized: false
        )

        _ = vm.handleKey(.character("w", command: false), isComposing: false, columns: 3)
        XCTAssertEqual(vm.selectedIds, [101, 102])

        vm.setSearchQuery("Safari")
        XCTAssertEqual(vm.filteredWindows.map(\.id), [103])
        XCTAssertEqual(vm.selectedIds, [101, 102])

        _ = vm.handleKey(.character("o", command: true), isComposing: false, columns: 3)
        XCTAssertTrue(vm.isSortSidebarOpen)

        XCTAssertEqual(vm.handleKey(.escape, isComposing: false, columns: 3), .handled)
        XCTAssertEqual(vm.searchQuery, "")
        XCTAssertTrue(vm.isSortSidebarOpen)

        XCTAssertEqual(vm.handleKey(.escape, isComposing: false, columns: 3), .handled)
        XCTAssertFalse(vm.isSortSidebarOpen)

        XCTAssertEqual(
            vm.handleKey(.escape, isComposing: false, columns: 3),
            .dismissedAndRestoreFocus(previousFrontmostPID: 777)
        )
    }

    func testPointerFallbackWhenNoEligibleForegroundWindow() {
        let displays = [
            DisplayArea(id: 1, name: "主屏", workArea: Rect(x: 0, y: 40, width: 2560, height: 1400), bounds: Rect(x: 0, y: 0, width: 2560, height: 1440), scaleFactor: 2.0, isPrimary: true),
            DisplayArea(id: 2, name: "副屏", workArea: Rect(x: 2560, y: 40, width: 1920, height: 1040), bounds: Rect(x: 2560, y: 0, width: 1920, height: 1080), scaleFactor: 1.0, isPrimary: false),
        ]
        let vm = OverviewViewModel()
        vm.open(
            overview: Overview(displays: displays, windows: [], snapshots: []),
            scope: .currentDisplay,
            previousFrontmostPID: nil,
            pointerLocation: Point(x: 3000, y: 300),
            screenCaptureAuthorized: false
        )
        XCTAssertEqual(vm.targetDisplayId, 2)
        XCTAssertTrue(vm.selectedIds.isEmpty)
    }

    func testSearchFieldForwardsStandardCommandEditingShortcuts() {
        let vm = OverviewViewModel()
        vm.open(
            overview: makeSampleOverview(),
            scope: .all,
            previousFrontmostPID: nil,
            pointerLocation: nil,
            screenCaptureAuthorized: false
        )
        _ = vm.handleKey(.character("w", command: false), isComposing: false, columns: 3)
        XCTAssertEqual(vm.selectedIds, [101, 102])

        XCTAssertEqual(vm.handleKey(.character("f", command: true), isComposing: false, columns: 3), .focusSearchField)
        XCTAssertEqual(vm.focusArea, .searchField)

        for editKey in ["a", "c", "v", "x", "z"] {
            XCTAssertEqual(
                vm.handleKey(.character(editKey, command: true), isComposing: false, columns: 3),
                .passToTextField,
                "⌘\(editKey.uppercased()) in search field must pass through to NSTextView"
            )
        }
        XCTAssertEqual(vm.selectedIds, [101, 102], "⌘Z inside search field must not undo window selection")
    }

    func testZeroSuccessArrangeKeepsPanelOpenAndSurfacesPermissionError() {
        final class PermissionDeniedStubClient: PaneSetRPCClientProtocol, @unchecked Sendable {
            func ping() throws {}
            func status() throws -> DaemonStatus { fatalError("unused") }
            func stageCheck(allow: [WindowId]) throws -> StageCheck { fatalError("unused") }
            func stageEnter(allow: [WindowId]) throws -> StageStatus { fatalError("unused") }
            func stageStatus() throws -> StageStatus { fatalError("unused") }
            func stageRelease(windowId: WindowId) throws -> StageStatus { fatalError("unused") }
            func stageExit() throws -> StageStatus { fatalError("unused") }
            func prepareReview(windowIds: [WindowId], displayId: DisplayId?, layout: ArrangementKind, gap: Int32?) throws -> ReviewBundle { fatalError("unused") }
            func restoreReview(bundle: ReviewBundle) throws -> OperationReport { fatalError("unused") }
            func hudOverview() throws -> Overview { fatalError("unused") }
            func overview() throws -> Overview { fatalError("unused") }
            func listSnapshots() throws -> [SnapshotSummary] { [] }
            func arrange(windowIds: [WindowId], displayId: DisplayId?, kind: ArrangementKind, gap: Int32?) throws -> OperationReport {
                OperationReport(
                    outcomes: windowIds.map {
                        WindowOutcome(
                            windowId: $0,
                            title: "Win \($0)",
                            success: false,
                            message: "缺少 macOS 辅助功能（Accessibility）权限，请在系统设置中允许 PaneSet 控制窗口。"
                        )
                    },
                    snapshotId: nil,
                    notice: "没有窗口完成排布，原恢复栈保留。"
                )
            }
            func arrangeMru(count: Int, displayId: DisplayId?, kind: ArrangementKind, gap: Int32?) throws -> OperationReport { fatalError("unused") }
            func arrangeScreen(displayId: DisplayId?, kind: ArrangementKind, gap: Int32?, fallbackDisplay: DisplayId?) throws -> OperationReport { fatalError("unused") }
            func placeWindow(windowId: WindowId, displayId: DisplayId, template: ZoneTemplate, zoneIndex: Int, gap: Int32?, preDrag: PreDragSnapshot?) throws -> OperationReport { fatalError("unused") }
            func undo(steps: Int) throws -> OperationReport { fatalError("unused") }
            func liveGroupCreate(windowIds: [WindowId], displayId: DisplayId?, kind: ArrangementKind, gap: Int32?) throws -> (OperationReport, LiveGroupInfo?) { fatalError("unused") }
            func liveGroupGet() throws -> LiveGroupInfo? { nil }
            func liveGroupResize(seamIndex: Int, ratioBps: UInt16, commit: Bool) throws -> (OperationReport, LiveGroupInfo?) { fatalError("unused") }
            func liveGroupSwap() throws -> (OperationReport, LiveGroupInfo?) { fatalError("unused") }
            func liveGroupReplace(guard: ReplacementGuard?, groupId: UInt64, targetId: WindowId, windowId: WindowId, preDrag: PreDragSnapshot?) throws -> LiveGroupInfo? { fatalError("unused") }
            func liveGroupDissolve(restore: Bool) throws -> (OperationReport, LiveGroupInfo?) { fatalError("unused") }
            func liveGroupSyncScroll(enabled: Bool) throws -> LiveGroupInfo? { fatalError("unused") }
            func shutdown() throws {}
        }

        let vm = OverviewViewModel()
        vm.open(
            overview: makeSampleOverview(),
            scope: .all,
            previousFrontmostPID: nil,
            pointerLocation: nil,
            screenCaptureAuthorized: false
        )
        _ = vm.handleKey(.character("w", command: false), isComposing: false, columns: 3)

        let outcome = vm.handleKey(.enter, isComposing: false, columns: 3, rpcClient: PermissionDeniedStubClient())
        guard case let .submissionFailed(message) = outcome else {
            return XCTFail("expected submissionFailed when 0/N windows succeed, got \(outcome)")
        }
        XCTAssertTrue(message.contains("辅助功能"))
        XCTAssertEqual(vm.statusBanner, message)
    }

    func testCommandCommaOpensSettingsAndCommandRReplacesLiveGroupSlot() {
        let vm = OverviewViewModel()
        let overview = makeSampleOverview()
        let liveGroup = LiveGroupInfo(
            id: 7,
            displayId: 1,
            workArea: Rect(x: 0, y: 40, width: 2560, height: 1400),
            kind: .columns,
            gap: 12,
            memberIds: [101, 102],
            memberBounds: [
                Rect(x: 0, y: 40, width: 1274, height: 1400),
                Rect(x: 1286, y: 40, width: 1274, height: 1400),
            ],
            boundingBox: Rect(x: 0, y: 40, width: 2560, height: 1400),
            seams: [],
            syncScroll: false,
            syncScrollEligible: false,
            syncScrollReason: nil,
            originSnapshotId: 1
        )
        vm.open(
            overview: overview,
            scope: .all,
            previousFrontmostPID: nil,
            pointerLocation: nil,
            screenCaptureAuthorized: false,
            activeLiveGroup: liveGroup,
            defaultLayout: .mainAndOthers,
            defaultGap: 16,
            defaultCreateLiveGroup: true
        )

        XCTAssertEqual(vm.layout, .mainAndOthers)
        XCTAssertEqual(vm.layoutGap, 16)
        XCTAssertTrue(vm.liveGroupEnabled)
        XCTAssertEqual(vm.handleKey(.character(",", command: true), isComposing: false, columns: 3), .openSettings)

        XCTAssertFalse(vm.canReplaceLiveGroupSlot)
        vm.toggleWindowSelection(101)
        vm.toggleWindowSelection(103)
        XCTAssertEqual(vm.selectedIds, [103])
        XCTAssertTrue(vm.canReplaceLiveGroupSlot)
        XCTAssertEqual(vm.replacementSlots.count, 2)

        vm.toggleSortSidebar()
        XCTAssertTrue(vm.isSortSidebarOpen)
        XCTAssertEqual(vm.handleKey(.character("r", command: true), isComposing: false, columns: 3), .handled)
        XCTAssertFalse(vm.isSortSidebarOpen)
        XCTAssertTrue(vm.isReplacingLiveGroupSlot)
        XCTAssertEqual(vm.selectedReplacementSlotIndex, 0)

        XCTAssertEqual(vm.handleKey(.character("r", command: true), isComposing: false, columns: 3), .handled)
        XCTAssertEqual(vm.selectedReplacementSlotIndex, 1)

        XCTAssertEqual(vm.handleKey(.escape, isComposing: false, columns: 3), .handled)
        XCTAssertFalse(vm.isReplacingLiveGroupSlot)
    }
}
