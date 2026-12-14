import { type ReactNode, useMemo } from 'react'
import { TapGestureRecognizer, Text, View, useColorScheme } from 'nitro-ui-renderer'

export interface Palette {
  bg: string
  card: string
  ink: string
  dim: string
  line: string
  accentBg: string
  accentInk: string
  danger: string
  dangerBg: string
  subtleBg: string
}

export function usePalette(): Palette {
  const scheme = useColorScheme()
  if (scheme === 'dark') {
    return {
      bg: '#000000',
      card: '#111111',
      ink: '#ffffff',
      dim: '#a3a3a3',
      line: '#262626',
      accentBg: '#ffffff',
      accentInk: '#000000',
      danger: '#ff7a7a',
      dangerBg: '#2b1212',
      subtleBg: '#1c1c1c',
    }
  }
  return {
    bg: '#f7f7f7',
    card: '#ffffff',
    ink: '#0a0a0a',
    dim: '#666666',
    line: '#e5e5e5',
    accentBg: '#0a0a0a',
    accentInk: '#ffffff',
    danger: '#bd2020',
    dangerBg: '#fdecec',
    subtleBg: '#efefef',
  }
}

export function Card({
  children,
  palette,
}: {
  children: ReactNode
  palette: Palette
}) {
  return (
    <View
      layout={{ padding: 16, borderWidth: 1, gap: 10 }}
      style={{
        background: palette.card,
        borderColor: palette.line,
        cornerRadius: 14,
      }}
    >
      {children}
    </View>
  )
}

export function ActionButton({
  label,
  onPress,
  palette,
  variant = 'secondary',
  disabled = false,
  flex,
}: {
  label: string
  onPress: () => void
  palette: Palette
  variant?: 'primary' | 'secondary' | 'danger'
  disabled?: boolean
  flex?: number
}) {
  const tap = useMemo(() => {
    const recognizer = new TapGestureRecognizer()
    recognizer.onTap = () => {
      if (!disabled) onPress()
    }
    return [recognizer]
  }, [disabled, onPress])

  let background = palette.subtleBg
  let borderColor = palette.line
  let textColor = palette.ink
  if (variant === 'primary') {
    background = palette.accentBg
    borderColor = palette.accentBg
    textColor = palette.accentInk
  } else if (variant === 'danger') {
    background = palette.dangerBg
    borderColor = palette.danger
    textColor = palette.danger
  }

  return (
    <View
      layout={{
        paddingVertical: 12,
        paddingHorizontal: 14,
        borderWidth: 1,
        alignItems: 'center',
        justifyContent: 'center',
        ...(flex !== undefined ? { flex } : {}),
      }}
      style={{
        background,
        borderColor,
        cornerRadius: 10,
        opacity: disabled ? 0.5 : 1,
      }}
      gestureRecognizers={tap}
    >
      <Text fontSize={14} fontWeight="semibold" color={textColor} numberOfLines={1}>
        {label}
      </Text>
    </View>
  )
}

export function Chip({
  label,
  selected,
  onPress,
  palette,
}: {
  label: string
  selected?: boolean
  onPress: () => void
  palette: Palette
}) {
  const tap = useMemo(() => {
    const recognizer = new TapGestureRecognizer()
    recognizer.onTap = onPress
    return [recognizer]
  }, [onPress])

  return (
    <View
      layout={{ paddingVertical: 7, paddingHorizontal: 12, borderWidth: 1 }}
      style={{
        background: selected ? palette.accentBg : palette.subtleBg,
        borderColor: selected ? palette.accentBg : palette.line,
        cornerRadius: 999,
      }}
      gestureRecognizers={tap}
    >
      <Text
        fontSize={13}
        fontWeight={selected ? 'semibold' : 'regular'}
        color={selected ? palette.accentInk : palette.ink}
        numberOfLines={1}
      >
        {label}
      </Text>
    </View>
  )
}

export function ToggleRow({
  title,
  subtitle,
  value,
  onToggle,
  palette,
}: {
  title: string
  subtitle: string
  value: boolean
  onToggle: () => void
  palette: Palette
}) {
  const tap = useMemo(() => {
    const recognizer = new TapGestureRecognizer()
    recognizer.onTap = onToggle
    return [recognizer]
  }, [onToggle])

  return (
    <View
      layout={{
        flexDirection: 'row',
        alignItems: 'center',
        justifyContent: 'space-between',
        gap: 12,
        paddingVertical: 8,
      }}
      gestureRecognizers={tap}
    >
      <View layout={{ flex: 1, gap: 2 }}>
        <Text fontSize={15} fontWeight="medium" color={palette.ink}>
          {title}
        </Text>
        <Text fontSize={12} color={palette.dim}>
          {subtitle}
        </Text>
      </View>
      <View
        layout={{
          paddingVertical: 6,
          paddingHorizontal: 12,
          borderWidth: 1,
          minWidth: 58,
          alignItems: 'center',
        }}
        style={{
          background: value ? palette.accentBg : palette.subtleBg,
          borderColor: value ? palette.accentBg : palette.line,
          cornerRadius: 999,
        }}
      >
        <Text
          fontSize={12}
          fontWeight="semibold"
          color={value ? palette.accentInk : palette.dim}
          numberOfLines={1}
        >
          {value ? 'ON' : 'OFF'}
        </Text>
      </View>
    </View>
  )
}
