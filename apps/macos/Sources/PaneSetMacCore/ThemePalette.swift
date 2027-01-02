import AppKit
import CoreGraphics
import Foundation

public enum ThemeMode: String, Codable, CaseIterable, Sendable {
    case system
    case light
    case dark

    public var displayName: String {
        switch self {
        case .system: return "跟随系统"
        case .light: return "浅色"
        case .dark: return "石墨黑"
        }
    }
}

public enum ResolvedTheme: String, Equatable, Sendable {
    case light
    case paper
    case dark
}

public struct AccessibilityDisplaySettings: Equatable, Sendable {
    public var reduceTransparency: Bool
    public var reduceMotion: Bool
    public var increaseContrast: Bool

    public init(
        reduceTransparency: Bool = false,
        reduceMotion: Bool = false,
        increaseContrast: Bool = false
    ) {
        self.reduceTransparency = reduceTransparency
        self.reduceMotion = reduceMotion
        self.increaseContrast = increaseContrast
    }

    @MainActor
    public static func current() -> AccessibilityDisplaySettings {
        let ws = NSWorkspace.shared
        return AccessibilityDisplaySettings(
            reduceTransparency: ws.accessibilityDisplayShouldReduceTransparency,
            reduceMotion: ws.accessibilityDisplayShouldReduceMotion,
            increaseContrast: ws.accessibilityDisplayShouldIncreaseContrast
        )
    }
}

public struct ThemePalette: Equatable, Sendable {
    public let resolved: ResolvedTheme
    public let canvas: UInt32
    public let workspace: UInt32
    public let surface: UInt32
    public let surfaceRaised: UInt32
    public let surfaceSubtle: UInt32
    public let settingsCanvas: UInt32
    public let surfaceHover: UInt32
    public let surfacePress: UInt32
    public let fg: UInt32
    public let fgSoft: UInt32
    public let fgNote: UInt32
    public let fgInactive: UInt32
    public let rule: UInt32
    public let edge: UInt32
    public let brand: UInt32
    public let focus: UInt32
    public let accent: UInt32
    public let accentFg: UInt32
    public let selected: UInt32
    public let selectedFg: UInt32
    public let action: UInt32
    public let onAction: UInt32
    public let target: UInt32
    public let ok: UInt32
    public let okSoft: UInt32
    public let warning: UInt32
    public let warningSoft: UInt32
    public let alert: UInt32
    public let alertSoft: UInt32
    public let glass: UInt32
    public let panelFill: UInt32
    public let jointFill: UInt32
    public let panelInk: UInt32
    public let hintBg: UInt32
    public let hintFg: UInt32
    public let indexBg: UInt32
    public let indexFg: UInt32
    public let tileRing: UInt32
    public let backdrop: UInt32
    public let hairline: UInt32
    public let fieldWash: UInt32
    public let windowRim: UInt32
    public let zoneWash: UInt32
    public let previewBlue: UInt32

    public static func resolve(
        mode: ThemeMode,
        usePaperInLight: Bool,
        systemIsDark: Bool
    ) -> ThemePalette {
        let resolved: ResolvedTheme
        switch mode {
        case .dark:
            resolved = .dark
        case .light:
            resolved = usePaperInLight ? .paper : .light
        case .system:
            if systemIsDark {
                resolved = .dark
            } else {
                resolved = usePaperInLight ? .paper : .light
            }
        }
        return palette(for: resolved)
    }

