import AppKit
import CoreGraphics
import Foundation
import PaneSetMacCore
import ScreenCaptureKit

@MainActor
final class AppIconAndThumbnailCache {
    private var iconCache: [UInt32: NSImage] = [:]
    private var thumbnailCache: [WindowId: NSImage] = [:]

    var isScreenCaptureAuthorized: Bool {
        CGPreflightScreenCaptureAccess()
    }

    func requestScreenCaptureAuthorizationByUser() {
        _ = CGRequestScreenCaptureAccess()
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture") {
            NSWorkspace.shared.open(url)
        }
    }

    func icon(forPID pid: UInt32) -> NSImage {
        if let cached = iconCache[pid] {
            return cached
        }
        if let app = NSRunningApplication(processIdentifier: pid_t(pid)), let icon = app.icon {
            iconCache[pid] = icon
            return icon
        }
        let fallback = makeFallbackWindowIcon()
        iconCache[pid] = fallback
        return fallback
    }

    func cachedThumbnail(for windowId: WindowId) -> NSImage? {
        thumbnailCache[windowId]
    }

    func clearThumbnails() {
        thumbnailCache.removeAll()
    }

    func loadThumbnailIfAuthorized(for windowId: WindowId, onReady: @escaping @MainActor (NSImage) -> Void) {
        guard isScreenCaptureAuthorized else { return }
        if let cached = thumbnailCache[windowId] {
            onReady(cached)
            return
        }
        Task {
            guard let content = try? await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: false),
                  let scWindow = content.windows.first(where: { UInt64($0.windowID) == windowId })
            else {
                return
            }
            let filter = SCContentFilter(desktopIndependentWindow: scWindow)
            let config = SCStreamConfiguration()
            config.width = max(320, Int(scWindow.frame.width))
            config.height = max(200, Int(scWindow.frame.height))
            config.showsCursor = false
            guard let cgImage = try? await SCScreenshotManager.captureImage(
                contentFilter: filter,
                configuration: config
            ) else {
                return
            }
            let image = NSImage(cgImage: cgImage, size: NSSize(width: cgImage.width, height: cgImage.height))
            await MainActor.run {
                self.thumbnailCache[windowId] = image
                onReady(image)
            }
        }
    }

    private func makeFallbackWindowIcon() -> NSImage {
        if let symbol = NSImage(systemSymbolName: "macwindow", accessibilityDescription: "窗口") {
            return symbol
        }
        return PaneSetMarkGeometry.makeTemplateStatusImage(size: 32)
    }
}
