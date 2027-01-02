import AppKit
import CoreMedia
import CoreVideo
import Foundation
import IOSurface
import PaneSetMacCore
import QuartzCore
import ScreenCaptureKit

private struct FrameSurfaceBox: @unchecked Sendable {
    let surface: AnyObject
}

private final class StageStreamProxy: NSObject, SCStreamOutput, SCStreamDelegate, @unchecked Sendable {
    private let windowId: WindowId
    private let instanceToken: UInt64
    private let sessionEpoch: UInt64
    private let onFrame: @Sendable (FrameSurfaceBox, WindowId, UInt64, UInt64) -> Void
    private let onStop: @Sendable (String, UInt64) -> Void

    init(
        windowId: WindowId,
        instanceToken: UInt64,
        sessionEpoch: UInt64,
        onFrame: @escaping @Sendable (FrameSurfaceBox, WindowId, UInt64, UInt64) -> Void,
        onStop: @escaping @Sendable (String, UInt64) -> Void
    ) {
        self.windowId = windowId
        self.instanceToken = instanceToken
        self.sessionEpoch = sessionEpoch
        self.onFrame = onFrame
        self.onStop = onStop
        super.init()
    }

    func stream(
        _ stream: SCStream,
        didOutputSampleBuffer sampleBuffer: CMSampleBuffer,
        of type: SCStreamOutputType
    ) {
        guard type == .screen,
              let attachments = CMSampleBufferGetSampleAttachmentsArray(
                  sampleBuffer,
                  createIfNecessary: false
              ) as? [[SCStreamFrameInfo: Any]],
              let statusRaw = attachments.first?[.status] as? Int,
              let status = SCFrameStatus(rawValue: statusRaw),
              status == .complete,
              let pixelBuffer = CMSampleBufferGetImageBuffer(sampleBuffer),
              let surfaceRef = CVPixelBufferGetIOSurface(pixelBuffer)?.takeUnretainedValue()
        else {
            return
        }
        let surfaceObject: AnyObject = surfaceRef
        onFrame(FrameSurfaceBox(surface: surfaceObject), windowId, instanceToken, sessionEpoch)
    }

    func stream(_ stream: SCStream, didStopWithError error: Error) {
        onStop(error.localizedDescription, sessionEpoch)
    }
}

private final class StageSurfaceView: NSView {
    let videoLayer = CALayer()

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        wantsLayer = true
        let pureBlack = CGColor(red: 0, green: 0, blue: 0, alpha: 1)
        layer?.backgroundColor = pureBlack
        videoLayer.backgroundColor = pureBlack
        videoLayer.contentsGravity = .resizeAspect
        layer?.addSublayer(videoLayer)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    override func layout() {
        super.layout()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        videoLayer.frame = bounds
        CATransaction.commit()
    }

    func clearFrameImmediately() {
        // Why: disable implicit Core Animation fade so 0 ms of stale pixels linger on blackout.
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        videoLayer.contents = nil
        CATransaction.commit()
    }

    func renderFrameSurface(_ surface: AnyObject) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        videoLayer.contents = surface
        CATransaction.commit()
    }
}

@MainActor
final class StageOutputWindowController: NSObject, NSWindowDelegate {
    private let mediaCache: AppIconAndThumbnailCache
    private let window: NSWindow
    private let surfaceView: StageSurfaceView
    private let overlayView: NSView
    private let sourceBarView: NSView
    private let sourceStackView: NSStackView
    private let messageLabel: NSTextField
    private let authorizeButton: NSButton
    private let exitButton: NSButton

    private(set) var stateMachine = StageOutputStateMachine()
    private var rpcClient: PaneSetRPCClientProtocol?
    private var activeStream: SCStream?
    private var streamProxy: StageStreamProxy?
    private var captureStartTask: Task<Void, Never>?
    private var reconcileTimer: Timer?
    private var suppressCloseCallback = false
    private var renderedSourceBarSignature: ([UInt64], Int?, Bool)?

    private let captureQueue = DispatchQueue(
        label: "com.paneset.stage.output.capture",
        qos: .userInteractive
    )

    var onExitRequested: (() -> Void)?
    var onStateChanged: ((StageOutputRenderMode) -> Void)?

