import { check } from '@tauri-apps/plugin-updater'
import { relaunch } from '@tauri-apps/plugin-process'
import { invoke } from '@tauri-apps/api/core'

export type AppUpdateInfo = {
  current: string
  latest: string | null
  available: boolean
  notes: string | null
}

export async function getAppVersion(): Promise<string> {
  return invoke('get_app_version')
}

export async function checkAppUpdate(): Promise<AppUpdateInfo> {
  const current = await getAppVersion()
  try {
    const update = await check()
    if (!update) {
      return {
        current,
        latest: current,
        available: false,
        notes: null,
      }
    }
    return {
      current,
      latest: update.version,
      available: true,
      notes: update.body ?? null,
    }
  } catch (e) {
    // Dev builds / missing latest.json — not a hard failure.
    const msg = e instanceof Error ? e.message : String(e)
    return {
      current,
      latest: null,
      available: false,
      notes: msg.includes('Could not fetch') || msg.includes('404')
        ? 'Релиз ещё не опубликован'
        : msg,
    }
  }
}

export async function installAppUpdate(
  onProgress?: (msg: string) => void,
): Promise<void> {
  const update = await check()
  if (!update) {
    throw new Error('Обновление не найдено')
  }

  let downloaded = 0
  let total = 0
  await update.downloadAndInstall((event) => {
    switch (event.event) {
      case 'Started':
        total = event.data.contentLength ?? 0
        onProgress?.('Скачиваю обновление…')
        break
      case 'Progress':
        downloaded += event.data.chunkLength
        if (total > 0) {
          const pct = Math.min(99, Math.round((downloaded / total) * 100))
          onProgress?.(`Скачиваю… ${pct}%`)
        }
        break
      case 'Finished':
        onProgress?.('Устанавливаю…')
        break
    }
  })

  onProgress?.('Перезапуск…')
  await relaunch()
}
