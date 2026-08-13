import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

export type BypassStatus = {
  running: boolean
  strategy: string | null
  pid: number | null
  message: string
}

export type StrategyInfo = {
  id: string
  name: string
  path: string
}

export type UpdateInfo = {
  current: string
  latest: string | null
  available: boolean
  notes: string | null
}

export type ProbeTargetResult = {
  name: string
  ok: boolean
  detail: string
}

export type ProbeStrategyResult = {
  id: string
  name: string
  score: number
  targets: ProbeTargetResult[]
}

export type ProbeProgress = {
  index: number
  total: number
  strategy_id: string
  strategy_name: string
  phase: string
  message: string
}

export type ProbeResult = {
  best_id: string | null
  best_name: string | null
  results: ProbeStrategyResult[]
  message: string
  tested_at?: string | null
}

export type ProbeDoneEvent = {
  ok: boolean
  result: ProbeResult | null
  error: string | null
}

export type JobEvent = {
  kind: string
  message: string
}

export type TgStatus = {
  installed: boolean
  running: boolean
  host: string
  port: number
  secret: string
  version: string
  message: string
}

export type BootstrapResult = {
  elevated: boolean
  has_strategies: boolean
  needs_probe: boolean
  needs_deps: boolean
  strategy_id: string | null
  tg: TgStatus
  message: string
}

export type SettingsSnapshot = {
  auto_probe_on_start: boolean
  auto_start_best: boolean
  stop_bypass_on_exit: boolean
  stop_tg_on_exit: boolean
  minimize_to_tray: boolean
  tg_auto_start: boolean
  windows_autostart: boolean
  watchdog_enabled: boolean
  health_check_minutes: number
  tg_host: string
  tg_port: number
  tg_secret: string
  tg_fake_tls_domain: string
  tg_no_cfproxy: boolean
  tg_buf_kb: number
  tg_pool_size: number
  game_filter: string
  ipset_filter: string
  bypass_running: boolean
  tg_running: boolean
}

export type PanelSettingsPatch = {
  auto_probe_on_start?: boolean
  auto_start_best?: boolean
  stop_bypass_on_exit?: boolean
  stop_tg_on_exit?: boolean
  minimize_to_tray?: boolean
  tg_auto_start?: boolean
  windows_autostart?: boolean
  watchdog_enabled?: boolean
  health_check_minutes?: number
}

export type TgSettingsPatch = {
  host?: string
  port?: number
  secret?: string
  auto_start?: boolean
  fake_tls_domain?: string
  no_cfproxy?: boolean
  buf_kb?: number
  pool_size?: number
}

export type SettingActionResult = {
  settings: SettingsSnapshot
  message: string
}

export async function getLastProbe(): Promise<ProbeResult | null> {
  return invoke('get_last_probe')
}

export async function getStatus(): Promise<BypassStatus> {
  return invoke('get_status')
}

export async function listStrategies(): Promise<StrategyInfo[]> {
  return invoke('list_strategies')
}

export async function getPreferredStrategy(): Promise<string | null> {
  return invoke('get_preferred_strategy')
}

export async function startBypass(strategyId: string): Promise<BypassStatus> {
  return invoke('start_bypass', { strategyId })
}

export async function stopBypass(): Promise<BypassStatus> {
  return invoke('stop_bypass')
}

export async function checkUpdates(): Promise<UpdateInfo> {
  return invoke('check_updates')
}

export async function applyUpdate(): Promise<void> {
  return invoke('apply_update')
}

export async function startProbe(): Promise<void> {
  return invoke('start_probe')
}

export async function isAdmin(): Promise<boolean> {
  return invoke('is_admin')
}

export async function relaunchAsAdmin(): Promise<void> {
  return invoke('relaunch_as_admin')
}

export async function tgGetStatus(): Promise<TgStatus> {
  return invoke('tg_get_status')
}

export async function tgStart(): Promise<TgStatus> {
  return invoke('tg_start')
}

export async function tgStop(): Promise<TgStatus> {
  return invoke('tg_stop')
}

export async function tgEnsure(): Promise<void> {
  return invoke('tg_ensure')
}

export async function bootstrapOnStart(): Promise<BootstrapResult> {
  return invoke('bootstrap_on_start')
}

export async function getSettings(): Promise<SettingsSnapshot> {
  return invoke('get_settings')
}

export async function setPanelSettings(patch: PanelSettingsPatch): Promise<SettingsSnapshot> {
  return invoke('set_panel_settings', { patch })
}

export async function setTgSettings(patch: TgSettingsPatch): Promise<SettingsSnapshot> {
  return invoke('set_tg_settings', { patch })
}

export async function setGameFilter(mode: string): Promise<SettingActionResult> {
  return invoke('set_game_filter', { mode })
}

export async function setIpsetFilter(mode: string): Promise<SettingActionResult> {
  return invoke('set_ipset_filter', { mode })
}

export async function updateIpsetList(): Promise<void> {
  return invoke('update_ipset_list')
}

export function onProbeProgress(handler: (p: ProbeProgress) => void): Promise<UnlistenFn> {
  return listen<ProbeProgress>('probe-progress', (event) => handler(event.payload))
}

export function onProbeDone(handler: (e: ProbeDoneEvent) => void): Promise<UnlistenFn> {
  return listen<ProbeDoneEvent>('probe-done', (event) => handler(event.payload))
}

export function onJob(handler: (e: JobEvent) => void): Promise<UnlistenFn> {
  return listen<JobEvent>('job', (event) => handler(event.payload))
}

export function onDepsReady(handler: () => void): Promise<UnlistenFn> {
  return listen('deps-ready', () => handler())
}

export function onWinwsLog(handler: (line: string) => void): Promise<UnlistenFn> {
  return listen<string>('winws-log', (event) => handler(event.payload))
}

export type HealthAlert = {
  ok: boolean
  message: string
  targets: ProbeTargetResult[]
}

export function onHealthAlert(handler: (a: HealthAlert) => void): Promise<UnlistenFn> {
  return listen<HealthAlert>('health-alert', (event) => handler(event.payload))
}
