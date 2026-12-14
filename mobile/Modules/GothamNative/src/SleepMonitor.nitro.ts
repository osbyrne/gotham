import { Android, iOS, type HybridObject } from 'nitro-core'

export * from '#nitro/SleepMonitor'

@iOS({ language: 'swift', implementation: { className: 'HybridSleepMonitor' } })
@Android({ language: 'kotlin', implementation: { className: 'HybridSleepMonitor' } })
export declare class SleepMonitor extends HybridObject {
  static hasMicrophonePermission(): boolean
  static requestMicrophonePermission(): Promise<boolean>
  static hasNotificationPermission(): boolean
  static requestNotificationPermission(): Promise<boolean>
  static setPassiveTrackingEnabled(enabled: boolean): void
  static getPassiveTrackingEnabled(): boolean
  static configureArmedWindow(
    enabled: boolean,
    startHour: number,
    startMinute: number,
    endHour: number,
    endMinute: number,
    listenBreathing: boolean,
  ): void
  static startSleepSession(
    listenBreathing: boolean,
    autoStopOnUnlock: boolean,
    maxHours: number,
  ): Promise<boolean>
  static stopSleepSession(): Promise<string>
  static getSessionStatusJson(): string
  static getEstimatedScheduleJson(): string
  static drainCompletedSessionsJson(): string
}
