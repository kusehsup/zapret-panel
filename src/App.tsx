import { useCallback, useEffect, useRef, useState } from 'react'
import { AdminBar } from './components/AdminBar'
import { LogConsole } from './components/LogConsole'
import { PowerToggle } from './components/PowerToggle'
import { ProbeBar } from './components/ProbeBar'
import { StrategySelect } from './components/StrategySelect'
import { TelegramBar } from './components/TelegramBar'
import { UpdateBar } from './components/UpdateBar'
import {
  applyUpdate,
  bootstrapOnStart,
  checkUpdates,
  getPreferredStrategy,
  getStatus,
  isAdmin,
  listStrategies,
  onProbeProgress,
  onWinwsLog,
  probeStrategies,
  relaunchAsAdmin,
  startBypass,
  stopBypass,
  tgGetStatus,
  tgStart,
  tgStop,
  type BypassStatus,
  type ProbeProgress,
  type ProbeResult,
  type StrategyInfo,
  type TgStatus,
  type UpdateInfo,
} from './lib/api'
import { cn } from './lib/cn'

const fallbackStatus: BypassStatus = {
  running: false,
  strategy: null,
  pid: null,
  message: 'Готов к запуску',
}

function App() {
  const [status, setStatus] = useState<BypassStatus>(fallbackStatus)
  const [strategies, setStrategies] = useState<StrategyInfo[]>([])
  const [selected, setSelected] = useState('')
  const [update, setUpdate] = useState<UpdateInfo | null>(null)
  const [tg, setTg] = useState<TgStatus | null>(null)
  const [busy, setBusy] = useState(false)
  const [probing, setProbing] = useState(false)
  const [probeProgress, setProbeProgress] = useState<ProbeProgress | null>(null)
  const [probeResult, setProbeResult] = useState<ProbeResult | null>(null)
  const [logs, setLogs] = useState<string[]>([])
  const [error, setError] = useState<string | null>(null)
  const [elevated, setElevated] = useState<boolean | null>(null)
  const [isTauri, setIsTauri] = useState(true)
  const bootstrapped = useRef(false)

  const refresh = useCallback(async () => {
    try {
      const [nextStatus, nextStrategies, preferred, nextTg, admin] = await Promise.all([
        getStatus(),
        listStrategies(),
        getPreferredStrategy(),
        tgGetStatus(),
        isAdmin(),
      ])
      setStatus(nextStatus)
      setStrategies(nextStrategies)
      setTg(nextTg)
      setElevated(admin)
      setSelected((prev) => {
        if (prev && nextStrategies.some((s) => s.id === prev)) return prev
        if (preferred && nextStrategies.some((s) => s.id === preferred)) return preferred
        if (nextStatus.strategy && nextStrategies.some((s) => s.id === nextStatus.strategy)) {
          return nextStatus.strategy
        }
        return nextStrategies[0]?.id ?? ''
      })
      setIsTauri(true)
    } catch {
      setIsTauri(false)
      setElevated(false)
      setError('Открой через `npm run tauri:dev`')
    }
  }, [])

  const runAutoProbe = useCallback(async () => {
    setProbing(true)
    setProbeProgress(null)
    setError(null)
    try {
      const result = await probeStrategies()
      setProbeResult(result)
      if (result.best_id) {
        setSelected(result.best_id)
        setLogs([])
        setStatus(await startBypass(result.best_id))
      } else {
        setStatus(await getStatus())
      }
      await refresh()
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e))
      setProbing(false)
      setStatus(await getStatus().catch(() => fallbackStatus))
      return
    }
    setProbing(false)
  }, [refresh])

  useEffect(() => {
    void refresh()
  }, [refresh])

  useEffect(() => {
    if (!isTauri || bootstrapped.current) return
    bootstrapped.current = true
    let cancelled = false

    void (async () => {
      setError(null)
      try {
        // Soft bootstrap: never freeze Admin / Stop.
        const info = await checkUpdates().catch(() => null)
        if (cancelled) return
        if (info) {
          setUpdate(info)
          if (info.available && info.current === 'none') {
            setUpdate(await applyUpdate())
          }
        }

        const boot = await bootstrapOnStart()
        if (cancelled) return
        setElevated(boot.elevated)
        setTg(boot.tg)
        if (boot.strategy_id) setSelected(boot.strategy_id)
        setStatus(await getStatus())
        await refresh()

        if (!boot.elevated) {
          setError(boot.message)
          return
        }

        if (boot.needs_probe) {
          await runAutoProbe()
        }
      } catch (e) {
        if (!cancelled) setError(e instanceof Error ? e.message : String(e))
      }
    })()

    return () => {
      cancelled = true
    }
  }, [isTauri, refresh, runAutoProbe])

  useEffect(() => {
    if (!isTauri) return
    let unlisten: (() => void) | undefined
    void onProbeProgress((p) => setProbeProgress(p)).then((fn) => {
      unlisten = fn
    })
    return () => unlisten?.()
  }, [isTauri])

  useEffect(() => {
    if (!isTauri) return
    let unlisten: (() => void) | undefined
    void onWinwsLog((line) => {
      setLogs((prev) => {
        const next = [...prev, line]
        return next.length > 300 ? next.slice(-300) : next
      })
    }).then((fn) => {
      unlisten = fn
    })
    return () => unlisten?.()
  }, [isTauri])

  async function withBusy(action: () => Promise<void>) {
    setBusy(true)
    setError(null)
    try {
      await action()
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e))
    } finally {
      setBusy(false)
    }
  }

  async function handleToggle() {
    // Stop always works, even during probe.
    if (status.running || probing) {
      setBusy(true)
      setError(null)
      try {
        setProbing(false)
        setStatus(await stopBypass())
        await refresh()
      } catch (e) {
        setError(e instanceof Error ? e.message : String(e))
      } finally {
        setBusy(false)
      }
      return
    }

    if (!selected) {
      setError('Сначала выбери стратегию или дождись автотеста')
      return
    }
    await withBusy(async () => {
      setLogs([])
      setStatus(await startBypass(selected))
    })
  }

  async function handleCheckUpdates() {
    await withBusy(async () => setUpdate(await checkUpdates()))
  }

  async function handleApplyUpdate() {
    await withBusy(async () => {
      setUpdate(await applyUpdate())
      await refresh()
    })
  }

  async function handleProbe() {
    await runAutoProbe()
  }

  async function handleTgToggle() {
    await withBusy(async () => {
      setTg(tg?.running ? await tgStop() : await tgStart())
    })
  }

  async function handleRelaunchAdmin() {
    setError(null)
    try {
      // Never wait on busy/probe — cancel and elevate immediately.
      setProbing(false)
      setBusy(false)
      await stopBypass().catch(() => undefined)
      await relaunchAsAdmin()
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e))
    }
  }

  // Only secondary actions lock; Admin + Stop stay usable.
  const actionLocked = busy
  const needsAdmin = elevated === false

  return (
    <div className="relative flex h-full flex-col overflow-hidden">
      <div className="pointer-events-none absolute inset-0 bg-[radial-gradient(ellipse_at_top,_rgba(61,255,168,0.08),_transparent_45%),radial-gradient(ellipse_at_bottom_right,_rgba(255,180,84,0.06),_transparent_40%),linear-gradient(180deg,#0b1210_0%,#0f1915_100%)]" />
      <div className="pointer-events-none absolute inset-0 opacity-[0.035] [background-image:linear-gradient(rgba(231,243,236,0.7)_1px,transparent_1px),linear-gradient(90deg,rgba(231,243,236,0.7)_1px,transparent_1px)] [background-size:28px_28px]" />

      <main className="relative z-10 flex h-full flex-col overflow-y-auto px-6 py-5">
        <header className="mb-5 flex items-start justify-between gap-4">
          <div>
            <div className="text-[11px] font-medium uppercase tracking-[0.28em] text-signal-dim">
              Personal control
            </div>
            <h1 className="mt-1 text-2xl font-semibold tracking-tight text-foam">Zapret Panel</h1>
          </div>
          <div
            className={cn(
              'rounded-full border px-3 py-1 font-mono text-[11px] tracking-wide',
              probing
                ? 'border-warn/40 bg-warn/10 text-warn'
                : status.running
                  ? 'border-signal/30 bg-signal/10 text-signal'
                  : 'border-line bg-ink-2/70 text-mist',
            )}
          >
            {probing ? 'TESTING' : status.running ? 'RUNNING' : 'STOPPED'}
          </div>
        </header>

        <section className="mb-6">
          <PowerToggle
            active={status.running || probing}
            busy={actionLocked && !status.running && !probing}
            onToggle={() => void handleToggle()}
          />
          <p className="mt-5 text-center text-sm text-mist">{status.message}</p>
          {status.pid ? (
            <p className="mt-1 text-center font-mono text-[11px] text-mist/60">pid {status.pid}</p>
          ) : null}
        </section>

        <LogConsole lines={logs} className="mb-4" />

        <section className="mt-auto space-y-3 pb-1">
          <AdminBar
            elevated={elevated}
            highlight={needsAdmin}
            onRelaunch={() => void handleRelaunchAdmin()}
          />
          <TelegramBar
            status={tg}
            busy={actionLocked}
            onToggle={() => void handleTgToggle()}
          />
          <StrategySelect
            strategies={strategies}
            value={selected}
            disabled={actionLocked || probing || status.running}
            onChange={setSelected}
          />
          <ProbeBar
            busy={probing}
            progress={probeProgress}
            result={probeResult}
            onProbe={() => void handleProbe()}
          />
          <UpdateBar
            info={update}
            busy={actionLocked || probing}
            onCheck={() => void handleCheckUpdates()}
            onApply={() => void handleApplyUpdate()}
          />
          {error ? (
            <p className="rounded-xl border border-danger/30 bg-danger/10 px-3 py-2 text-xs text-danger">
              {error}
            </p>
          ) : null}
        </section>
      </main>
    </div>
  )
}

export default App
