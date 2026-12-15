import { Android, iOS, type HybridObject } from 'nitro-core'

export * from '#nitro/QrScanner'

@iOS({ language: 'swift', implementation: { className: 'HybridQrScanner' } })
@Android({ language: 'kotlin', implementation: { className: 'HybridQrScanner' } })
export declare class QrScanner extends HybridObject {
  static scanQrCode(): Promise<string>
}
