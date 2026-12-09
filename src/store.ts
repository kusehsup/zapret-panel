import { create } from 'zustand'
import type { UnlistenFn } from '@tauri-apps/api/event'
import * as api from './lib/api'
import { checkAppUpdate, installAppUpdate, type AppUpdateInfo } from './lib/appUpdate'

export type Page = 'home' | 'strategies' | 'telegram' | 'log' | 'settings'

export type Toast = { id: number; kind: 'error' | 'ok' | 'info'; text: string }

export type LogLine = { id: number; at: number; text: string }

type BusyKey =
  | 'bypass'
  | 'tg'
  | 'tgSettings'
  | 'filter'
  | 'flowseal'
  | 'app'
  | 'health'
  | 'admin'

const MAX_LOGS = 1500

const idleStatus: api.BypassStatus = {
  running: false,
  strategy: null,
  pid: null,
  message: 'Готов к запуску',
  started_at: null,
  probing: false,
}

type State = {
  booted: boolean
  isTauri: boolean
  elevated: boolean | null
  page: Page
  status: api.BypassStatus
  strategies: api.StrategyInfo[]
  selected: string
  tg: api.TgStatus | null
  settings: api.SettingsSnapshot | null
  probeProgress: api.ProbeProgress | null
  probeResult: api.ProbeResult | null
  health: api.HealthSnapshot | null
  healthAlert: string | null
  flowseal: api.UpdateInfo | null
  appUpdate: AppUpdateInfo | null
  appUpdateProgress: string | null
  appUpdateDialog: boolean
  job: string | null
  busy: Partial<Record<BusyKey, boolean>>
  toasts: Toast[]
  logs: LogLine[]
}

type Actions = {
  init: () => Promise<void>
  setPage: (p: Page) => void
  select: (id: string) => void
  refresh: () => Promise<void>
  toggleBypass: () => Promise<void>
  startStrategy: (id: string) => Promise<void>
  stopBypass: () => Promise<void>
  runProbe: (autoStart?: boolean) => Promise<void>
  toggleTg: () => Promise<void>
  saveTgSettings: (patch: api.TgSettingsPatch) => Promise<boolean>
  setPanel: (patch: api.PanelSettingsPatch) => Promise<void>
  setGameFilter: (mode: string) => Promise<void>
  setIpsetFilter: (mode: string) => Promise<void>
  updateIpset: () => Promise<void>
  checkFlowseal: (manual?: boolean) => Promise<void>
  applyFlowseal: () => Promise<void>
  checkApp: (manual?: boolean) => Promise<void>
  installApp: () => Promise<void>
  closeAppDialog: () => void
  relaunchAdmin: () => Promise<void>
  checkHealth: () => Promise<void>
  openTgLink: () => Promise<void>
  copy: (text: string, what: string) => Promise<void>
  toast: (kind: Toast['kind'], text: string) => void
  dismissToast: (id: number) => void
  dismissHealthAlert: () => void
  clearLogs: () => void
}

let toastSeq = 0
let logSeq = 0
let autoStartAfterProbe = true
let unlisten: UnlistenFn[] = []