    init(mediaCache: AppIconAndThumbnailCache) {
        self.mediaCache = mediaCache
        let initialRect = NSRect(x: 160, y: 120, width: 1280, height: 760)
        self.window = NSWindow(
            contentRect: initialRect,
            styleMask: [.titled, .closable, .miniaturizable, .resizable],
            backing: .buffered,
            defer: false
        )
        self.surfaceView = StageSurfaceView(frame: NSRect(origin: .zero, size: initialRect.size))
        self.overlayView = NSView(frame: NSRect(origin: .zero, size: initialRect.size))
        self.sourceBarView = NSView(frame: .zero)
        self.sourceStackView = NSStackView(views: [])
        self.messageLabel = NSTextField(wrappingLabelWithString: "")
        self.authorizeButton = NSButton(title: "授权屏幕录制…", target: nil, action: nil)
        self.exitButton = NSButton(title: "退出零泄密演示", target: nil, action: nil)

        super.init()

        window.title = "PaneSet 演示输出"
        window.backgroundColor = .black
        window.isOpaque = true
        window.isReleasedWhenClosed = false
        window.minSize = NSSize(width: 480, height: 320)
        window.delegate = self

        surfaceView.autoresizingMask = [.width, .height]
        overlayView.autoresizingMask = [.width, .height]
        overlayView.wantsLayer = true
        overlayView.layer?.backgroundColor = CGColor(red: 0, green: 0, blue: 0, alpha: 1)

        messageLabel.alignment = .center
        messageLabel.font = NSFont.systemFont(ofSize: 15, weight: .medium)
        messageLabel.textColor = NSColor(white: 0.92, alpha: 1.0)
        messageLabel.maximumNumberOfLines = 4
        messageLabel.translatesAutoresizingMaskIntoConstraints = false

        configureButton(
            authorizeButton,
            background: NSColor(calibratedRed: 0.16, green: 0.45, blue: 0.92, alpha: 1.0),
            foreground: .white,
            action: #selector(handleAuthorizeScreenCapture)
        )
        configureButton(
            exitButton,
            background: NSColor(white: 0.22, alpha: 1.0),
            foreground: .white,
            action: #selector(handleExitStage)
        )

        let buttonRow = NSStackView(views: [authorizeButton, exitButton])
        buttonRow.orientation = .horizontal
        buttonRow.spacing = 12
        buttonRow.alignment = .centerY
        buttonRow.translatesAutoresizingMaskIntoConstraints = false

        let centerStack = NSStackView(views: [messageLabel, buttonRow])
        centerStack.orientation = .vertical
        centerStack.spacing = 18
        centerStack.alignment = .centerX
        centerStack.translatesAutoresizingMaskIntoConstraints = false

        overlayView.addSubview(centerStack)
        NSLayoutConstraint.activate([
            centerStack.centerXAnchor.constraint(equalTo: overlayView.centerXAnchor),
            centerStack.centerYAnchor.constraint(equalTo: overlayView.centerYAnchor),
            centerStack.leadingAnchor.constraint(greaterThanOrEqualTo: overlayView.leadingAnchor, constant: 32),
            centerStack.trailingAnchor.constraint(lessThanOrEqualTo: overlayView.trailingAnchor, constant: -32),
            messageLabel.widthAnchor.constraint(lessThanOrEqualToConstant: 560),
            authorizeButton.widthAnchor.constraint(greaterThanOrEqualToConstant: 136),
            authorizeButton.heightAnchor.constraint(equalToConstant: 34),
            exitButton.widthAnchor.constraint(greaterThanOrEqualToConstant: 136),
            exitButton.heightAnchor.constraint(equalToConstant: 34),
        ])

        surfaceView.addSubview(overlayView)

        sourceBarView.wantsLayer = true
        sourceBarView.layer?.backgroundColor = CGColor(red: 0.06, green: 0.06, blue: 0.07, alpha: 0.92)
        sourceBarView.layer?.cornerRadius = 10
        sourceBarView.translatesAutoresizingMaskIntoConstraints = false
        sourceBarView.isHidden = true

        sourceStackView.orientation = .horizontal
        sourceStackView.spacing = 8
        sourceStackView.alignment = .centerY
        sourceStackView.translatesAutoresizingMaskIntoConstraints = false
        sourceBarView.addSubview(sourceStackView)
        surfaceView.addSubview(sourceBarView)

        NSLayoutConstraint.activate([
            sourceStackView.leadingAnchor.constraint(equalTo: sourceBarView.leadingAnchor, constant: 10),
            sourceStackView.trailingAnchor.constraint(equalTo: sourceBarView.trailingAnchor, constant: -10),
            sourceStackView.topAnchor.constraint(equalTo: sourceBarView.topAnchor, constant: 6),
            sourceStackView.bottomAnchor.constraint(equalTo: sourceBarView.bottomAnchor, constant: -6),
            sourceBarView.centerXAnchor.constraint(equalTo: surfaceView.centerXAnchor),
            sourceBarView.bottomAnchor.constraint(equalTo: surfaceView.bottomAnchor, constant: -16),
        ])

        authorizeButton.setAccessibilityLabel("授权屏幕录制权限")
        exitButton.setAccessibilityLabel("退出零泄密演示")
        messageLabel.setAccessibilityLabel("演示输出状态")
        sourceBarView.setAccessibilityLabel("演示源切换栏")

        window.contentView = surfaceView
        syncViewToStateMachine()
    }

