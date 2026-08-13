import { Download, RefreshCw } from 'lucide-react'
import { cn } from '../lib/cn'

export type AppUpdateInfo = {
  current: string
  latest: string | null
  available: boolean
  notes: string | null
}

type Props = {
  info: AppUpdateInfo | null
  busy?: boolean
  progress?: string | null
  onCheck: () => void
  onApply: () => void
}

export function AppUpdateBar({ info, busy, progress, onCheck, onApply }: Props) {
  const available = Boolean(info?.available)

  return (
    <div className="flex items-center justify-between gap-3 px-1 py-1">
      <div className="min-w-0">
        <div className="text-[11px] font-medium text-mist">Панель</div>
        <div className="mt-0.5 truncate font-mono text-xs text-foam/85">
          {progress
            ? progress
            : info
              ? available
                ? `${info.current} → ${info.latest}`
                : `v${info.current}`
              : '—'}
        </div>
      </div>
      <div className="flex shrink-0 items-center gap-1.5">
        <button
          type="button"
          disabled={busy}
          onClick={onCheck}
          className={cn(
            'inline-flex h-8 w-8 items-center justify-center rounded-lg text-mist transition hover:bg-ink-3 hover:text-foam',
            busy && !available && 'animate-spin',
          )}
          aria-label="Проверить обновление панели"
        >
          <RefreshCw size={14} />
        </button>
        {available ? (
          <button
            type="button"
            disabled={busy}
            onClick={onApply}
            className="inline-flex items-center gap-1 rounded-lg bg-signal px-2.5 py-1.5 text-xs font-semibold text-ink disabled:opacity-50"
          >
            <Download size={13} />
            Обновить
          </button>
        ) : null}
      </div>
    </div>
  )
}
