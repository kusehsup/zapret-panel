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
  probed: boolean
  started: boolean
  needs_probe: boolean
  strategy_id: string | null
  probe: ProbeResult | null
  tg: TgStatus
  message: string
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

export async function applyUpdate(): Promise<UpdateInfo> {
  return invoke('apply_update')
}

export async function probeStrategies(): Promise<ProbeResult> {
  return invoke('probe_strategies')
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

export async function tgEnsure(): Promise<TgStatus> {
  return invoke('tg_ensure')
}

export async function bootstrapOnStart(): Promise<BootstrapResult> {
  return invoke('bootstrap_on_start')
}

export function onProbeProgress(handler: (p: ProbeProgress) => void): Promise<UnlistenFn> {
  return listen<ProbeProgress>('probe-progress', (event) => handler(event.payload))
}

export function onWinwsLog(handler: (line: string) => void): Promise<UnlistenFn> {
  return listen<string>('winws-log', (event) => handler(event.payload))
}
