import { useEffect, useState } from "react"

/**
 * Ticks once per second ONLY while `enabled` is true (active focus or armed alarm),
 * guaranteeing zero idle timers when nothing is counting down.
 */
export const useLiveNow = (enabled: boolean): number => {
  const [now, setNow] = useState(() => Date.now())

  useEffect(() => {
    if (!enabled) return
    setNow(Date.now())
    const id = window.setInterval(() => setNow(Date.now()), 1000)
    return () => window.clearInterval(id)
  }, [enabled])

  return now
}

export const formatCountdown = (targetIso: string | null, nowMs: number): string => {
  if (!targetIso) return "00:00"
  const diffMs = Math.max(0, Date.parse(targetIso) - nowMs)
  const totalSecs = Math.floor(diffMs / 1000)
  const hrs = Math.floor(totalSecs / 3600)
  const mins = Math.floor((totalSecs % 3600) / 60)
  const secs = totalSecs % 60
  const pad = (n: number) => String(n).padStart(2, "0")
  if (hrs > 0) {
    return `${hrs}:${pad(mins)}:${pad(secs)}`
  }
  return `${pad(mins)}:${pad(secs)}`
}

export const formatRemainingMs = (ms: number | null): string => {
  if (ms === null) return "00:00"
  const totalSecs = Math.max(0, Math.floor(ms / 1000))
  const hrs = Math.floor(totalSecs / 3600)
  const mins = Math.floor((totalSecs % 3600) / 60)
  const secs = totalSecs % 60
  const pad = (n: number) => String(n).padStart(2, "0")
  return hrs > 0 ? `${hrs}:${pad(mins)}:${pad(secs)}` : `${pad(mins)}:${pad(secs)}`
}

export const formatDueLabel = (dueIso: string | null, nowMs: number): {
  readonly label: string
  readonly overdue: boolean
} | null => {
  if (!dueIso) return null
  const ts = Date.parse(dueIso)
  if (Number.isNaN(ts)) return null
  const overdue = ts < nowMs
  const deltaMins = Math.round((ts - nowMs) / 60_000)
  const absMins = Math.abs(deltaMins)

  if (absMins < 60) {
    return {
      label: overdue ? `${absMins}m overdue` : `in ${absMins}m`,
      overdue,
    }
  }
  if (absMins < 24 * 60) {
    const hrs = Math.round(absMins / 60)
    return {
      label: overdue ? `${hrs}h overdue` : `in ${hrs}h`,
      overdue,
    }
  }
  const d = new Date(ts)
  const formatted = d.toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  })
  return { label: formatted, overdue }
}

export const formatUptime = (secs: number): string => {
  if (secs < 60) return `${secs}s`
  const mins = Math.floor(secs / 60)
  if (mins < 60) return `${mins}m ${secs % 60}s`
  const hrs = Math.floor(mins / 60)
  return `${hrs}h ${mins % 60}m`
}
