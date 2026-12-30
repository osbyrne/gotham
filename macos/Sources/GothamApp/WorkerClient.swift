import Foundation

public enum WorkerError: LocalizedError, Sendable {
    case executableNotFound(String)
    case notRunning
    case brokenPipe
    case invalidJSON
    case launchFailed(String)

    public var errorDescription: String? {
        switch self {
        case .executableNotFound(let path):
            return "Could not find the Gotham worker binary at \(path)."
        case .notRunning:
            return "The Gotham worker is not running."
        case .brokenPipe:
            return "Gotham stopped responding. Reopen the app."
        case .invalidJSON:
            return "Gotham returned an unreadable response."
        case .launchFailed(let message):
            return "Could not start the Gotham worker. \(message)"
        }
    }
}

public protocol WorkerTransport: Sendable {
    func send(_ line: Data) async throws -> JSONValue
    func shutdown() async
}

/// Manages the bundled `gotham desktop-stdio --services` child process.
/// Reads run on a dedicated serial queue so neither the main actor nor Swift's
/// cooperative thread pool is ever blocked by stdio I/O.
public final class StdioWorkerClient: WorkerTransport, @unchecked Sendable {
    private let queue = DispatchQueue(label: "dev.osbyrne.gotham.worker", qos: .userInitiated)
    private let stateLock = NSLock()
    private var process: Process?
    private var stdinHandle: FileHandle?
    private var stdoutHandle: FileHandle?
    private var readBuffer = Data()
    private var isStopped = false

    public init() {}

    public static func locateWorkerExecutable() -> URL? {
        let env = ProcessInfo.processInfo.environment
        if let override = env["GOTHAM_WORKER"], !override.isEmpty {
            let url = URL(fileURLWithPath: override)
            if FileManager.default.isExecutableFile(atPath: url.path) {
                return url
            }
        }

        if let exeURL = Bundle.main.executableURL {
            let sibling = exeURL.deletingLastPathComponent().appendingPathComponent("gotham")
            if FileManager.default.isExecutableFile(atPath: sibling.path) {
                return sibling
            }
        }

        let currentExe = URL(fileURLWithPath: CommandLine.arguments[0]).standardizedFileURL
        let siblingFromArg = currentExe.deletingLastPathComponent().appendingPathComponent("gotham")
        if FileManager.default.isExecutableFile(atPath: siblingFromArg.path) {
            return siblingFromArg
        }

        // Development fallback when launched via `swift run` from repo root or `macos/`.
        let cwd = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
        for candidate in [
            cwd.appendingPathComponent("target/release/gotham"),
            cwd.appendingPathComponent("target/debug/gotham"),
            cwd.deletingLastPathComponent().appendingPathComponent("target/release/gotham"),
            cwd.deletingLastPathComponent().appendingPathComponent("target/debug/gotham"),
        ] {
            if FileManager.default.isExecutableFile(atPath: candidate.path) {
                return candidate
            }
        }

        return nil
    }

    public func start(startCapture: Bool = false) throws {
        guard let workerURL = Self.locateWorkerExecutable() else {
            throw WorkerError.executableNotFound("Contents/MacOS/gotham")
        }

        let proc = Process()
        proc.executableURL = workerURL
        var args = ["desktop-stdio", "--services"]
        if startCapture {
            args.append("--capture")
        }
        proc.arguments = args
        proc.environment = ProcessInfo.processInfo.environment

        let inPipe = Pipe()
        let outPipe = Pipe()
        proc.standardInput = inPipe
        proc.standardOutput = outPipe
        proc.standardError = FileHandle.standardError

        do {
            try proc.run()
        } catch {
            throw WorkerError.launchFailed(error.localizedDescription)
        }

        stateLock.withLock {
            self.process = proc
            self.stdinHandle = inPipe.fileHandleForWriting
            self.stdoutHandle = outPipe.fileHandleForReading
            self.readBuffer.removeAll(keepingCapacity: true)
            self.isStopped = false
        }
    }

    public func send(_ line: Data) async throws -> JSONValue {
        try await withCheckedThrowingContinuation { continuation in
            queue.async { [weak self] in
                guard let self else {
                    continuation.resume(throwing: WorkerError.notRunning)
                    return
                }
                do {
                    let reply = try self.sendSync(line)
                    continuation.resume(returning: reply)
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    private func sendSync(_ line: Data) throws -> JSONValue {
        let (stdin, stdout, stopped) = stateLock.withLock {
            (self.stdinHandle, self.stdoutHandle, self.isStopped)
        }
        guard !stopped, let stdin, let stdout else {
            throw WorkerError.notRunning
        }

        var payload = line
        if payload.last != 0x0A {
            payload.append(0x0A)
        }

        do {
            try stdin.write(contentsOf: payload)
        } catch {
            throw WorkerError.brokenPipe
        }

        while true {
            if let newlineIndex = readBuffer.firstIndex(of: 0x0A) {
                let lineData = readBuffer.prefix(upTo: newlineIndex)
                readBuffer.removeSubrange(...newlineIndex)
                if lineData.isEmpty {
                    continue
                }
                do {
                    return try JSONValue.decode(Data(lineData))
                } catch {
                    throw WorkerError.invalidJSON
                }
            }

            let chunk = stdout.availableData
            if chunk.isEmpty {
                throw WorkerError.brokenPipe
            }
            readBuffer.append(chunk)
        }
    }

    public func shutdown() async {
        terminateSync()
    }

    public func terminateSync() {
        let proc = stateLock.withLock { () -> Process? in
            self.isStopped = true
            let p = self.process
            self.process = nil
            try? self.stdinHandle?.close()
            self.stdinHandle = nil
            self.stdoutHandle = nil
            return p
        }
        if let proc, proc.isRunning {
            proc.terminate()
        }
    }
}