    public static func palette(for theme: ResolvedTheme) -> ThemePalette {
        switch theme {
        case .light:
            return ThemePalette(
                resolved: .light,
                canvas: PaneSetTokens.Light.canvas,
                workspace: PaneSetTokens.Light.workspace,
                surface: PaneSetTokens.Light.surface,
                surfaceRaised: PaneSetTokens.Light.surfaceRaised,
                surfaceSubtle: PaneSetTokens.Light.surfaceSubtle,
                settingsCanvas: PaneSetTokens.Light.settingsCanvas,
                surfaceHover: PaneSetTokens.Light.surfaceHover,
                surfacePress: PaneSetTokens.Light.surfacePress,
                fg: PaneSetTokens.Light.fg,
                fgSoft: PaneSetTokens.Light.fgSoft,
                fgNote: PaneSetTokens.Light.fgNote,
                fgInactive: PaneSetTokens.Light.fgInactive,
                rule: PaneSetTokens.Light.rule,
                edge: PaneSetTokens.Light.edge,
                brand: PaneSetTokens.Light.brand,
                focus: PaneSetTokens.Light.focus,
                accent: PaneSetTokens.Light.accent,
                accentFg: PaneSetTokens.Light.accentFg,
                selected: PaneSetTokens.Light.selected,
                selectedFg: PaneSetTokens.Light.selectedFg,
                action: PaneSetTokens.Light.action,
                onAction: PaneSetTokens.Light.onAction,
                target: PaneSetTokens.Light.target,
                ok: PaneSetTokens.Light.ok,
                okSoft: PaneSetTokens.Light.okSoft,
                warning: PaneSetTokens.Light.warning,
                warningSoft: PaneSetTokens.Light.warningSoft,
                alert: PaneSetTokens.Light.alert,
                alertSoft: PaneSetTokens.Light.alertSoft,
                glass: PaneSetTokens.Light.glass,
                panelFill: PaneSetTokens.Light.panelFill,
                jointFill: PaneSetTokens.Light.jointFill,
                panelInk: PaneSetTokens.Light.panelInk,
                hintBg: PaneSetTokens.Light.hintBg,
                hintFg: PaneSetTokens.Light.hintFg,
                indexBg: PaneSetTokens.Light.indexBg,
                indexFg: PaneSetTokens.Light.indexFg,
                tileRing: PaneSetTokens.Light.tileRing,
                backdrop: PaneSetTokens.Light.backdrop,
                hairline: PaneSetTokens.Light.hairline,
                fieldWash: PaneSetTokens.Light.fieldWash,
                windowRim: PaneSetTokens.Light.windowRim,
                zoneWash: PaneSetTokens.Light.zoneWash,
                previewBlue: PaneSetTokens.Light.previewBlue
            )
        case .paper:
            return ThemePalette(
                resolved: .paper,
                canvas: PaneSetTokens.Paper.canvas,
                workspace: PaneSetTokens.Paper.workspace,
                surface: PaneSetTokens.Paper.surface,
                surfaceRaised: PaneSetTokens.Paper.surfaceRaised,
                surfaceSubtle: PaneSetTokens.Paper.surfaceSubtle,
                settingsCanvas: PaneSetTokens.Paper.settingsCanvas,
                surfaceHover: PaneSetTokens.Paper.surfaceHover,
                surfacePress: PaneSetTokens.Paper.surfacePress,
                fg: PaneSetTokens.Paper.fg,
                fgSoft: PaneSetTokens.Paper.fgSoft,
                fgNote: PaneSetTokens.Paper.fgNote,
                fgInactive: PaneSetTokens.Paper.fgInactive,
                rule: PaneSetTokens.Paper.rule,
                edge: PaneSetTokens.Paper.edge,
                brand: PaneSetTokens.Paper.brand,
                focus: PaneSetTokens.Paper.focus,
                accent: PaneSetTokens.Paper.accent,
                accentFg: PaneSetTokens.Paper.accentFg,
                selected: PaneSetTokens.Paper.selected,
                selectedFg: PaneSetTokens.Paper.selectedFg,
                action: PaneSetTokens.Paper.action,
                onAction: PaneSetTokens.Paper.onAction,
                target: PaneSetTokens.Paper.target,
                ok: PaneSetTokens.Paper.ok,
                okSoft: PaneSetTokens.Paper.okSoft,
                warning: PaneSetTokens.Paper.warning,
                warningSoft: PaneSetTokens.Paper.warningSoft,
                alert: PaneSetTokens.Paper.alert,
                alertSoft: PaneSetTokens.Paper.alertSoft,
                glass: PaneSetTokens.Paper.glass,
                panelFill: PaneSetTokens.Paper.panelFill,
                jointFill: PaneSetTokens.Paper.jointFill,
                panelInk: PaneSetTokens.Paper.panelInk,
                hintBg: PaneSetTokens.Paper.hintBg,
                hintFg: PaneSetTokens.Paper.hintFg,
                indexBg: PaneSetTokens.Paper.indexBg,
                indexFg: PaneSetTokens.Paper.indexFg,
                tileRing: PaneSetTokens.Paper.tileRing,
                backdrop: PaneSetTokens.Paper.backdrop,
                hairline: PaneSetTokens.Paper.hairline,
                fieldWash: PaneSetTokens.Paper.fieldWash,
                windowRim: PaneSetTokens.Paper.windowRim,
                zoneWash: PaneSetTokens.Paper.zoneWash,
                previewBlue: PaneSetTokens.Paper.previewBlue
            )
        case .dark:
            return ThemePalette(
                resolved: .dark,
                canvas: PaneSetTokens.Dark.canvas,
                workspace: PaneSetTokens.Dark.workspace,
                surface: PaneSetTokens.Dark.surface,
                surfaceRaised: PaneSetTokens.Dark.surfaceRaised,
                surfaceSubtle: PaneSetTokens.Dark.surfaceSubtle,
                settingsCanvas: PaneSetTokens.Dark.settingsCanvas,
                surfaceHover: PaneSetTokens.Dark.surfaceHover,
                surfacePress: PaneSetTokens.Dark.surfacePress,
                fg: PaneSetTokens.Dark.fg,
                fgSoft: PaneSetTokens.Dark.fgSoft,
                fgNote: PaneSetTokens.Dark.fgNote,
                fgInactive: PaneSetTokens.Dark.fgInactive,
                rule: PaneSetTokens.Dark.rule,
                edge: PaneSetTokens.Dark.edge,
                brand: PaneSetTokens.Dark.brand,
                focus: PaneSetTokens.Dark.focus,
                accent: PaneSetTokens.Dark.accent,
                accentFg: PaneSetTokens.Dark.accentFg,
                selected: PaneSetTokens.Dark.selected,
                selectedFg: PaneSetTokens.Dark.selectedFg,
                action: PaneSetTokens.Dark.action,
                onAction: PaneSetTokens.Dark.onAction,
                target: PaneSetTokens.Dark.target,
                ok: PaneSetTokens.Dark.ok,
                okSoft: PaneSetTokens.Dark.okSoft,
                warning: PaneSetTokens.Dark.warning,
                warningSoft: PaneSetTokens.Dark.warningSoft,
                alert: PaneSetTokens.Dark.alert,
                alertSoft: PaneSetTokens.Dark.alertSoft,
                glass: PaneSetTokens.Dark.glass,
                panelFill: PaneSetTokens.Dark.panelFill,
                jointFill: PaneSetTokens.Dark.jointFill,
                panelInk: PaneSetTokens.Dark.panelInk,
                hintBg: PaneSetTokens.Dark.hintBg,
                hintFg: PaneSetTokens.Dark.hintFg,
                indexBg: PaneSetTokens.Dark.indexBg,
                indexFg: PaneSetTokens.Dark.indexFg,
                tileRing: PaneSetTokens.Dark.tileRing,
                backdrop: PaneSetTokens.Dark.backdrop,
                hairline: PaneSetTokens.Dark.hairline,
                fieldWash: PaneSetTokens.Dark.fieldWash,
                windowRim: PaneSetTokens.Dark.windowRim,
                zoneWash: PaneSetTokens.Dark.zoneWash,
                previewBlue: PaneSetTokens.Dark.previewBlue
            )
        }
    }

