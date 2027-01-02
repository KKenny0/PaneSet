import AppKit
import CoreGraphics
import Darwin
import Foundation
import XCTest
@testable import PaneSetMacCore

final class IpcClientAndSixWindowE2ETests: XCTestCase {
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

    func testSixWindowEndToEndWithRealPanesetdDaemon() throws {
        let daemonBin = try locatePanesetdBinary()
        let tempDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("paneset-e2e-\(UUID().uuidString.prefix(8))")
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

        try supervisor.ensureRunning()
        XCTAssertTrue(supervisor.spawnedBySelf)
        try supervisor.client.ping()

        let status = try supervisor.client.status()
        XCTAssertEqual(status.windowCount, 6)
        XCTAssertEqual(status.displayCount, 2)

        let initialOverview = try supervisor.client.hudOverview()
        XCTAssertEqual(initialOverview.windows.count, 6)
        let previewWindows = initialOverview.windows.filter { $0.appName == "Preview" }
        XCTAssertEqual(previewWindows.count, 2, "六窗夹具应包含同一应用的两扇不同标题窗口")
        guard previewWindows.count == 2 else { return }
        XCTAssertNotEqual(previewWindows[0].title, previewWindows[1].title)

        let initialBoundsById = Dictionary(uniqueKeysWithValues: initialOverview.windows.map { ($0.id, $0.bounds) })

        let vm = OverviewViewModel()
        let originalFrontmostPID: Int32 = 4242
        vm.open(
            overview: initialOverview,
            scope: .all,
            previousFrontmostPID: originalFrontmostPID,
            pointerLocation: Point(x: 300, y: 300),
            screenCaptureAuthorized: false
        )

        XCTAssertEqual(vm.selectedIds, [101])
        XCTAssertEqual(vm.targetDisplayId, 1)
        let cards = vm.cardItems(columns: 3)
        XCTAssertEqual(cards.count, 6)
        XCTAssertTrue(cards.allSatisfy { $0.usesFallbackIconCard && !$0.window.title.isEmpty && !$0.window.appName.isEmpty })

        let keyFor102 = try XCTUnwrap(cards.first(where: { $0.window.id == 102 })?.keyHint)
        let keyFor103 = try XCTUnwrap(cards.first(where: { $0.window.id == 103 })?.keyHint)
        XCTAssertEqual(vm.handleKey(.character(keyFor102.lowercased(), command: false), isComposing: false, columns: 3), .handled)
        XCTAssertEqual(vm.handleKey(.character(keyFor103.lowercased(), command: false), isComposing: false, columns: 3), .handled)
        XCTAssertEqual(vm.handleKey(.character("2", command: true), isComposing: false, columns: 3), .handled)
        XCTAssertEqual(vm.selectedIds, [101, 102, 103])
        XCTAssertEqual(vm.layout, .mainAndOthers)

        let duringPreview = try supervisor.client.overview()
        for win in duringPreview.windows {
            XCTAssertEqual(win.bounds, initialBoundsById[win.id], "预览期间窗口 \(win.id) 不得被移动")
        }

        let submitOutcome = vm.handleKey(.enter, isComposing: false, columns: 3, rpcClient: supervisor.client)
        guard case let .submitted(report) = submitOutcome else {
            return XCTFail("期望提交成功，实际返回：\(submitOutcome)")
        }
        XCTAssertTrue(report.allSucceeded)

        let afterArrange = try supervisor.client.overview()
        let primaryWorkArea = initialOverview.displays.first(where: \.isPrimary)!.workArea
        let expectedThree = try LayoutCalculator.arrange(
            area: primaryWorkArea,
            count: 3,
            kind: .mainAndOthers,
            gap: LayoutCalculator.defaultGap
        )
        let afterById = Dictionary(uniqueKeysWithValues: afterArrange.windows.map { ($0.id, $0.bounds) })
        XCTAssertEqual(afterById[101], expectedThree[0])
        XCTAssertEqual(afterById[102], expectedThree[1])
        XCTAssertEqual(afterById[103], expectedThree[2])
        for untouchedId: WindowId in [104, 105, 106] {
            XCTAssertEqual(afterById[untouchedId], initialBoundsById[untouchedId], "未选中的窗口 \(untouchedId) 不得被移动")
        }

        let undoReport = try supervisor.client.undo(steps: 1)
        XCTAssertTrue(undoReport.allSucceeded)
        let afterUndo = try supervisor.client.overview()
        for win in afterUndo.windows {
            XCTAssertEqual(win.bounds, initialBoundsById[win.id], "撤销后窗口 \(win.id) 应完全恢复原始位置与尺寸")
        }

        vm.open(
            overview: afterUndo,
            scope: .all,
            previousFrontmostPID: originalFrontmostPID,
            pointerLocation: Point(x: 300, y: 300),
            screenCaptureAuthorized: false
        )
        let escOutcome = vm.handleKey(.escape, isComposing: false, columns: 3, rpcClient: supervisor.client)
        XCTAssertEqual(escOutcome, .dismissedAndRestoreFocus(previousFrontmostPID: originalFrontmostPID))
        let afterCancel = try supervisor.client.overview()
        for win in afterCancel.windows {
            XCTAssertEqual(win.bounds, initialBoundsById[win.id])
        }
    }

    func testMutatingRequestIncompleteTriggersReadbackWithoutRetryingMutation() throws {
        let tempDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("paneset-eof-\(UUID().uuidString.prefix(8))")
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }
        let socketPath = tempDir.appendingPathComponent("eof.sock").path

        let serverFd = socket(AF_UNIX, SOCK_STREAM, 0)
        XCTAssertGreaterThanOrEqual(serverFd, 0)
        defer { _ = Darwin.close(serverFd) }

