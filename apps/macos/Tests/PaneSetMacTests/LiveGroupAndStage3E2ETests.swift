import Darwin
import Foundation
import XCTest
@testable import PaneSetMacCore

final class LiveGroupAndStage3E2ETests: XCTestCase {
    private static func isUnixSocketConnectBlockedBySandbox(in tempDir: URL) -> Bool {
        let serverFd = socket(AF_UNIX, SOCK_STREAM, 0)
        guard serverFd >= 0 else { return errno == EPERM }
        defer { _ = Darwin.close(serverFd) }

        var addr = sockaddr_un()
        addr.sun_family = sa_family_t(AF_UNIX)
        let probePath = tempDir.appendingPathComponent("probe-\(UUID().uuidString.prefix(6)).sock").path
        let bytes = probePath.utf8CString
        let maxLen = MemoryLayout.size(ofValue: addr.sun_path)
        withUnsafeMutablePointer(to: &addr.sun_path) { ptr in
            ptr.withMemoryRebound(to: CChar.self, capacity: maxLen) { dest in
                for i in 0..<bytes.count { dest[i] = bytes[i] }
            }
        }
        let bindRes = withUnsafePointer(to: &addr) { ptr in
            ptr.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                Darwin.bind(serverFd, $0, socklen_t(MemoryLayout<sockaddr_un>.size))
            }
        }
        if bindRes != 0 {
            return errno == EPERM
        }
        guard Darwin.listen(serverFd, 1) == 0 else {
            return errno == EPERM
        }
        let clientFd = socket(AF_UNIX, SOCK_STREAM, 0)
        guard clientFd >= 0 else { return errno == EPERM }
        defer { _ = Darwin.close(clientFd) }
        let connectRes = withUnsafePointer(to: &addr) { ptr in
            ptr.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                Darwin.connect(clientFd, $0, socklen_t(MemoryLayout<sockaddr_un>.size))
            }
        }
        return connectRes != 0 && errno == EPERM
    }

    private func locatePanesetdBinary() throws -> String {
        let fm = FileManager.default
        if let env = ProcessInfo.processInfo.environment["PANESETD_BIN"], fm.isExecutableFile(atPath: env) {
            return env
        }
        var dir = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        for _ in 0..<8 {
            for profile in ["debug", "release"] {
                let candidate = dir
                    .appendingPathComponent("target")
                    .appendingPathComponent(profile)
                    .appendingPathComponent("panesetd")
                    .path
                if fm.isExecutableFile(atPath: candidate) {
                    return candidate
                }
            }
            dir = dir.deletingLastPathComponent()
        }
        throw XCTSkip("未找到已编译的 panesetd 二进制，请先运行 cargo build -p paneset-daemon")
    }

    func testDeterministicInstanceTokenMatchesRustVector() {
        let identity = WindowIdentity(
            id: 101,
            pid: 2001,
            threadId: 1,
            startedTicks: 20_000,
            className: "PreviewWindow",
            generation: 1
        )
        XCTAssertEqual(identity.instanceToken, 0x54cf061f35eee467)
    }

    func testLiveGroupCalculatorDetentsMinPaneClampingAndReadout() {
        let detent50 = LiveGroupCalculator.applyMagneticDetent(rawBps: 5080, minBps: 1000, maxBps: 9000)
        XCTAssertEqual(detent50.0, 5000)
        XCTAssertEqual(detent50.1, "50 : 50 居中")

        let detent33 = LiveGroupCalculator.applyMagneticDetent(rawBps: 3400, minBps: 1000, maxBps: 9000)
        XCTAssertEqual(detent33.0, 3333)
        XCTAssertEqual(detent33.1, "1 : 2 辅主")

        let detent67 = LiveGroupCalculator.applyMagneticDetent(rawBps: 6550, minBps: 1000, maxBps: 9000)
        XCTAssertEqual(detent67.0, 6667)
        XCTAssertEqual(detent67.1, "2 : 1 主辅")

        let clampedLow = LiveGroupCalculator.applyMagneticDetent(rawBps: 100, minBps: 1200, maxBps: 8800)
        XCTAssertEqual(clampedLow.0, 1200)
        XCTAssertNil(clampedLow.1)

        let group = LiveGroupInfo(
            id: 1,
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
            seams: [
                LiveGroupSeam(
                    index: 0,
                    x: 1280,
                    y: 40,
                    height: 1400,
                    ratioBps: 5000,
                    leftWidth: 1274,
                    rightWidth: 1274,
                    detentLabel: "50 : 50 居中"
                ),
            ],
            syncScroll: false,
            syncScrollEligible: false,
            syncScrollReason: "未验证应用",
            originSnapshotId: 1
        )

        let centered = LiveGroupCalculator.previewSeam(group: group, seamIndex: 0, pointerX: 1295)
        XCTAssertEqual(centered?.ratioBps, 5000)
        XCTAssertEqual(centered?.detentLabel, "50 : 50 居中")
        XCTAssertEqual(centered?.readoutText, "50 : 50    1274 · 1274 px")

        let clampedMin = LiveGroupCalculator.previewSeam(group: group, seamIndex: 0, pointerX: 20)
        XCTAssertNotNil(clampedMin)
        XCTAssertGreaterThanOrEqual(clampedMin?.leftWidth ?? 0, LiveGroupCalculator.minPaneWidth)

        let parked = LiveGroupCalculator.clampToolbarOrigin(
            origin: CGPoint(x: 1180, y: 720),
            toolbarSize: CGSize(width: 420, height: 40),
            workArea: group.workArea,
            seams: group.seams
        )
        let seamCenterAvoid = CGRect(x: 1262, y: 668, width: 36, height: 144)
        let parkedRect = CGRect(origin: parked, size: CGSize(width: 420, height: 40))
        XCTAssertFalse(parkedRect.intersects(seamCenterAvoid))
    }

    func testStage3PlaceWindowUndoAndLiveGroupReplaceE2EWithRealPanesetd() throws {
        let daemonBin = try locatePanesetdBinary()
        let tempDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("paneset-s3-\(UUID().uuidString.prefix(8))")
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        let socketPath = tempDir.appendingPathComponent("d.sock").path
        let stateDir = tempDir.appendingPathComponent("state").path

        let config = DaemonLaunchConfig(
            socketPath: socketPath,
            stateDir: stateDir,
            extraDaemonArgs: ["--mock", "--no-watchdog"],
            extraDaemonEnv: [
                "PANESET_MOCK_PRESET": "six-windows",
                "PANESETD_BIN": daemonBin,
            ]
        )
        let supervisor = DaemonSupervisor(config: config, readyTimeout: 3.0)
        defer {
            supervisor.shutdownIfOwned()
            try? FileManager.default.removeItem(at: tempDir)
        }

        do {
            try supervisor.ensureRunning()
        } catch {
            if ProcessInfo.processInfo.environment["PANESET_ALLOW_SANDBOX_SKIP"] == "1" {
                let isSandboxConnectBlocked = Self.isUnixSocketConnectBlockedBySandbox(in: tempDir)
                if isSandboxConnectBlocked {
                    throw XCTSkip("沙盒环境禁止 Unix socket bind/connect (EPERM)，已按 PANESET_ALLOW_SANDBOX_SKIP=1 跳过")
                }
            }
            throw error
        }

        let client = supervisor.client
        let initialOverview = try client.overview()
        let initialById = Dictionary(uniqueKeysWithValues: initialOverview.windows.map { ($0.id, $0) })

        let arrangeReport = try client.arrange(windowIds: [101, 102], displayId: 1, kind: .columns, gap: 12)
        XCTAssertTrue(arrangeReport.allSucceeded)
        let afterArrange = Dictionary(uniqueKeysWithValues: (try client.overview()).windows.map { ($0.id, $0) })

        let draggedWin = try XCTUnwrap(afterArrange[103])
        let preDrag = PreDragSnapshot(
            bounds: draggedWin.bounds,
            normalBounds: draggedWin.normalBounds,
            displayId: draggedWin.displayId,
            maximized: draggedWin.maximized
        )
        let placeReport = try client.placeWindow(
            windowId: 103,
            displayId: 1,
            template: .mainAndSide,
            zoneIndex: 1,
            gap: 12,
            preDrag: preDrag
        )
        XCTAssertTrue(placeReport.allSucceeded)

        let snaps = try client.listSnapshots()
        XCTAssertEqual(snaps.count, 2)
        XCTAssertEqual(snaps[0].kind, .singleDrop)
        XCTAssertEqual(snaps[1].kind, .arrange)

        let afterPlace = Dictionary(uniqueKeysWithValues: (try client.overview()).windows.map { ($0.id, $0) })
        XCTAssertEqual(afterPlace[101]?.bounds, afterArrange[101]?.bounds)
        XCTAssertEqual(afterPlace[102]?.bounds, afterArrange[102]?.bounds)
        XCTAssertNotEqual(afterPlace[103]?.bounds, preDrag.bounds)

        let undo1 = try client.undo(steps: 1)
        XCTAssertTrue(undo1.allSucceeded)
        let afterUndo1 = Dictionary(uniqueKeysWithValues: (try client.overview()).windows.map { ($0.id, $0) })
        XCTAssertEqual(afterUndo1[103]?.bounds, preDrag.bounds)
        XCTAssertEqual(afterUndo1[101]?.bounds, afterArrange[101]?.bounds)

        let undo2 = try client.undo(steps: 1)
        XCTAssertTrue(undo2.allSucceeded)
        let afterUndo2 = Dictionary(uniqueKeysWithValues: (try client.overview()).windows.map { ($0.id, $0) })
        XCTAssertEqual(afterUndo2[101]?.bounds, initialById[101]?.bounds)
        XCTAssertEqual(afterUndo2[102]?.bounds, initialById[102]?.bounds)

        let (createReport, createdGroup) = try client.liveGroupCreate(
            windowIds: [101, 102],
            displayId: 1,
            kind: .columns,
            gap: 12
        )
        XCTAssertTrue(createReport.allSucceeded)
        let group0 = try XCTUnwrap(createdGroup)
        XCTAssertEqual(group0.memberIds, [101, 102])

        let (streamReport, streamGroup) = try client.liveGroupResize(
            seamIndex: 0,
            ratioBps: 6600,
            commit: false
        )
        XCTAssertTrue(streamReport.allSucceeded)
        XCTAssertEqual(streamGroup?.seams.first?.ratioBps, 6667)

        let (commitReport, commitGroup) = try client.liveGroupResize(
            seamIndex: 0,
            ratioBps: 5050,
            commit: true
        )
        XCTAssertTrue(commitReport.allSucceeded)
        XCTAssertEqual(commitGroup?.seams.first?.ratioBps, 5000)
        XCTAssertEqual(commitGroup?.seams.first?.detentLabel, "50 : 50 居中")

        let (swapReport, swappedGroup) = try client.liveGroupSwap()
        XCTAssertTrue(swapReport.allSucceeded)
        let groupAfterSwap = try XCTUnwrap(swappedGroup)
        XCTAssertEqual(groupAfterSwap.memberIds, [102, 101])

        let liveBeforeReplace = Dictionary(uniqueKeysWithValues: (try client.overview()).windows.map { ($0.id, $0) })
        let sourceWin = try XCTUnwrap(liveBeforeReplace[103])
        let targetWin = try XCTUnwrap(liveBeforeReplace[101])

        let staleGuard = ReplacementGuard(
            sourceInstance: sourceWin.identity.instanceToken,
            targetInstance: targetWin.identity.instanceToken,
            targetBounds: Rect(x: 999, y: 999, width: 100, height: 100)
        )
        XCTAssertThrowsError(
            try client.liveGroupReplace(
                guard: staleGuard,
                groupId: groupAfterSwap.id,
                targetId: targetWin.id,
                windowId: sourceWin.id,
                preDrag: nil
            )
        )
        let intactGroup = try XCTUnwrap(try client.liveGroupGet())
        XCTAssertEqual(intactGroup.memberIds, [102, 101])

        let validGuard = ReplacementGuard(
            sourceInstance: sourceWin.identity.instanceToken,
            targetInstance: targetWin.identity.instanceToken,
            targetBounds: targetWin.bounds
        )
        let sourcePreDrag = PreDragSnapshot(
            bounds: sourceWin.bounds,
            normalBounds: sourceWin.normalBounds,
            displayId: sourceWin.displayId,
            maximized: sourceWin.maximized
        )
        let replacedGroup = try XCTUnwrap(
            try client.liveGroupReplace(
                guard: validGuard,
                groupId: groupAfterSwap.id,
                targetId: targetWin.id,
                windowId: sourceWin.id,
                preDrag: sourcePreDrag
            )
        )
        XCTAssertEqual(replacedGroup.memberIds, [102, 103])

        let undoReplace = try client.undo(steps: 1)
        XCTAssertTrue(undoReplace.allSucceeded)
        let restoredAfterReplaceUndo = try XCTUnwrap(try client.liveGroupGet())
        XCTAssertEqual(restoredAfterReplaceUndo.memberIds, [102, 101])
        let afterReplaceUndoWindows = Dictionary(uniqueKeysWithValues: (try client.overview()).windows.map { ($0.id, $0) })
        XCTAssertEqual(afterReplaceUndoWindows[103]?.bounds, sourcePreDrag.bounds)

        let replacedAgain = try XCTUnwrap(
            try client.liveGroupReplace(
                guard: validGuard,
                groupId: restoredAfterReplaceUndo.id,
                targetId: targetWin.id,
                windowId: sourceWin.id,
                preDrag: nil
            )
        )
        XCTAssertEqual(replacedAgain.memberIds, [102, 103])

        let (dissolveReport, dissolvedGroup) = try client.liveGroupDissolve(restore: true)
        XCTAssertTrue(dissolveReport.allSucceeded)
        XCTAssertNil(dissolvedGroup)
        XCTAssertNil(try client.liveGroupGet())
    }
}
