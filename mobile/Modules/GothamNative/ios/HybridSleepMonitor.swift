import Foundation
internal import NitroModules

final class HybridSleepMonitor: HybridSleepMonitorSpec {
  static func hasMicrophonePermission() throws -> Bool { false }
  static func requestMicrophonePermission() throws -> any Promise<Bool> { .resolved(with: false) }
  static func hasNotificationPermission() throws -> Bool { false }
  static func requestNotificationPermission() throws -> any Promise<Bool> { .resolved(with: false) }
  static func setPassiveTrackingEnabled(enabled: Bool) throws {}
  static func getPassiveTrackingEnabled() throws -> Bool { false }
  static func configureArmedWindow(
    enabled: Bool,
    startHour: Double,
    startMinute: Double,
    endHour: Double,
    endMinute: Double,
    listenBreathing: Bool
  ) throws {}
  static func startSleepSession(
    listenBreathing: Bool,
    autoStopOnUnlock: Bool,
    maxHours: Double
  ) throws -> any Promise<Bool> { .resolved(with: false) }
  static func stopSleepSession() throws -> any Promise<String> { .resolved(with: "") }
  static func getSessionStatusJson() throws -> String { "{}" }
  static func getEstimatedScheduleJson() throws -> String { "{}" }
  static func drainCompletedSessionsJson() throws -> String { "[]" }
}