    var isActive: Bool {
        stateMachine.mode != .idle
    }

    func present(source: StageSource, client: PaneSetRPCClientProtocol) {
        present(sources: [source], client: client)
    }

    func present(sources: [StageSource], client: PaneSetRPCClientProtocol) {
        guard !sources.isEmpty else { return }
        stopCapturePipeline()
        rpcClient = client
        let authorized = mediaCache.isScreenCaptureAuthorized
        stateMachine.beginSession(sources: sources, activeIndex: 0, screenCaptureAuthorized: authorized)
        syncViewToStateMachine()
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        startReconcileTimer()

        if case let .awaitingFirstFrame(activeSource, epoch) = stateMachine.mode {
            startSingleWindowCapture(source: activeSource, sessionEpoch: epoch)
        }
    }

    func stopAndClose(exitDaemonStage: Bool) {
        let client = rpcClient
        stopReconcileTimer()
        stopCapturePipeline()
        stateMachine.stopSession()
        syncViewToStateMachine()
        rpcClient = nil

        if exitDaemonStage {
            _ = try? client?.stageExit()
        }

        suppressCloseCallback = true
        window.orderOut(nil)
        suppressCloseCallback = false
    }

    func windowWillClose(_ notification: Notification) {
        guard !suppressCloseCallback else { return }
        let wasActive = isActive
        stopReconcileTimer()
        stopCapturePipeline()
        stateMachine.stopSession()
        syncViewToStateMachine()
        if wasActive {
            onExitRequested?()
        }
    }

    private func startSingleWindowCapture(source: StageSource, sessionEpoch: UInt64) {
        guard mediaCache.isScreenCaptureAuthorized else {
            stateMachine.reconcileScreenCapturePermission(authorized: false)
            syncViewToStateMachine()
            return
        }

        captureStartTask?.cancel()
        captureStartTask = Task { [weak self] in
            guard let self else { return }
            do {
                let content = try await SCShareableContent.excludingDesktopWindows(
                    true,
                    onScreenWindowsOnly: false
                )
                if Task.isCancelled { return }
                guard let scWindow = content.windows.first(where: {
                    UInt64($0.windowID) == source.identity.id
                        && UInt32($0.owningApplication?.processID ?? 0) == source.identity.pid
                }) else {
                    self.stateMachine.reportShareableWindowMissing(sessionEpoch: sessionEpoch)
                    self.stopCapturePipeline()
                    self.syncViewToStateMachine()
                    return
                }
                let ownerPID = UInt32(scWindow.owningApplication?.processID ?? 0)
                let valid = self.stateMachine.validateShareableWindow(
                    windowId: UInt64(scWindow.windowID),
                    ownerPID: ownerPID,
                    sessionEpoch: sessionEpoch
                )
                guard valid else {
                    self.stopCapturePipeline()
                    self.syncViewToStateMachine()
                    return
                }

                let filter = SCContentFilter(desktopIndependentWindow: scWindow)
                let config = SCStreamConfiguration()
                let scale = max(1.0, self.window.backingScaleFactor)
                config.width = max(320, Int(scWindow.frame.width * scale))
                config.height = max(200, Int(scWindow.frame.height * scale))
                config.pixelFormat = kCVPixelFormatType_32BGRA
                config.queueDepth = 3
                config.minimumFrameInterval = CMTime(value: 1, timescale: 30)
                config.showsCursor = false
                config.backgroundColor = CGColor.black

                let proxy = StageStreamProxy(
                    windowId: source.identity.id,
                    instanceToken: source.token,
                    sessionEpoch: sessionEpoch,
                    onFrame: { [weak self] box, winId, token, epoch in
                        Task { @MainActor [weak self] in
                            self?.handleIncomingFrame(
                                box: box,
                                windowId: winId,
                                instanceToken: token,
                                sessionEpoch: epoch
                            )
                        }
                    },
                    onStop: { [weak self] detail, epoch in
                        Task { @MainActor [weak self] in
                            self?.handleStreamStopped(detail: detail, sessionEpoch: epoch)
                        }
                    }
                )

                let stream = SCStream(filter: filter, configuration: config, delegate: proxy)
                try stream.addStreamOutput(proxy, type: .screen, sampleHandlerQueue: self.captureQueue)
                if Task.isCancelled || self.stateMachine.sessionEpoch != sessionEpoch {
                    return
                }
                self.streamProxy = proxy
                self.activeStream = stream
                try await stream.startCapture()
            } catch {
                if Task.isCancelled { return }
                if self.stateMachine.sessionEpoch == sessionEpoch {
                    self.stateMachine.handleStreamError(error.localizedDescription)
                    self.stopCapturePipeline()
                    self.syncViewToStateMachine()
                }
            }
        }
    }

