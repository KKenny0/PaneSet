import AppKit
import Foundation
import PaneSetMacCore

@MainActor
final class PreferencesStore {
    private enum Keys {
        static let themeMode = "paneset.themeMode"
        static let usePaperInLight = "paneset.usePaperInLight"
    }

    var themeMode: ThemeMode {
        didSet {
            UserDefaults.standard.set(themeMode.rawValue, forKey: Keys.themeMode)
            notifyChanged()
        }
    }

    var usePaperInLight: Bool {
        didSet {
            UserDefaults.standard.set(usePaperInLight, forKey: Keys.usePaperInLight)
            notifyChanged()
        }
    }

    private var observers: [UUID: () -> Void] = [:]
    private var appearanceObservation: NSKeyValueObservation?

    init() {
        let rawMode = UserDefaults.standard.string(forKey: Keys.themeMode) ?? ThemeMode.system.rawValue
        self.themeMode = ThemeMode(rawValue: rawMode) ?? .system
        self.usePaperInLight = UserDefaults.standard.bool(forKey: Keys.usePaperInLight)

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
