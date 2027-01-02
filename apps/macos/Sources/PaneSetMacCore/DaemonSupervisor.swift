import Foundation

public struct DaemonLaunchConfig: Equatable, Sendable {
    public var socketPath: String
    public var stateDir: String?
    public var extraDaemonArgs: [String]
    public var extraDaemonEnv: [String: String]

    public init(
        socketPath: String = UnixSocketClient.defaultSocketPath(),
        stateDir: String? = nil,
        extraDaemonArgs: [String] = [],
        extraDaemonEnv: [String: String] = [:]
    ) {
        self.socketPath = socketPath
        self.stateDir = stateDir
        self.extraDaemonArgs = extraDaemonArgs
        self.extraDaemonEnv = extraDaemonEnv
    }

    public static func fromProcessEnvironment(
        arguments: [String] = CommandLine.arguments,
        environment: [String: String] = ProcessInfo.processInfo.environment
    ) -> DaemonLaunchConfig {
        var socket = environment["PANESET_SOCKET"] ?? UnixSocketClient.defaultSocketPath()
        var stateDir = environment["PANESET_STATE_DIR"]
        var disableStage = environment["PANESET_DISABLE_STAGE"] == "1"
        var extraArgs: [String] = []

        var i = 1
        while i < arguments.count {
            let arg = arguments[i]
            if arg == "--socket", i + 1 < arguments.count {
                socket = arguments[i + 1]
                i += 2
                continue
            }
            if arg == "--state-dir", i + 1 < arguments.count {
                stateDir = arguments[i + 1]
                i += 2
                continue
            }
            if arg == "--no-stage" {
                disableStage = true
                i += 1
                continue
            }
            if arg == "--no-watchdog" || arg == "--mock" {
                extraArgs.append(arg)
                i += 1
                continue
            }
            i += 1
        }
        if !disableStage && !extraArgs.contains("--no-watchdog") {
            extraArgs.insert("--enable-stage", at: 0)
        }
        return DaemonLaunchConfig(
            socketPath: socket,
            stateDir: stateDir,
            extraDaemonArgs: extraArgs
        )
    }
}

public enum DaemonSupervisorError: Error, LocalizedError, Sendable {
    case binaryNotFound([String])
    case spawnFailed(String)
    case readyTimeout(String)

    public var errorDescription: String? {
        switch self {
        case let .binaryNotFound(candidates):
            return "未找到 panesetd 可执行文件（已检查：\(candidates.joined(separator: ", "))）"
        case let .spawnFailed(reason):
            return "启动 panesetd 失败：\(reason)"
        case let .readyTimeout(socket):
            return "等待 panesetd 在 \(socket) 就绪超时"
        }
    }
}

public final class DaemonSupervisor: @unchecked Sendable {
    public let config: DaemonLaunchConfig
    public let client: UnixSocketClient
    public private(set) var spawnedBySelf: Bool = false

    private let lock = NSLock()
    private var spawnedProcess: Process?
    private let readyTimeout: TimeInterval

    public init(config: DaemonLaunchConfig, readyTimeout: TimeInterval = 1.5) {
        self.config = config
        self.client = UnixSocketClient(socketPath: config.socketPath)
        self.readyTimeout = readyTimeout
    }

    deinit {
        shutdownIfOwned()
    }

    public func ensureRunning() throws {
        lock.lock()
        if let proc = spawnedProcess, !proc.isRunning {
            spawnedProcess = nil
            spawnedBySelf = false
        }
        lock.unlock()

        if (try? client.ping()) != nil {
            return
        }

        var effectiveEnv = ProcessInfo.processInfo.environment
        if effectiveEnv["PANESET_HOST_PID"] == nil {
            effectiveEnv["PANESET_HOST_PID"] = String(ProcessInfo.processInfo.processIdentifier)
        }
        for (k, v) in config.extraDaemonEnv {
            effectiveEnv[k] = v
        }

        let binaryPath = try resolveDaemonBinary(environment: effectiveEnv)
        let process = Process()
        process.executableURL = URL(fileURLWithPath: binaryPath)

        var args: [String] = []
        if config.socketPath != UnixSocketClient.defaultSocketPath() {
            args.append(contentsOf: ["--socket", config.socketPath])
        }
        if let stateDir = config.stateDir {
            args.append(contentsOf: ["--state-dir", stateDir])
        }
        args.append(contentsOf: config.extraDaemonArgs)
        process.arguments = args

        process.environment = effectiveEnv
        process.standardOutput = FileHandle.nullDevice
        process.standardError = FileHandle.nullDevice

        do {
            try process.run()
        } catch {
            throw DaemonSupervisorError.spawnFailed(error.localizedDescription)
        }

        let deadline = Date().addingTimeInterval(readyTimeout)
        while Date() < deadline {
            if (try? client.ping()) != nil {
                lock.lock()
                spawnedProcess = process
                spawnedBySelf = true
                lock.unlock()
                return
            }
            if !process.isRunning {
                if (try? client.ping()) != nil {
                    return
                }
                throw DaemonSupervisorError.readyTimeout("panesetd 提前退出（退出码 \(process.terminationStatus)）")
            }
            Thread.sleep(forTimeInterval: 0.02)
        }

        process.terminate()
        process.waitUntilExit()
        throw DaemonSupervisorError.readyTimeout(config.socketPath)
    }

    public func shutdownIfOwned() {
        lock.lock()
        let owned = spawnedBySelf
        let process = spawnedProcess
        spawnedProcess = nil
        spawnedBySelf = false
        lock.unlock()

        guard owned else { return }
        _ = try? client.shutdown()

        guard let process else { return }
        let deadline = Date().addingTimeInterval(2.0)
        while process.isRunning && Date() < deadline {
            Thread.sleep(forTimeInterval: 0.02)
        }
        if process.isRunning {
            process.terminate()
            process.waitUntilExit()
        }
    }

    public func resolveDaemonBinary(
        environment: [String: String] = ProcessInfo.processInfo.environment,
        executablePath: String = Bundle.main.executablePath ?? CommandLine.arguments[0],
        currentDirectory: String = FileManager.default.currentDirectoryPath
    ) throws -> String {
        let fm = FileManager.default
        var checked: [String] = []

        if let envBin = environment["PANESETD_BIN"], !envBin.isEmpty {
            checked.append(envBin)
            if fm.isExecutableFile(atPath: envBin) {
                return envBin
            }
        }

        let sibling = URL(fileURLWithPath: executablePath)
            .deletingLastPathComponent()
            .appendingPathComponent("panesetd")
            .path
        checked.append(sibling)
        if fm.isExecutableFile(atPath: sibling) {
            return sibling
        }

        var searchDir = URL(fileURLWithPath: currentDirectory)
        for _ in 0..<5 {
            for profile in ["release", "debug"] {
                let candidate = searchDir
                    .appendingPathComponent("target")
                    .appendingPathComponent(profile)
                    .appendingPathComponent("panesetd")
                    .path
                checked.append(candidate)
                if fm.isExecutableFile(atPath: candidate) {
                    return candidate
                }
            }
            let parent = searchDir.deletingLastPathComponent()
            if parent.path == searchDir.path { break }
            searchDir = parent
        }

        throw DaemonSupervisorError.binaryNotFound(checked)
    }
}
