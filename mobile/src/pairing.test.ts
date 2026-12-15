import { describe, expect, test } from 'bun:test'
import { parsePairingQr } from './pairing'

describe('parsePairingQr', () => {
  test('parses gotham://pair QR URI with percent-encoded LAN URL and key', () => {
    const uri = 'gotham://pair?url=http%3A%2F%2F192.168.1.42%3A4784%2F&key=uuid-1234-5678'
    expect(parsePairingQr(uri)).toEqual({
      serverUrl: 'http://192.168.1.42:4784',
      mobileKey: 'uuid-1234-5678',
    })
  })

  test('parses JSON QR payload', () => {
    const payload = JSON.stringify({ url: 'http://192.168.1.10:4784', key: 'abc-def' })
    expect(parsePairingQr(payload)).toEqual({
      serverUrl: 'http://192.168.1.10:4784',
      mobileKey: 'abc-def',
    })
  })

  test('rejects invalid schemes, missing key, or malformed strings', () => {
    expect(parsePairingQr('https://example.com')).toBeNull()
    expect(parsePairingQr('gotham://pair?url=ftp%3A%2F%2Fhost&key=abc')).toBeNull()
    expect(parsePairingQr('gotham://pair?url=http%3A%2F%2F192.168.1.2%3A4784&key=')).toBeNull()
    expect(parsePairingQr('not-a-qr')).toBeNull()
  })
})