    public func effectivePanelFill(
        accessibility: AccessibilityDisplaySettings,
        transparencyPercent: Int = 0
    ) -> UInt32 {
        if accessibility.reduceTransparency {
            return panelFill
        }
        let clamped = min(60, max(0, transparencyPercent))
        guard clamped > 0 else { return glass }
        let baseAlpha = Double(glass & 0xFF)
        let scaled = Int((baseAlpha * Double(100 - clamped) / 100.0).rounded())
        let alpha = UInt32(min(255, max(88, scaled)))
        return (glass & 0xFFFF_FF00) | alpha
    }

    public func effectiveBorderColor(accessibility: AccessibilityDisplaySettings) -> UInt32 {
        accessibility.increaseContrast ? edge : rule
    }

    public func effectiveAnimationDuration(baseMs: Double, accessibility: AccessibilityDisplaySettings) -> TimeInterval {
        accessibility.reduceMotion ? 0 : baseMs / 1000.0
    }
}

public extension NSColor {
    convenience init(rgbaHex: UInt32) {
        let r = CGFloat((rgbaHex >> 24) & 0xFF) / 255.0
        let g = CGFloat((rgbaHex >> 16) & 0xFF) / 255.0
        let b = CGFloat((rgbaHex >> 8) & 0xFF) / 255.0
        let a = CGFloat(rgbaHex & 0xFF) / 255.0
        self.init(srgbRed: r, green: g, blue: b, alpha: a)
    }
}

public enum PaneSetMarkGeometry {
    public static func makeCGPath(in rect: CGRect, flipped: Bool = true) -> CGPath {
        let path = CGMutablePath()
        let sx = rect.width / 16.0
        let sy = rect.height / 16.0
        func pt(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
            let py = flipped ? y : (16.0 - y)
            return CGPoint(x: rect.minX + x * sx, y: rect.minY + py * sy)
        }
        path.move(to: pt(1, 7))
        path.addQuadCurve(to: pt(3, 5), control: pt(1, 5))
        path.addLine(to: pt(5, 5))
        path.addCurve(to: pt(8, 7), control1: pt(6.5, 5), control2: pt(6.5, 7))
        path.addQuadCurve(to: pt(9, 5.5), control: pt(9, 7))
        path.addLine(to: pt(9, 3))
        path.addQuadCurve(to: pt(11, 1), control: pt(9, 1))
        path.addLine(to: pt(13, 1))
        path.addQuadCurve(to: pt(15, 3), control: pt(15, 1))
        path.addLine(to: pt(15, 9))
        path.addQuadCurve(to: pt(13, 11), control: pt(15, 11))
        path.addLine(to: pt(11, 11))
        path.addCurve(to: pt(8, 9), control1: pt(9.5, 11), control2: pt(9.5, 9))
        path.addQuadCurve(to: pt(7, 10.5), control: pt(7, 9))
        path.addLine(to: pt(7, 13))
        path.addQuadCurve(to: pt(5, 15), control: pt(7, 15))
        path.addLine(to: pt(3, 15))
        path.addQuadCurve(to: pt(1, 13), control: pt(1, 15))
        path.closeSubpath()
        return path
    }

    @MainActor
    public static func makeTemplateStatusImage(size: CGFloat = 16.0) -> NSImage {
        let image = NSImage(size: NSSize(width: size, height: size), flipped: true) { rect in
            guard let ctx = NSGraphicsContext.current?.cgContext else { return false }
            ctx.addPath(makeCGPath(in: rect, flipped: true))
            ctx.setFillColor(NSColor.black.cgColor)
            ctx.fillPath(using: .evenOdd)
            return true
        }
        image.isTemplate = true
        return image
    }
}
