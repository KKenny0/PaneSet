import Darwin
import Foundation
import XCTest
@testable import PaneSetMacCore

private struct MockDesktopSnapshotPayload: Codable {
    var displays: [DisplayArea]
    var windows: [WindowInfo]
    var foreground: WindowId?
}

final class StageAndReviewTests: XCTestCase {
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

    func testReviewBundleFlattenedWireFormatAndPrivacyInvariant() throws {
        let id1 = WindowIdentity(
            id: 101,
            pid: 1001,
            threadId: 1,
            startedTicks: 10_000,
            className: "Chrome_WidgetWin_1",
            generation: 1
        )
        let id2 = WindowIdentity(
            id: 103,
            pid: 1003,
            threadId: 1,
            startedTicks: 10_002,
            className: "XLMAIN",
            generation: 2
        )
        let bundle = ReviewBundle(
            version: 2,
            windows: [
                ReviewWindow(identity: id1, instance: id1.instanceToken),
                ReviewWindow(identity: id2, instance: nil),
            ],
            displayId: 2,
            displayName: "显示器 2",
            layout: .columns,
            gap: 12
        )

        let data = try JSONEncoder().encode(bundle)
        let jsonString = try XCTUnwrap(String(data: data, encoding: .utf8))
        for forbidden in ["\"identity\"", "\"title\"", "\"app_name\"", "\"bounds\""] {
            XCTAssertFalse(jsonString.contains(forbidden), "unexpected key \(forbidden) in \(jsonString)")
        }

        let rootObj = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
        XCTAssertEqual(
            Set(rootObj.keys),
            ["version", "windows", "display_id", "display_name", "layout", "gap"]
        )
        let windowsArr = try XCTUnwrap(rootObj["windows"] as? [[String: Any]])
        XCTAssertEqual(windowsArr.count, 2)
        XCTAssertEqual(
            Set(windowsArr[0].keys),
            ["id", "pid", "thread_id", "started_ticks", "class_name", "generation", "instance"]
        )
        XCTAssertEqual(
            Set(windowsArr[1].keys),
            ["id", "pid", "thread_id", "started_ticks", "class_name", "generation"]
        )

        let decoded = try JSONDecoder().decode(ReviewBundle.self, from: data)
        XCTAssertEqual(decoded, bundle)

        XCTAssertFalse(RPCCommand.stageCheck(allow: [101]).isMutating)
        XCTAssertTrue(RPCCommand.stageEnter(allow: [101]).isMutating)
        XCTAssertFalse(RPCCommand.stageStatus.isMutating)
        XCTAssertTrue(RPCCommand.stageRelease(windowId: 102).isMutating)
        XCTAssertTrue(RPCCommand.stageExit.isMutating)
        XCTAssertFalse(RPCCommand.prepareReview(windowIds: [101], displayId: nil, layout: .columns, gap: nil).isMutating)
        XCTAssertTrue(RPCCommand.restoreReview(bundle: bundle).isMutating)

        let minimalStageJSON = Data(#"{"phase":"idle","allowed":[],"hidden":[]}"#.utf8)
        let minimalStage = try JSONDecoder().decode(StageStatus.self, from: minimalStageJSON)
        XCTAssertEqual(minimalStage.phase, .idle)
        XCTAssertTrue(minimalStage.sources.isEmpty)
        XCTAssertTrue(minimalStage.blocked.isEmpty)

        let stageCheckWire = try JSONSerialization.jsonObject(
            with: JSONEncoder().encode(RPCRequest(id: 1, command: .stageCheck(allow: [101])))
        ) as? [String: Any]
        let stageCheckCmd = try XCTUnwrap(stageCheckWire?["command"] as? [String: Any])
        XCTAssertEqual(stageCheckCmd["type"] as? String, "stage-check")
        XCTAssertEqual(stageCheckCmd["allow"] as? [Int], [101])

        let stageReleaseWire = try JSONSerialization.jsonObject(
            with: JSONEncoder().encode(RPCRequest(id: 2, command: .stageRelease(windowId: 102)))
        ) as? [String: Any]
        let stageReleaseCmd = try XCTUnwrap(stageReleaseWire?["command"] as? [String: Any])
        XCTAssertEqual(stageReleaseCmd["type"] as? String, "stage-release")
        XCTAssertEqual(stageReleaseCmd["window_id"] as? Int, 102)

        let prepareWire = try JSONSerialization.jsonObject(
            with: JSONEncoder().encode(
                RPCRequest(
                    id: 3,
                    command: .prepareReview(windowIds: [101, 103], displayId: 2, layout: .columns, gap: 12)
                )
            )
        ) as? [String: Any]
        let prepareCmd = try XCTUnwrap(prepareWire?["command"] as? [String: Any])
        XCTAssertEqual(prepareCmd["type"] as? String, "prepare-review")
        XCTAssertEqual(prepareCmd["window_ids"] as? [Int], [101, 103])
        XCTAssertEqual(prepareCmd["display_id"] as? Int, 2)
        XCTAssertEqual(prepareCmd["layout"] as? String, "columns")
        XCTAssertEqual(prepareCmd["gap"] as? Int, 12)

        let restoreWire = try JSONSerialization.jsonObject(
            with: JSONEncoder().encode(RPCRequest(id: 4, command: .restoreReview(bundle: bundle)))
        ) as? [String: Any]
        let restoreCmd = try XCTUnwrap(restoreWire?["command"] as? [String: Any])
        XCTAssertEqual(restoreCmd["type"] as? String, "restore-review")
        XCTAssertNotNil(restoreCmd["bundle"] as? [String: Any])

        let stageCheckRespJSON = Data(
            #"{"id":1,"payload":{"Ok":{"type":"stage-check","data":{"allowed":[101],"hide_candidates":[102,103],"elevated":[],"unavailable":[],"watchdog_ready":true}}}}"#.utf8
        )
        let decodedCheckResp = try JSONDecoder().decode(RPCResponse.self, from: stageCheckRespJSON)
        XCTAssertEqual(
            decodedCheckResp.payload,
            .ok(.stageCheck(StageCheck(
                allowed: [101],
                hideCandidates: [102, 103],
                elevated: [],
                unavailable: [],
                watchdogReady: true
            )))
        )

        let stageRespJSON = Data(
            #"{"id":2,"payload":{"Ok":{"type":"stage","data":{"sources":[{"identity":{"id":101,"pid":1001,"thread_id":1,"started_ticks":10000,"class_name":"Chrome_WidgetWin_1","generation":1},"token":\#(id1.instanceToken)}],"phase":"active","allowed":[101],"hidden":[102,103],"blocked":[]}}}}"#.utf8
        )
        let decodedStageResp = try JSONDecoder().decode(RPCResponse.self, from: stageRespJSON)
        XCTAssertEqual(
            decodedStageResp.payload,
            .ok(.stage(StageStatus(
                sources: [StageSource(identity: id1, token: id1.instanceToken)],
                phase: .active,
                allowed: [101],
                hidden: [102, 103],
                blocked: []
            )))
        )

        let reviewRespData = try JSONSerialization.data(
            withJSONObject: [
                "id": 3,
                "payload": [
                    "Ok": [
                        "type": "review",
                        "data": rootObj,
                    ],
                ],
            ]
        )
        let decodedReviewResp = try JSONDecoder().decode(RPCResponse.self, from: reviewRespData)
        XCTAssertEqual(decodedReviewResp.payload, .ok(.review(bundle)))
    }

    func testStageOutputStateMachineFailClosedBlackoutTransitions() {
        let validIdentity = WindowIdentity(
            id: 101,
            pid: 1001,
            threadId: 1,
            startedTicks: 10_000,
            className: "Chrome_WidgetWin_1",
            generation: 1
        )
        let validSource = StageSource(identity: validIdentity, token: validIdentity.instanceToken)

        var sm = StageOutputStateMachine()
        XCTAssertEqual(sm.backgroundRGB.0, 0)
        XCTAssertEqual(sm.backgroundRGB.1, 0)
        XCTAssertEqual(sm.backgroundRGB.2, 0)
        XCTAssertFalse(sm.hasVisibleFrame)
        XCTAssertTrue(sm.shouldClearFrameContentsImmediately)

        sm.beginSession(source: validSource, screenCaptureAuthorized: false)
        XCTAssertEqual(sm.blackoutReason, .permissionDenied)
        XCTAssertFalse(sm.hasVisibleFrame)
        XCTAssertTrue(sm.shouldClearFrameContentsImmediately)
        XCTAssertEqual(sm.backgroundRGB.0, 0)
        XCTAssertEqual(sm.backgroundRGB.1, 0)
        XCTAssertEqual(sm.backgroundRGB.2, 0)
        XCTAssertFalse(
            sm.acceptFrame(
                windowId: validIdentity.id,
                instanceToken: validSource.token,
                sessionEpoch: sm.sessionEpoch,
                screenCaptureAuthorized: true
            )
        )

        let badSource = StageSource(identity: validIdentity, token: validSource.token &+ 1)
        sm.beginSession(source: badSource, screenCaptureAuthorized: true)
        XCTAssertEqual(sm.blackoutReason, .windowClosedOrIdentityChanged)
        XCTAssertFalse(sm.hasVisibleFrame)

        sm.beginSession(source: validSource, screenCaptureAuthorized: true)
        let epoch1 = sm.sessionEpoch
        XCTAssertEqual(sm.mode, .awaitingFirstFrame(source: validSource, sessionEpoch: epoch1))
        XCTAssertFalse(sm.hasVisibleFrame)
        XCTAssertTrue(sm.shouldClearFrameContentsImmediately)

        XCTAssertFalse(sm.validateShareableWindow(windowId: 999, ownerPID: validIdentity.pid, sessionEpoch: epoch1))
        XCTAssertEqual(sm.blackoutReason, .shareableWindowMissing)
        XCTAssertFalse(sm.hasVisibleFrame)

        sm.beginSession(source: validSource, screenCaptureAuthorized: true)
        let epoch2 = sm.sessionEpoch
        XCTAssertTrue(
            sm.validateShareableWindow(
                windowId: validIdentity.id,
                ownerPID: validIdentity.pid,
                sessionEpoch: epoch2
            )
        )
        XCTAssertTrue(
            sm.acceptFrame(
                windowId: validIdentity.id,
                instanceToken: validSource.token,
                sessionEpoch: epoch2,
                screenCaptureAuthorized: true
            )
        )
        XCTAssertEqual(sm.mode, .streaming(source: validSource, sessionEpoch: epoch2, frameCount: 1))
        XCTAssertTrue(sm.hasVisibleFrame)
        XCTAssertFalse(sm.shouldClearFrameContentsImmediately)

        XCTAssertFalse(
            sm.acceptFrame(
                windowId: 999,
                instanceToken: validSource.token,
                sessionEpoch: epoch2,
                screenCaptureAuthorized: true
            )
        )
        XCTAssertFalse(
            sm.acceptFrame(
                windowId: validIdentity.id,
                instanceToken: validSource.token &+ 1,
                sessionEpoch: epoch2,
                screenCaptureAuthorized: true
            )
        )
        XCTAssertFalse(
            sm.acceptFrame(
                windowId: validIdentity.id,
                instanceToken: validSource.token,
                sessionEpoch: epoch1,
                screenCaptureAuthorized: true
            )
        )
        XCTAssertEqual(sm.mode, .streaming(source: validSource, sessionEpoch: epoch2, frameCount: 1))

        XCTAssertFalse(
            sm.acceptFrame(
                windowId: validIdentity.id,
                instanceToken: validSource.token,
                sessionEpoch: epoch2,
                screenCaptureAuthorized: false
            )
        )
        XCTAssertEqual(sm.blackoutReason, .permissionDenied)
        XCTAssertFalse(sm.hasVisibleFrame)
        XCTAssertTrue(sm.shouldClearFrameContentsImmediately)

        sm.beginSession(source: validSource, screenCaptureAuthorized: true)
        let epoch3 = sm.sessionEpoch
        XCTAssertTrue(
            sm.acceptFrame(
                windowId: validIdentity.id,
                instanceToken: validSource.token,
                sessionEpoch: epoch3,
                screenCaptureAuthorized: true
            )
        )
        sm.handleStreamError("target window closed")
        XCTAssertEqual(sm.blackoutReason, .streamStopped(detail: "target window closed"))
        XCTAssertFalse(sm.hasVisibleFrame)
        XCTAssertTrue(sm.shouldClearFrameContentsImmediately)
        XCTAssertFalse(
            sm.acceptFrame(
                windowId: validIdentity.id,
                instanceToken: validSource.token,
                sessionEpoch: epoch3,
                screenCaptureAuthorized: true
            )
        )

        sm.beginSession(source: validSource, screenCaptureAuthorized: true)
        let epoch4 = sm.sessionEpoch
        XCTAssertTrue(
            sm.acceptFrame(
                windowId: validIdentity.id,
                instanceToken: validSource.token,
                sessionEpoch: epoch4,
                screenCaptureAuthorized: true
            )
        )
        sm.handleDaemonDisconnected()
        XCTAssertEqual(sm.blackoutReason, .daemonDisconnected)
        XCTAssertFalse(sm.hasVisibleFrame)
        XCTAssertTrue(sm.shouldClearFrameContentsImmediately)

        sm.beginSession(source: validSource, screenCaptureAuthorized: true)
        let epoch5 = sm.sessionEpoch
        XCTAssertTrue(
            sm.acceptFrame(
                windowId: validIdentity.id,
                instanceToken: validSource.token,
                sessionEpoch: epoch5,
                screenCaptureAuthorized: true
            )
        )
        let rotatedIdentity = WindowIdentity(
            id: 101,
            pid: 1001,
            threadId: 1,
            startedTicks: 99_999,
            className: "Chrome_WidgetWin_1",
            generation: 2
        )
        sm.reconcileDaemonStageStatus(
            StageStatus(
                sources: [StageSource(identity: rotatedIdentity, token: rotatedIdentity.instanceToken)],
                phase: .active,
                allowed: [101],
                hidden: [102],
                blocked: []
            )
        )
        XCTAssertEqual(sm.blackoutReason, .windowClosedOrIdentityChanged)
        XCTAssertFalse(sm.hasVisibleFrame)
        XCTAssertTrue(sm.shouldClearFrameContentsImmediately)

        sm.reconcileDaemonStageStatus(
            StageStatus(sources: [], phase: .idle, allowed: [], hidden: [], blocked: [])
        )
        XCTAssertEqual(sm.mode, .idle)
        XCTAssertFalse(sm.hasVisibleFrame)

        sm.beginSession(source: validSource, screenCaptureAuthorized: true)
        let epoch6 = sm.sessionEpoch
        sm.reportShareableWindowMissing(sessionEpoch: epoch6)
        XCTAssertEqual(sm.blackoutReason, .shareableWindowMissing)
        XCTAssertFalse(sm.hasVisibleFrame)

        sm.beginSession(source: validSource, screenCaptureAuthorized: true)
        sm.reconcileScreenCapturePermission(authorized: false)
        XCTAssertEqual(sm.blackoutReason, .permissionDenied)
        XCTAssertTrue(sm.blackoutReason?.requiresPermissionAction == true)

        let defaultConfig = DaemonLaunchConfig.fromProcessEnvironment(arguments: ["PaneSet"], environment: [:])
        XCTAssertEqual(defaultConfig.extraDaemonArgs, ["--enable-stage"])
        let disabledConfig = DaemonLaunchConfig.fromProcessEnvironment(
            arguments: ["PaneSet", "--no-stage"],
            environment: [:]
        )
        XCTAssertTrue(disabledConfig.extraDaemonArgs.isEmpty)

        sm.stopSession()
        XCTAssertEqual(sm.mode, .idle)
        XCTAssertFalse(sm.hasVisibleFrame)
    }

    func testReviewSaveExternalDisplayUnplugPrimaryFallbackUndoAndSameTitleRejectionE2E() throws {
        let daemonBin = try locatePanesetdBinary()
        let tempDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("paneset-s4b-rev-\(UUID().uuidString.prefix(8))")
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer {
            try? FileManager.default.removeItem(at: tempDir)
        }
        if Self.isUnixSocketConnectBlockedBySandbox(in: tempDir) {
            throw XCTSkip("沙盒环境禁止 Unix socket bind/connect (EPERM)，跳过实时守护进程测试")
        }

        let socketPath = tempDir.appendingPathComponent("d.sock").path
        let stateDir = tempDir.appendingPathComponent("state").path
        let overrideFile = tempDir.appendingPathComponent("mock_state.json")
        let reviewFile = tempDir.appendingPathComponent("sample.paneset-review.json")

        let config = DaemonLaunchConfig(
            socketPath: socketPath,
            stateDir: stateDir,
            extraDaemonArgs: ["--mock", "--no-watchdog"],
            extraDaemonEnv: [
                "PANESETD_BIN": daemonBin,
                "PANESET_MOCK_STATE_FILE": overrideFile.path,
            ]
        )
        let supervisor = DaemonSupervisor(config: config, readyTimeout: 3.0)
        defer {
            supervisor.shutdownIfOwned()
        }

        try supervisor.ensureRunning()

        let client = supervisor.client
        let initialOverview = try client.overview()
        let initById = Dictionary(uniqueKeysWithValues: initialOverview.windows.map { ($0.id, $0) })
        let init101 = try XCTUnwrap(initById[101])
        let init103 = try XCTUnwrap(initById[103])

        let bundle = try client.prepareReview(
            windowIds: [101, 103],
            displayId: 2,
            layout: .columns,
            gap: 12
        )
        XCTAssertEqual(bundle.version, 2)
        XCTAssertEqual(bundle.displayId, 2)
        XCTAssertEqual(bundle.windows.count, 2)
        XCTAssertTrue(bundle.windows.allSatisfy { ($0.instance ?? 0) != 0 })

        let savedData = try JSONEncoder().encode(bundle)
        try savedData.write(to: reviewFile)
        let savedText = try XCTUnwrap(String(data: savedData, encoding: .utf8))
        for forbidden in [
            "\"title\"",
            "\"app_name\"",
            "Q4 Financial Model",
            "Valuation_Summary",
            "Excel",
        ] {
            XCTAssertFalse(savedText.contains(forbidden), "saved review leaked \(forbidden)")
        }

        let unpluggedSnapshot = MockDesktopSnapshotPayload(
            displays: initialOverview.displays.filter { $0.id != 2 },
            windows: initialOverview.windows,
            foreground: 101
        )
        try JSONEncoder().encode(unpluggedSnapshot).write(to: overrideFile)

        let loadedBundle = try JSONDecoder().decode(ReviewBundle.self, from: Data(contentsOf: reviewFile))
        let restoreReport = try client.restoreReview(bundle: loadedBundle)
        XCTAssertTrue(restoreReport.allSucceeded)
        XCTAssertNotNil(restoreReport.snapshotId)

        let afterRestore = Dictionary(uniqueKeysWithValues: (try client.overview()).windows.map { ($0.id, $0) })
        XCTAssertEqual(afterRestore[101]?.displayId, 1)
        XCTAssertEqual(afterRestore[103]?.displayId, 1)
        XCTAssertEqual(afterRestore[101]?.bounds, Rect(x: 0, y: 40, width: 1274, height: 1400))
        XCTAssertEqual(afterRestore[103]?.bounds, Rect(x: 1286, y: 40, width: 1274, height: 1400))

        let undoReport = try client.undo(steps: 1)
        XCTAssertTrue(undoReport.allSucceeded)
        let afterUndo = Dictionary(uniqueKeysWithValues: (try client.overview()).windows.map { ($0.id, $0) })
        XCTAssertEqual(afterUndo[101]?.bounds, init101.bounds)
        XCTAssertEqual(afterUndo[103]?.bounds, init103.bounds)

        var recreatedWindows = initialOverview.windows
        if let idx = recreatedWindows.firstIndex(where: { $0.id == 103 }) {
            XCTAssertEqual(recreatedWindows[idx].title, "Valuation_Summary.xlsx")
            XCTAssertEqual(recreatedWindows[idx].appName, "Excel")
            recreatedWindows[idx].identity.startedTicks += 8_000
            recreatedWindows[idx].identity.generation = 0
        }
        let recreatedSnapshot = MockDesktopSnapshotPayload(
            displays: initialOverview.displays.filter { $0.id != 2 },
            windows: recreatedWindows,
            foreground: 101
        )
        try JSONEncoder().encode(recreatedSnapshot).write(to: overrideFile)

        do {
            _ = try client.restoreReview(bundle: loadedBundle)
            XCTFail("recreated same-title window must fail with review-stale")
        } catch let PaneSetRPCError.daemon(code, _) {
            XCTAssertEqual(code, "review-stale")
        }

        let afterReject = Dictionary(uniqueKeysWithValues: (try client.overview()).windows.map { ($0.id, $0) })
        XCTAssertEqual(afterReject[101]?.bounds, init101.bounds)
        XCTAssertEqual(afterReject[103]?.bounds, init103.bounds)
    }

    func testSwiftClientStageModeLifecycleE2E() throws {
        let daemonBin = try locatePanesetdBinary()
        let watchdogBin = URL(fileURLWithPath: daemonBin)
            .deletingLastPathComponent()
            .appendingPathComponent("paneset-watchdog")
            .path
        guard FileManager.default.isExecutableFile(atPath: watchdogBin) else {
            throw XCTSkip("未找到同目录 paneset-watchdog 二进制，请先运行 cargo build --bin paneset-watchdog")
        }

        let tempDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("paneset-s4b-stg-\(UUID().uuidString.prefix(8))")
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer {
            try? FileManager.default.removeItem(at: tempDir)
        }
        if Self.isUnixSocketConnectBlockedBySandbox(in: tempDir) {
            throw XCTSkip("沙盒环境禁止 Unix socket bind/connect (EPERM)，跳过实时守护进程测试")
        }

        let socketPath = tempDir.appendingPathComponent("d.sock").path
        let stateDir = tempDir.appendingPathComponent("state").path

        let config = DaemonLaunchConfig(
            socketPath: socketPath,
            stateDir: stateDir,
            extraDaemonArgs: ["--mock", "--enable-stage"],
            extraDaemonEnv: ["PANESETD_BIN": daemonBin]
        )
        let supervisor = DaemonSupervisor(config: config, readyTimeout: 3.0)
        defer {
            supervisor.shutdownIfOwned()
        }

        try supervisor.ensureRunning()

        let client = supervisor.client
        let deadline = Date().addingTimeInterval(2.5)
        var watchdogReady = false
        while Date() < deadline {
            if let st = try? client.status(), st.watchdogReady {
                watchdogReady = true
                break
            }
            Thread.sleep(forTimeInterval: 0.02)
        }
        XCTAssertTrue(watchdogReady, "daemon must report watchdogReady == true")

        let check = try client.stageCheck(allow: [101])
        XCTAssertEqual(check.allowed, [101])
        XCTAssertEqual(Set(check.hideCandidates), Set([102, 103]))
        XCTAssertTrue(check.watchdogReady)

        let entered = try client.stageEnter(allow: [101])
        XCTAssertEqual(entered.phase, .active)
        XCTAssertEqual(entered.allowed, [101])
        XCTAssertEqual(Set(entered.hidden), Set([102, 103]))
        XCTAssertEqual(entered.sources.count, 1)

        let primarySource = try XCTUnwrap(entered.sources.first)
        XCTAssertEqual(primarySource.identity.id, 101)
        XCTAssertEqual(primarySource.token, primarySource.identity.instanceToken)

        var outputState = StageOutputStateMachine()
        outputState.beginSession(source: primarySource, screenCaptureAuthorized: true)
        XCTAssertTrue(
            outputState.validateShareableWindow(
                windowId: primarySource.identity.id,
                ownerPID: primarySource.identity.pid,
                sessionEpoch: outputState.sessionEpoch
            )
        )
        XCTAssertTrue(
            outputState.acceptFrame(
                windowId: primarySource.identity.id,
                instanceToken: primarySource.token,
                sessionEpoch: outputState.sessionEpoch,
                screenCaptureAuthorized: true
            )
        )
        XCTAssertTrue(outputState.hasVisibleFrame)

        let statusDuring = try client.stageStatus()
        outputState.reconcileDaemonStageStatus(statusDuring)
        XCTAssertTrue(outputState.hasVisibleFrame)

        let released = try client.stageRelease(windowId: 102)
        XCTAssertEqual(released.phase, .active)
        XCTAssertEqual(Set(released.allowed), Set([101, 102]))
        XCTAssertEqual(released.hidden, [103])
        outputState.reconcileDaemonStageStatus(released)
        XCTAssertTrue(outputState.hasVisibleFrame)

        let exited = try client.stageExit()
        XCTAssertEqual(exited.phase, .idle)
        XCTAssertTrue(exited.allowed.isEmpty)
        XCTAssertTrue(exited.hidden.isEmpty)
        outputState.reconcileDaemonStageStatus(exited)
        XCTAssertEqual(outputState.mode, .idle)
        XCTAssertFalse(outputState.hasVisibleFrame)

        try client.shutdown()
    }

    func testStageOutputStateMachineMultiSourceSwitchAndFailClosedOnActiveLoss() throws {
        let id1 = WindowIdentity(
            id: 201,
            pid: 2001,
            threadId: 1,
            startedTicks: 20_000,
            className: "Safari",
            generation: 1
        )
        let id2 = WindowIdentity(
            id: 202,
            pid: 2002,
            threadId: 1,
            startedTicks: 20_005,
            className: "TextEdit",
            generation: 1
        )
        let src1 = StageSource(identity: id1, token: id1.instanceToken)
        let src2 = StageSource(identity: id2, token: id2.instanceToken)

        var sm = StageOutputStateMachine()
        sm.beginSession(sources: [src1, src2], activeIndex: 0, screenCaptureAuthorized: true)
        XCTAssertEqual(sm.availableSources, [src1, src2])
        XCTAssertEqual(sm.activeSourceIndex, 0)
        XCTAssertFalse(sm.shouldStopCapturePipeline)
        XCTAssertTrue(sm.canSwitchSource)
        let epoch1 = sm.sessionEpoch
        XCTAssertTrue(
            sm.acceptFrame(
                windowId: id1.id,
                instanceToken: src1.token,
                sessionEpoch: epoch1,
                screenCaptureAuthorized: true
            )
        )
        XCTAssertTrue(sm.hasVisibleFrame)
        XCTAssertFalse(sm.shouldStopCapturePipeline)

        let switched = sm.switchSource(to: 1, screenCaptureAuthorized: true)
        XCTAssertEqual(switched, src2)
        XCTAssertEqual(sm.activeSourceIndex, 1)
        XCTAssertNotEqual(sm.sessionEpoch, epoch1)
        XCTAssertFalse(sm.hasVisibleFrame)
        XCTAssertTrue(sm.shouldClearFrameContentsImmediately)
        XCTAssertFalse(sm.shouldStopCapturePipeline)

        XCTAssertFalse(
            sm.acceptFrame(
                windowId: id1.id,
                instanceToken: src1.token,
                sessionEpoch: epoch1,
                screenCaptureAuthorized: true
            )
        )
        XCTAssertTrue(
            sm.acceptFrame(
                windowId: id2.id,
                instanceToken: src2.token,
                sessionEpoch: sm.sessionEpoch,
                screenCaptureAuthorized: true
            )
        )
        XCTAssertTrue(sm.hasVisibleFrame)

        let onlySrc1Remains = StageStatus(
            sources: [src1],
            phase: .active,
            allowed: [id1.id],
            hidden: [],
            blocked: []
        )
        sm.reconcileDaemonStageStatus(onlySrc1Remains)
        XCTAssertEqual(sm.blackoutReason, .windowClosedOrIdentityChanged)
        XCTAssertNil(sm.activeSourceIndex)
        XCTAssertTrue(sm.canSwitchSource)
        XCTAssertTrue(sm.shouldStopCapturePipeline)
        XCTAssertFalse(sm.hasVisibleFrame)
        XCTAssertTrue(sm.shouldClearFrameContentsImmediately)

        sm.handleDaemonDisconnected()
        XCTAssertEqual(sm.blackoutReason, .daemonDisconnected)
        XCTAssertFalse(sm.canSwitchSource)
        XCTAssertTrue(sm.availableSources.isEmpty)
        XCTAssertNil(sm.switchSource(to: 0, screenCaptureAuthorized: true))
    }
}
