import { useCallback, useEffect, useRef, useState } from 'react'
import type { UnlistenFn } from '@tauri-apps/api/event'
import { AdminBar } from './components/AdminBar'
import { AppUpdateBar, type AppUpdateInfo } from './components/AppUpdateBar'
import { LogConsole } from './components/LogConsole'
import { PowerToggle } from './components/PowerToggle'
import { ProbeBar } from './components/ProbeBar'
import { SettingsPanel } from './components/SettingsPanel'
import { StrategySelect } from './components/StrategySelect'
import { TelegramBar } from './components/TelegramBar'
import { UpdateBar } from './components/UpdateBar'
import { checkAppUpdate, installAppUpdate } from './lib/appUpdate'
import {
  applyUpdate,
  bootstrapOnStart,
  checkUpdates,
  getPreferredStrategy,
  getSettings,
  getStatus,
  isAdmin,
  listStrategies,
  onDepsReady,
  onJob,
  onProbeDone,
  onProbeProgress,
  onWinwsLog,
  relaunchAsAdmin,
  setGameFilter,
  setIpsetFilter,
  setPanelSettings,
  setTgSettings,
  startBypass,
  startProbe,
  stopBypass,
  tgGetStatus,
  tgStart,
  tgStop,
  updateIpsetList,
  type BypassStatus,
  type PanelSettingsPatch,
  type ProbeProgress,
  type ProbeResult,
  type SettingsSnapshot,
  type StrategyInfo,
  type TgSettingsPatch,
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
  const [appUpdate, setAppUpdate] = useState<AppUpdateInfo | null>(null)
  const [appUpdateProgress, setAppUpdateProgress] = useState<string | null>(null)
  const [tg, setTg] = useState<TgStatus | null>(null)
  const [busy, setBusy] = useState(false)
  const [probing, setProbing] = useState(false)
  const [probeProgress, setProbeProgress] = useState<ProbeProgress | null>(null)
  const [probeResult, setProbeResult] = useState<ProbeResult | null>(null)
  const [jobHint, setJobHint] = useState<string | null>(null)
  const [settings, setSettings] = useState<SettingsSnapshot | null>(null)
  const [logs, setLogs] = useState<string[]>([])
  const [error, setError] = useState<string | null>(null)
  const [elevated, setElevated] = useState<boolean | null>(null)
  const [isTauri, setIsTauri] = useState(true)
  const bootstrapped = useRef(false)
  const autoStartAfterProbe = useRef(true)
  const probingRef = useRef(false)
  const autoStartBestRef = useRef(true)

  const refresh = useCallback(async () => {
    try {
      const [nextStatus, nextStrategies, preferred, nextTg, admin, nextSettings] = await Promise.all([
        getStatus(),
        listStrategies(),
        getPreferredStrategy(),
        tgGetStatus(),
        isAdmin(),
        getSettings(),
      ])
      setStatus(nextStatus)
      setStrategies(nextStrategies)
      setTg(nextTg)
      setElevated(admin)
      setSettings(nextSettings)
      autoStartBestRef.current = nextSettings.auto_start_best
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

  const beginProbe = useCallback(async (autoStart: boolean) => {
    autoStartAfterProbe.current = autoStart
    probingRef.current = true
    setProbing(true)
    setProbeProgress(null)
    setError(null)
    try {
      await startProbe()
    } catch (e) {
      probingRef.current = false
      setProbing(false)
      setError(e instanceof Error ? e.message : String(e))
    }
  }, [])

  useEffect(() => {
    void refresh()
  }, [refresh])

  // Keep UI live while background work runs — skip heavy polls during probe.
  useEffect(() => {
    if (!isTauri) return
    const id = window.setInterval(() => {
      if (probingRef.current) return
      void getStatus()
        .then(setStatus)
        .catch(() => undefined)
      void tgGetStatus()
        .then(setTg)
        .catch(() => undefined)
    }, 2000)
    return () => window.clearInterval(id)
  }, [isTauri])

  useEffect(() => {
    if (!isTauri || bootstrapped.current) return
    bootstrapped.current = true
    let cancelled = false

    void (async () => {
      setError(null)
      try {
        const boot = await bootstrapOnStart()
        if (cancelled) return
        setElevated(boot.elevated)
        setTg(boot.tg)
        if (boot.strategy_id) setSelected(boot.strategy_id)
        await refresh()

        // Non-blocking update checks
        void checkUpdates()
          .then((info) => {
            if (!cancelled) setUpdate(info)
          })
          .catch(() => undefined)
        void checkAppUpdate()
          .then((info) => {
            if (!cancelled) setAppUpdate(info)
          })
          .catch(() => undefined)

        if (!boot.elevated) {
          setError(boot.message)
          return
        }

        // Prefer last-good: start immediately, no autotest.
        if (boot.strategy_id) {
          setLogs([])
          setStatus(await startBypass(boot.strategy_id))
          return
        }

        // No known strategy → background probe (UI stays interactive).
        if (boot.needs_probe) {
          await beginProbe(true)
        }
      } catch (e) {
        if (!cancelled) setError(e instanceof Error ? e.message : String(e))
      }
    })()

    return () => {
      cancelled = true
    }
  }, [isTauri, refresh, beginProbe])

  useEffect(() => {
    if (!isTauri) return
    const unsubs: UnlistenFn[] = []
    let alive = true

    void (async () => {
      unsubs.push(
        await onProbeProgress((p) => {
          if (!alive) return
          probingRef.current = true
          setProbing(true)
          setProbeProgress(p)
          setStatus((s) => ({
            ...s,
            running: true,
            strategy: p.strategy_id || s.strategy,
            message: p.message,
          }))
        }),
      )
      unsubs.push(
        await onProbeDone(async (ev) => {
          if (!alive) return
          probingRef.current = false
          setProbing(false)
          setProbeProgress(null)
          if (!ev.ok || !ev.result) {
            setError(ev.error || 'Автотест прерван')
            setStatus(await getStatus().catch(() => fallbackStatus))
            return
          }
          setProbeResult(ev.result)
          if (ev.result.best_id) {
            setSelected(ev.result.best_id)
            if (autoStartAfterProbe.current && autoStartBestRef.current) {
              setLogs([])
              try {
                setStatus(await startBypass(ev.result.best_id))
              } catch (e) {
                setError(e instanceof Error ? e.message : String(e))
              }
            }
          }
          await refresh()
        }),
      )
      unsubs.push(
        await onJob((job) => {
          if (!alive) return
          if (job.kind.endsWith('-error')) {
            setError(job.message)
            setJobHint(null)
          } else if (job.kind.endsWith('-done')) {
            setJobHint(job.message)
            void refresh()
            void checkUpdates()
              .then(setUpdate)
              .catch(() => undefined)
          } else {
            setJobHint(job.message)
          }
        }),
      )
      unsubs.push(
        await onDepsReady(async () => {
          if (!alive) return
          await refresh()
          const admin = await isAdmin().catch(() => false)
          const preferred = await getPreferredStrategy().catch(() => null)
          const list = await listStrategies().catch(() => [])
          if (admin && !preferred && list.length > 0 && !probingRef.current) {
            await beginProbe(true)
          }
        }),
      )
      unsubs.push(
        await onWinwsLog((line) => {
          if (!alive) return
          setLogs((prev) => {
            const next = [...prev, line]
            return next.length > 300 ? next.slice(-300) : next
          })
        }),
      )
    })()

    return () => {
      alive = false
      unsubs.forEach((u) => u())
    }
  }, [isTauri, refresh, beginProbe])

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

  async function handlePanelSettings(patch: PanelSettingsPatch) {
    setError(null)
    try {
      const next = await setPanelSettings(patch)
      setSettings(next)
      autoStartBestRef.current = next.auto_start_best
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e))
    }
  }

  async function handleTgSettings(patch: TgSettingsPatch) {
    setBusy(true)
    setError(null)
    try {
      setSettings(await setTgSettings(patch))
      setTg(await tgGetStatus())
      setJobHint('TG настройки сохранены')
      await refresh()
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e))
    } finally {
      setBusy(false)
    }
  }

  async function handleGameFilter(mode: string) {
    setBusy(true)
    setError(null)
    try {
      const res = await setGameFilter(mode)
      setSettings(res.settings)
      setJobHint(res.message)
      setStatus(await getStatus())
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e))
    } finally {
      setBusy(false)
    }
  }

  async function handleIpsetFilter(mode: string) {
    setBusy(true)
    setError(null)
    try {
      const res = await setIpsetFilter(mode)
      setSettings(res.settings)
      setJobHint(res.message)
      setStatus(await getStatus())
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e))
    } finally {
      setBusy(false)
    }
  }

  async function handleUpdateIpset() {
    setError(null)
    setJobHint('Обновляю IPSet…')
    try {
      await updateIpsetList()
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e))
      setJobHint(null)
    }
  }

  async function handleToggle() {
    if (status.running || probing) {
      setBusy(true)
      setError(null)
      try {
        probingRef.current = false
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
    setError(null)
    setJobHint('Скачиваю Flowseal…')
    try {
      await applyUpdate()
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e))
      setJobHint(null)
    }
  }

  async function handleCheckAppUpdate() {
    setError(null)
    setBusy(true)
    try {
      setAppUpdate(await checkAppUpdate())
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e))
    } finally {
      setBusy(false)
    }
  }

  async function handleInstallAppUpdate() {
    setError(null)
    setBusy(true)
    setAppUpdateProgress('Готовлю обновление…')
    try {
      await installAppUpdate((msg) => setAppUpdateProgress(msg))
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e))
      setAppUpdateProgress(null)
      setBusy(false)
    }
  }

  async function handleProbe() {
    await beginProbe(true)
  }

  async function handleTgToggle() {
    await withBusy(async () => {
      setTg(tg?.running ? await tgStop() : await tgStart())
    })
  }

  async function handleRelaunchAdmin() {
    setError(null)
    try {
      probingRef.current = false
      setProbing(false)
      setBusy(false)
      await stopBypass().catch(() => undefined)
      await relaunchAsAdmin()
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e))
    }
  }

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
            busy={busy && !status.running && !probing}
            onToggle={() => void handleToggle()}
          />
          <p className="mt-5 text-center text-sm text-mist">{status.message}</p>
          {status.pid ? (
            <p className="mt-1 text-center font-mono text-[11px] text-mist/60">pid {status.pid}</p>
          ) : null}
          {jobHint ? (
            <p className="mt-2 text-center font-mono text-[11px] text-signal/80">{jobHint}</p>
          ) : null}
        </section>

        <LogConsole lines={logs} className="mb-4" />

        <section className="mt-auto space-y-3 pb-1">
          <AdminBar
            elevated={elevated}
            highlight={needsAdmin}
            onRelaunch={() => void handleRelaunchAdmin()}
          />
          <TelegramBar status={tg} busy={busy} onToggle={() => void handleTgToggle()} />
          <StrategySelect
            strategies={strategies}
            value={selected}
            disabled={busy || status.running}
            onChange={setSelected}
          />
          <ProbeBar
            busy={probing}
            progress={probeProgress}
            result={probeResult}
            onProbe={() => void handleProbe()}
          />
          <AppUpdateBar
            info={appUpdate}
            busy={busy || probing}
            progress={appUpdateProgress}
            onCheck={() => void handleCheckAppUpdate()}
            onApply={() => void handleInstallAppUpdate()}
          />
          <UpdateBar
            info={update}
            busy={busy || probing}
            onCheck={() => void handleCheckUpdates()}
            onApply={() => void handleApplyUpdate()}
          />
          <SettingsPanel
            settings={settings}
            busy={busy || probing}
            onPanelChange={(patch) => void handlePanelSettings(patch)}
            onTgSave={(patch) => void handleTgSettings(patch)}
            onGameFilter={(mode) => void handleGameFilter(mode)}
            onIpsetFilter={(mode) => void handleIpsetFilter(mode)}
            onUpdateIpset={() => void handleUpdateIpset()}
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
