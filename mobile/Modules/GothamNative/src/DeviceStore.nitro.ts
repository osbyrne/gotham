import { Android, iOS, type HybridObject } from 'nitro-core'

export * from '#nitro/DeviceStore'

@iOS({ language: 'swift', implementation: { className: 'HybridDeviceStore' } })
@Android({ language: 'kotlin', implementation: { className: 'HybridDeviceStore' } })
export declare class DeviceStore extends HybridObject {
  static getString(key: string): string
  static setString(key: string, value: string): void
  static remove(key: string): void
}