export const useApp = create<State & Actions>()((set, get) => {
  const setBusy = (key: BusyKey, value: boolean) =>
    set((s) => ({ busy: { ...s.busy, [key]: value } }))

  /** Выполнить действие с флагом занятости и показом ошибки. */
  async function run<T>(key: BusyKey, action: () => Promise<T>): Promise<T | undefined> {
    setBusy(key, true)
    try {
      return await action()
    } catch (e) {
      get().toast('error', api.errorText(e))
      return undefined
    } finally {
      setBusy(key, false)
    }
  }

  function pushLog(text: string) {
    set((s) => {
      const next = [...s.logs, { id: ++logSeq, at: Date.now(), text }]
      return { logs: next.length > MAX_LOGS ? next.slice(-MAX_LOGS) : next }
    })
  }

  function pickSelected(list: api.StrategyInfo[], preferred: string | null) {
    const { selected, status } = get()
    const has = (id: string | null | undefined) => !!id && list.some((s) => s.id === id)
    if (has(status.strategy) && status.running) return status.strategy as string
    if (has(selected)) return selected
    if (has(preferred)) return preferred as string
    if (has(status.strategy)) return status.strategy as string
    return list[0]?.id ?? ''
  }

  async function subscribe() {
    unlisten.forEach((u) => u())
    unlisten = await Promise.all([
      api.onBypassStatus((status) => set({ status })),
      api.onTgStatus((tg) => set({ tg })),
      api.onHealth((health) => set({ health })),
      api.onWinwsLog((line) => pushLog(line)),
      api.onProbeProgress((p) => set({ probeProgress: p })),
      api.onProbeDone(async (ev) => {
        set({ probeProgress: null })
        if (!ev.ok || !ev.result) {
          get().toast('error', ev.error || 'Автотест прерван')
          return
        }
        set({ probeResult: ev.result })
        if (ev.result.aborted) {
          get().toast('info', 'Автотест остановлен')
          return
        }
        const best = ev.result.best_id
        if (!best) {
          get().toast('error', ev.result.message)
          return
        }
        set({ selected: best })
        const autoStart = autoStartAfterProbe && (get().settings?.auto_start_best ?? true)
        if (autoStart) {
          await get().startStrategy(best)
        } else {
          get().toast('ok', ev.result.message)
        }
      }),
      api.onJob((job) => {
        if (job.kind.endsWith('-error')) {
          set({ job: null })
          get().toast('error', job.message)
        } else if (job.kind.endsWith('-done')) {
          set({ job: null })
          get().toast('ok', job.message)
          void get().refresh()
          if (job.kind === 'update-done') void get().checkFlowseal()
        } else if (job.kind !== 'tg') {
          set({ job: job.message })
        } else {
          void get().refresh()
        }
      }),
      api.onDepsReady(async () => {
        await get().refresh()
        const { elevated, strategies, settings, status } = get()
        const preferred = await api.getPreferredStrategy().catch(() => null)
        if (
          elevated &&
          !preferred &&
          strategies.length > 0 &&
          !status.probing &&
          (settings?.auto_probe_on_start ?? true)
        ) {
          await get().runProbe(true)
        }
      }),
      api.onHealthAlert((alert) => {
        if (!alert.ok) set({ healthAlert: alert.message })
      }),
    ])
  }

  return {
    booted: false,
    isTauri: true,
    elevated: null,
    page: 'home',
    status: idleStatus,
    strategies: [],
    selected: '',
    tg: null,
    settings: null,
    probeProgress: null,
    probeResult: null,
    health: null,
    healthAlert: null,
    flowseal: null,
    appUpdate: null,
    appUpdateProgress: null,
    appUpdateDialog: false,
    job: null,
    busy: {},
    toasts: [],
    logs: [],

    async init() {
      if (get().booted) return
      set({ booted: true })
      let boot: api.BootstrapResult
      try {
        await subscribe()
        boot = await api.bootstrapOnStart()
        set({ elevated: boot.elevated, tg: boot.tg })
        if (boot.strategy_id) set({ selected: boot.strategy_id })
        await get().refresh()
      } catch (e) {
        set({ isTauri: false, elevated: false })
        console.error(e)
        return
      } finally {
        void api.frontendReady().catch(() => undefined)
      }

      void get().checkFlowseal()
      void get().checkApp()
      void import('@tauri-apps/plugin-notification')
        .then(async ({ isPermissionGranted, requestPermission }) => {
          if (!(await isPermissionGranted())) await requestPermission()
        })
        .catch(() => undefined)

      if (!boot.elevated) return
      if (boot.strategy_id) {
        await get().startStrategy(boot.strategy_id)
      } else if (boot.needs_probe) {
        await get().runProbe(true)
      }
    },

    setPage: (page) => set({ page }),
    select: (selected) => set({ selected }),

    async refresh() {
      const [status, strategies, preferred, tg, elevated, settings, lastProbe, health] =
        await Promise.all([
          api.getStatus(),
          api.listStrategies(),
          api.getPreferredStrategy(),
          api.tgGetStatus(),
          api.isAdmin(),
          api.getSettings(),
          api.getLastProbe(),
          api.getHealth(),
        ])
      set({ status, strategies, tg, elevated, settings })
      if (lastProbe) set({ probeResult: lastProbe })
      if (health) set({ health })
      set({ selected: pickSelected(strategies, preferred) })
    },

    async toggleBypass() {
      const { status } = get()
      if (status.running || status.probing) return get().stopBypass()
      const id = get().selected
      if (!id) {
        get().toast('info', 'Сначала выбери стратегию или запусти автотест')
        set({ page: 'strategies' })
        return
      }
      return get().startStrategy(id)
    },

    async startStrategy(id) {
      set({ selected: id })
      await run('bypass', async () => {
        const status = await api.startBypass(id)
        set({ status })
      })
    },

    async stopBypass() {
      await run('bypass', async () => {
        set({ status: await api.stopBypass(), probeProgress: null })
      })
    },

    async runProbe(autoStart = true) {
      autoStartAfterProbe = autoStart
      set({ probeProgress: null })
      await run('bypass', () => api.startProbe())
    },

    async toggleTg() {
      await run('tg', async () => {
        set({ tg: get().tg?.running ? await api.tgStop() : await api.tgStart() })
      })
    },

    async saveTgSettings(patch) {
      const res = await run('tgSettings', async () => {
        set({ settings: await api.setTgSettings(patch), tg: await api.tgGetStatus() })
        get().toast('ok', 'Настройки Telegram сохранены')
        return true
      })
      return res === true
    },

    async setPanel(patch) {
      const prev = get().settings
      // Оптимистично — переключатель реагирует сразу.
      if (prev) set({ settings: { ...prev, ...patch } as api.SettingsSnapshot })
      try {
        set({ settings: await api.setPanelSettings(patch) })
      } catch (e) {
        set({ settings: prev })
        get().toast('error', api.errorText(e))
      }
    },

    async setGameFilter(mode) {
      await run('filter', async () => {
        const res = await api.setGameFilter(mode)
        set({ settings: res.settings })
        get().toast('ok', res.message)
      })
    },

    async setIpsetFilter(mode) {
      await run('filter', async () => {
        const res = await api.setIpsetFilter(mode)
        set({ settings: res.settings })
        get().toast('ok', res.message)
      })
    },

    async updateIpset() {
      await run('filter', () => api.updateIpsetList())
    },

    async checkFlowseal(manual = false) {
      try {
        set({ flowseal: await api.checkUpdates() })
        if (manual && !get().flowseal?.available) get().toast('ok', 'Flowseal актуален')
      } catch (e) {
        if (manual) get().toast('error', api.errorText(e))
      }
    },

    async applyFlowseal() {
      await run('flowseal', () => api.applyUpdate())
    },

    async checkApp(manual = false) {
      const info = await checkAppUpdate()
      set({ appUpdate: info })
      if (info.available && !manual) set({ appUpdateDialog: true })
      if (manual) {
        if (info.available) set({ appUpdateDialog: true })
        else if (info.latest) get().toast('ok', 'Установлена последняя версия')
        else get().toast('error', 'Не удалось проверить обновления панели')
      }
    },

    async installApp() {
      set({ appUpdateProgress: 'Готовлю обновление…' })
      await run('app', () => installAppUpdate((msg) => set({ appUpdateProgress: msg })))
      set({ appUpdateProgress: null })
    },

    closeAppDialog: () => set({ appUpdateDialog: false }),

    async relaunchAdmin() {
      await run('admin', () => api.relaunchAsAdmin())
    },

    async checkHealth() {
      await run('health', async () => set({ health: await api.checkHealthNow() }))
    },

    async openTgLink() {
      await run('tg', () => api.openTgLink())
    },

    async copy(text, what) {
      try {
        await navigator.clipboard.writeText(text)
        get().toast('ok', `${what} скопирован`)
      } catch {
        get().toast('error', 'Не удалось скопировать')
      }
    },

    toast(kind, text) {
      const id = ++toastSeq
      set((s) => ({ toasts: [...s.toasts.filter((t) => t.text !== text), { id, kind, text }] }))
      window.setTimeout(() => get().dismissToast(id), kind === 'error' ? 7000 : 3500)
    },

    dismissToast: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),
    dismissHealthAlert: () => set({ healthAlert: null }),
    clearLogs: () => set({ logs: [] }),
  }
})