    private func handleIncomingFrame(
        box: FrameSurfaceBox,
        windowId: WindowId,
        instanceToken: UInt64,
        sessionEpoch: UInt64
    ) {
        guard sessionEpoch == stateMachine.sessionEpoch else {
            return
        }
        let authorized = mediaCache.isScreenCaptureAuthorized
        let accepted = stateMachine.acceptFrame(
            windowId: windowId,
            instanceToken: instanceToken,
            sessionEpoch: sessionEpoch,
            screenCaptureAuthorized: authorized
        )
        if accepted {
            surfaceView.renderFrameSurface(box.surface)
            overlayView.isHidden = true
            onStateChanged?(stateMachine.mode)
        } else if stateMachine.shouldStopCapturePipeline {
            stopCapturePipeline()
            syncViewToStateMachine()
        }
    }

    private func handleStreamStopped(detail: String, sessionEpoch: UInt64) {
        guard sessionEpoch == stateMachine.sessionEpoch else { return }
        stateMachine.handleStreamError(detail)
        stopCapturePipeline()
        syncViewToStateMachine()
    }

    private func startReconcileTimer() {
        stopReconcileTimer()
        let timer = Timer(timeInterval: 0.25, repeats: true) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.pollStageHealth()
            }
        }
        RunLoop.main.add(timer, forMode: .common)
        reconcileTimer = timer
    }

    private func stopReconcileTimer() {
        reconcileTimer?.invalidate()
        reconcileTimer = nil
    }

    private func pollStageHealth() {
        guard isActive else {
            stopReconcileTimer()
            return
        }

        let authorized = mediaCache.isScreenCaptureAuthorized
        if !authorized {
            stateMachine.reconcileScreenCapturePermission(authorized: false)
            stopCapturePipeline()
            syncViewToStateMachine()
            return
        }

        guard let client = rpcClient else {
            stateMachine.handleDaemonDisconnected()
            stopCapturePipeline()
            syncViewToStateMachine()
            return
        }

        do {
            let status = try client.stageStatus()
            stateMachine.reconcileDaemonStageStatus(status)
            if stateMachine.mode == .idle {
                stopAndClose(exitDaemonStage: false)
                return
            }
            if case let .blackout(source?, .permissionDenied, _) = stateMachine.mode,
               status.phase == .active,
               let idx = status.sources.firstIndex(where: { $0.identity == source.identity && $0.token == source.token })
            {
                stateMachine.beginSession(
                    sources: status.sources,
                    activeIndex: idx,
                    screenCaptureAuthorized: true
                )
                syncViewToStateMachine()
                if case let .awaitingFirstFrame(activeSource, epoch) = stateMachine.mode {
                    startSingleWindowCapture(source: activeSource, sessionEpoch: epoch)
                }
                return
            }
            if stateMachine.shouldStopCapturePipeline {
                stopCapturePipeline()
                syncViewToStateMachine()
            } else {
                refreshSourceSwitcherBar()
            }
        } catch {
            stateMachine.handleDaemonDisconnected()
            stopCapturePipeline()
            syncViewToStateMachine()
        }
    }

    private func stopCapturePipeline() {
        captureStartTask?.cancel()
        captureStartTask = nil
        let stream = activeStream
        activeStream = nil
        streamProxy = nil
        if let stream {
            Task {
                try? await stream.stopCapture()
            }
        }
    }

    private func syncViewToStateMachine() {
        if stateMachine.shouldClearFrameContentsImmediately {
            surfaceView.clearFrameImmediately()
        }

        switch stateMachine.mode {
        case .idle:
            overlayView.isHidden = true
            authorizeButton.isHidden = true
        case .awaitingFirstFrame:
            messageLabel.stringValue = "正在建立单窗口演示画面…"
            authorizeButton.isHidden = true
            overlayView.isHidden = false
        case .streaming:
            overlayView.isHidden = true
            authorizeButton.isHidden = true
        case let .blackout(_, reason, _):
            messageLabel.stringValue = reason.statusMessage
            authorizeButton.isHidden = !reason.requiresPermissionAction
            overlayView.isHidden = false
        }
        refreshSourceSwitcherBar()
        onStateChanged?(stateMachine.mode)
    }

    private func refreshSourceSwitcherBar() {
        let sources = stateMachine.availableSources
        let shouldShow = stateMachine.canSwitchSource
            && (sources.count > 1 || (sources.count == 1 && stateMachine.activeSourceIndex == nil))
        let signature: ([UInt64], Int?, Bool) = (
            sources.map(\.token),
            stateMachine.activeSourceIndex,
            shouldShow
        )
        if let previous = renderedSourceBarSignature,
           previous.0 == signature.0 && previous.1 == signature.1 && previous.2 == signature.2
        {
            return
        }
        renderedSourceBarSignature = signature

        for view in sourceStackView.arrangedSubviews {
            sourceStackView.removeArrangedSubview(view)
            view.removeFromSuperview()
        }
        guard shouldShow else {
            sourceBarView.isHidden = true
            return
        }
        for idx in sources.indices {
            let isSelected = idx == stateMachine.activeSourceIndex
            let btn = NSButton(title: "演示源 \(idx + 1)", target: self, action: #selector(handleSwitchSource(_:)))
            btn.tag = idx
            btn.isBordered = false
            btn.wantsLayer = true
            btn.layer?.cornerRadius = 6
            btn.layer?.backgroundColor = (isSelected
                ? NSColor(calibratedRed: 0.16, green: 0.45, blue: 0.92, alpha: 1.0)
                : NSColor(white: 0.20, alpha: 1.0)).cgColor
            btn.contentTintColor = .white
            btn.font = NSFont.systemFont(ofSize: 12, weight: isSelected ? .semibold : .medium)
            btn.setAccessibilityRole(.button)
            btn.setAccessibilityLabel("切换至演示源 \(idx + 1)")
            btn.setAccessibilityValue(isSelected ? "当前演示源" : "未选中")
            btn.translatesAutoresizingMaskIntoConstraints = false
            NSLayoutConstraint.activate([
                btn.widthAnchor.constraint(greaterThanOrEqualToConstant: 72),
                btn.heightAnchor.constraint(equalToConstant: 26),
            ])
            sourceStackView.addArrangedSubview(btn)
        }
        let exitCompact = NSButton(title: "退出", target: self, action: #selector(handleExitStage))
        exitCompact.isBordered = false
        exitCompact.wantsLayer = true
        exitCompact.layer?.cornerRadius = 6
        exitCompact.layer?.backgroundColor = NSColor(white: 0.28, alpha: 1.0).cgColor
        exitCompact.contentTintColor = .white
        exitCompact.font = NSFont.systemFont(ofSize: 12, weight: .medium)
        exitCompact.setAccessibilityLabel("退出零泄密演示")
        exitCompact.translatesAutoresizingMaskIntoConstraints = false
        NSLayoutConstraint.activate([
            exitCompact.widthAnchor.constraint(greaterThanOrEqualToConstant: 52),
            exitCompact.heightAnchor.constraint(equalToConstant: 26),
        ])
        sourceStackView.addArrangedSubview(exitCompact)
        sourceBarView.isHidden = false
    }

    @objc private func handleSwitchSource(_ sender: NSButton) {
        let index = sender.tag
        guard stateMachine.canSwitchSource,
              index >= 0,
              index < stateMachine.availableSources.count
        else { return }
        stopCapturePipeline()
        _ = stateMachine.switchSource(
            to: index,
            screenCaptureAuthorized: mediaCache.isScreenCaptureAuthorized
        )
        syncViewToStateMachine()
        if case let .awaitingFirstFrame(activeSource, epoch) = stateMachine.mode {
            startSingleWindowCapture(source: activeSource, sessionEpoch: epoch)
        }
    }

    private func configureButton(
        _ button: NSButton,
        background: NSColor,
        foreground: NSColor,
        action: Selector
    ) {
        button.isBordered = false
        button.wantsLayer = true
        button.layer?.cornerRadius = 8
        button.layer?.backgroundColor = background.cgColor
        button.contentTintColor = foreground
        button.font = NSFont.systemFont(ofSize: 13, weight: .semibold)
        button.target = self
        button.action = action
        button.translatesAutoresizingMaskIntoConstraints = false
    }

    @objc private func handleAuthorizeScreenCapture() {
        mediaCache.requestScreenCaptureAuthorizationByUser()
    }

    @objc private func handleExitStage() {
        onExitRequested?()
    }
}