        var addr = sockaddr_un()
        addr.sun_family = sa_family_t(AF_UNIX)
        let bytes = socketPath.utf8CString
        let sunPathCap = MemoryLayout.size(ofValue: addr.sun_path)
        withUnsafeMutablePointer(to: &addr.sun_path) { ptr in
            ptr.withMemoryRebound(to: CChar.self, capacity: sunPathCap) { dest in
                for i in 0..<bytes.count { dest[i] = bytes[i] }
            }
        }
        let bindRes = withUnsafePointer(to: &addr) { ptr in
            ptr.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                Darwin.bind(serverFd, $0, socklen_t(MemoryLayout<sockaddr_un>.size))
            }
        }
        XCTAssertEqual(bindRes, 0)
        XCTAssertEqual(Darwin.listen(serverFd, 4), 0)

        final class CapturedRequests: @unchecked Sendable {
            private let lock = NSLock()
            private var items: [String] = []
            func append(_ value: String) {
                lock.lock()
                items.append(value)
                lock.unlock()
            }
            func snapshot() -> [String] {
                lock.lock()
                defer { lock.unlock() }
                return items
            }
        }
        let capturedRequests = CapturedRequests()
        let serverDone = expectation(description: "mock EOF server finished")

        DispatchQueue.global().async {
            defer { serverDone.fulfill() }
            for i in 0..<2 {
                let conn = Darwin.accept(serverFd, nil, nil)
                guard conn >= 0 else { break }
                var buf = [UInt8](repeating: 0, count: 4096)
                let n = Darwin.read(conn, &buf, buf.count)
                if n > 0, let text = String(bytes: buf[0..<n], encoding: .utf8) {
                    capturedRequests.append(text)
                }
                if i == 0 {
                    // First connection (mutating arrange): drop immediately to simulate EOF after write.
                    _ = Darwin.close(conn)
                } else {
                    // Second connection (readback overview): respond with empty overview.
                    let resp = #"{"id":2,"payload":{"Ok":{"type":"overview","data":{"displays":[],"windows":[],"snapshots":[]}}}}"# + "\n"
                    resp.utf8CString.withUnsafeBufferPointer { raw in
                        _ = Darwin.write(conn, raw.baseAddress, resp.utf8.count)
                    }
                    _ = Darwin.close(conn)
                }
            }
        }

        let client = UnixSocketClient(socketPath: socketPath, timeoutSeconds: 1.5)
        do {
            _ = try client.arrange(windowIds: [1, 2], displayId: 1, kind: .columns, gap: 12)
            XCTFail("期望返回 incomplete 错误")
        } catch let PaneSetRPCError.incomplete(_, recoveredOverview, _) {
            XCTAssertNotNil(recoveredOverview, "修改类请求失联后应自动重读一次 overview")
        } catch {
            XCTFail("未预期的错误类型：\(error)")
        }

        wait(for: [serverDone], timeout: 2.0)
        let captured = capturedRequests.snapshot()
        XCTAssertEqual(captured.count, 2)
        XCTAssertTrue(captured[0].contains("\"arrange\""))
        XCTAssertTrue(captured[1].contains("\"overview\""), "失联后只允许重读 overview，禁止盲目重发 arrange")
    }

    @MainActor
    func testSelfOwnedSixAppKitWindowsFallbackIconCardGeneration() {
        let _ = NSApplication.shared
        var ownedWindows: [NSWindow] = []
        defer {
            for w in ownedWindows { w.close() }
        }

        for idx in 1...6 {
            let win = NSWindow(
                contentRect: NSRect(x: 80 + idx * 30, y: 120 + idx * 20, width: 320, height: 220),
                styleMask: [.titled, .closable, .resizable],
                backing: .buffered,
                defer: false
            )
            win.title = "PaneSet SelfTest Window \(idx)"
            win.isReleasedWhenClosed = false
            ownedWindows.append(win)
        }

        XCTAssertEqual(ownedWindows.count, 6)
        let ownPID = UInt32(ProcessInfo.processInfo.processIdentifier)
        let appIcon = NSRunningApplication(processIdentifier: pid_t(ownPID))?.icon
            ?? NSImage(systemSymbolName: "macwindow", accessibilityDescription: nil)
        XCTAssertNotNil(appIcon)

        let windowInfos: [WindowInfo] = ownedWindows.enumerated().map { idx, win in
            WindowInfo(
                identity: WindowIdentity(
                    id: UInt64(win.windowNumber > 0 ? win.windowNumber : idx + 1),
                    pid: ownPID,
                    threadId: 1,
                    startedTicks: 0,
                    className: "NSWindow",
                    generation: 0
                ),
                appName: "PaneSetSelfTest",
                title: win.title,
                bounds: Rect(
                    x: Int32(win.frame.origin.x),
                    y: Int32(win.frame.origin.y),
                    width: Int32(win.frame.size.width),
                    height: Int32(win.frame.size.height)
                ),
                displayId: 1
            )
        }

        let display = DisplayArea(
            id: 1,
            name: "主屏",
            workArea: Rect(x: 0, y: 25, width: 1920, height: 1055),
            bounds: Rect(x: 0, y: 0, width: 1920, height: 1080),
            scaleFactor: 2.0,
            isPrimary: true
        )
        let vm = OverviewViewModel()
        vm.open(
            overview: Overview(displays: [display], windows: windowInfos, snapshots: []),
            scope: .all,
            previousFrontmostPID: nil,
            pointerLocation: nil,
            screenCaptureAuthorized: false
        )
        let cards = vm.cardItems(columns: 3)
        XCTAssertEqual(cards.count, 6)
        XCTAssertTrue(cards.allSatisfy(\.usesFallbackIconCard))
        XCTAssertEqual(cards.map(\.keyHint), ["Q", "W", "E", "A", "S", "D"])
    }
}
