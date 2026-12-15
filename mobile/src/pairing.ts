export interface PairingCredentials {
  serverUrl: string
  mobileKey: string
}

function normalizeHttpUrl(raw: string): string | null {
  const trimmed = raw.trim().replace(/\/+$/, '')
  if (!/^https?:\/\/[^\s/$.?#].[^\s]*$/i.test(trimmed)) {
    return null
  }
  return trimmed
}

export function parsePairingQr(raw: string): PairingCredentials | null {
  const trimmed = raw.trim()
  if (!trimmed) return null

  if (trimmed.startsWith('gotham://pair')) {
    const qIndex = trimmed.indexOf('?')
    if (qIndex < 0) return null
    const query = trimmed.slice(qIndex + 1)
    let rawUrl = ''
    let rawKey = ''
    for (const part of query.split('&')) {
      const eq = part.indexOf('=')
      if (eq < 0) continue
      const k = part.slice(0, eq)
      const v = part.slice(eq + 1)
      try {
        const decoded = decodeURIComponent(v.replace(/\+/g, ' '))
        if (k === 'url') rawUrl = decoded
        if (k === 'key') rawKey = decoded
      } catch {
        return null
      }
    }
    const serverUrl = normalizeHttpUrl(rawUrl)
    const mobileKey = rawKey.trim()
    if (!serverUrl || !mobileKey) return null
    return { serverUrl, mobileKey }
  }

  if (trimmed.startsWith('{')) {
    try {
      const parsed = JSON.parse(trimmed) as { url?: unknown; key?: unknown }
      if (typeof parsed.url !== 'string' || typeof parsed.key !== 'string') {
        return null
      }
      const serverUrl = normalizeHttpUrl(parsed.url)
      const mobileKey = parsed.key.trim()
      if (!serverUrl || !mobileKey) return null
      return { serverUrl, mobileKey }
    } catch {
      return null
    }
  }

  return null
}
