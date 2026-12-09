import { useEffect, useState } from 'react'

/** «2 ч 14 мин» / «5 мин» / «меньше минуты». */
export function formatUptime(startedAtSecs: number, nowMs: number): string {
  const secs = Math.max(0, Math.floor(nowMs / 1000 - startedAtSecs))
  const h = Math.floor(secs / 3600)
  const m = Math.floor((secs % 3600) / 60)
  if (h > 0) return `${h} ч ${m} мин`
  if (m > 0) return `${m} мин`
  return 'меньше минуты'
}

/** «сегодня, 14:02» / «вчера, 9:15» / «3 дек, 14:02». */
export function formatWhen(secs: number | string | null | undefined): string | null {
  const n = Number(secs)
  if (!Number.isFinite(n) || n <= 0) return null
  const d = new Date(n * 1000)
  const now = new Date()
  const time = d.toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' })
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime()
  const diff = Math.round((day(now) - day(d)) / 86_400_000)
  if (diff === 0) return `сегодня, ${time}`
  if (diff === 1) return `вчера, ${time}`
  return `${d.toLocaleDateString('ru-RU', { day: 'numeric', month: 'short' })}, ${time}`
}

/** Короткое «5 мин назад». */
export function formatAgo(secs: number, nowMs: number): string {
  const diff = Math.max(0, Math.floor(nowMs / 1000 - secs))
  if (diff < 60) return 'только что'
  if (diff < 3600) return `${Math.floor(diff / 60)} мин назад`
  if (diff < 86400) return `${Math.floor(diff / 3600)} ч назад`
  return formatWhen(secs) ?? ''
}

export function strategyLabel(name: string): string {
  // «general (FAKE TLS AUTO ALT2)» → «FAKE TLS AUTO ALT2»; «general» → «Стандартная»
  const m = /^general\s*\((.+)\)$/i.exec(name.trim())
  if (m) return m[1]
  if (/^general$/i.test(name.trim())) return 'Стандартная'
  return name
}

/** Тик раз в N мс — для «работает N мин». */

export function useNow(intervalMs = 30_000): number {
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), intervalMs)
    return () => window.clearInterval(id)
  }, [intervalMs])
  return now
}
