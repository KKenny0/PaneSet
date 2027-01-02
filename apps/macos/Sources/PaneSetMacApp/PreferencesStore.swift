import AppKit
import Foundation
import PaneSetMacCore

@MainActor
final class PreferencesStore {
    let settings: HotkeySettingsStore

    var themeMode: ThemeMode {
        get { settings.themeMode }
        set { settings.setThemeMode(newValue) }
    }

    var usePaperInLight: Bool {
        get { settings.usePaperInLight }
        set { settings.setUsePaperInLight(newValue) }
    }

    var dragEnabled: Bool {
        get { settings.dragEnabled }
        set { settings.setDragEnabled(newValue) }
    }

    var dragModifier: DragModifierMask {
        get { settings.dragModifier }
        set { settings.setDragModifier(newValue) }
    }

    var defaultGap: Int32 {
        get { settings.defaultGap }
        set { settings.setDefaultGap(newValue) }
    }

    var defaultArrangement: ArrangementKind {
        get { settings.defaultArrangement }
        set { settings.setDefaultArrangement(newValue) }
    }

    var defaultCreateLiveGroup: Bool {
        get { settings.defaultCreateLiveGroup }
        set { settings.setDefaultCreateLiveGroup(newValue) }
    }

    var showMenuBarIcon: Bool {
        get { settings.showMenuBarIcon }
        set { settings.setShowMenuBarIcon(newValue) }
    }

    var backgroundTransparencyPercent: Int {
        get { settings.backgroundTransparencyPercent }
        set { settings.setBackgroundTransparencyPercent(newValue) }
    }

    private var observers: [UUID: () -> Void] = [:]
    private var appearanceObservation: NSKeyValueObservation?

    init(settings: HotkeySettingsStore = HotkeySettingsStore()) {
        self.settings = settings
        self.settings.onChange = { [weak self] in
            self?.notifyChanged()
        }

        NSWorkspace.shared.notificationCenter.addObserver(
            self,
            selector: #selector(handleAccessibilityChanged),
            name: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification,
            object: nil
        )
        appearanceObservation = NSApp.observe(\.effectiveAppearance, options: [.new]) { [weak self] _, _ in
            Task { @MainActor in
                self?.notifyChanged()
            }
        }
    }

    var systemIsDark: Bool {
        let match = NSApp.effectiveAppearance.bestMatch(from: [.darkAqua, .aqua])
        return match == .darkAqua
    }

    var accessibility: AccessibilityDisplaySettings {
        AccessibilityDisplaySettings.current()
    }

    var currentPalette: ThemePalette {
        ThemePalette.resolve(
            mode: themeMode,
            usePaperInLight: usePaperInLight,
            systemIsDark: systemIsDark
        )
    }

    func effectivePanelFillColor() -> NSColor {
        NSColor(
            rgbaHex: currentPalette.effectivePanelFill(
                accessibility: accessibility,
                transparencyPercent: backgroundTransparencyPercent
            )
        )
    }

    func addObserver(_ handler: @escaping () -> Void) -> UUID {
        let id = UUID()
        observers[id] = handler
        return id
    }

    func removeObserver(_ id: UUID) {
        observers.removeValue(forKey: id)
    }

    @objc private func handleAccessibilityChanged() {
        notifyChanged()
    }

    private func notifyChanged() {
        for handler in observers.values {
            handler()
        }
    }
}
