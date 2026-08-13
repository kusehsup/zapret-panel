import { RefreshCw } from 'lucide-react'
import type { UpdateInfo } from '../lib/api'
import { cn } from '../lib/cn'

type Props = {
  info: UpdateInfo | null
  busy?: boolean
  onCheck: () => void
  onApply: () => void
}

export function UpdateBar({ info, busy, onCheck, onApply }: Props) {
  const available = Boolean(info?.available)

  return (
    <div className="flex items-center justify-between gap-3 rounded-2xl border border-line bg-ink-2/50 px-4 py-3">
      <div className="min-w-0">
        <div className="text-[11px] font-medium uppercase tracking-[0.22em] text-mist/70">
          Flowseal update
        </div>
        <div className="mt-1 truncate font-mono text-xs text-mist">
          {info
            ? available
              ? `${info.current} → ${info.latest}`
              : `актуально · ${info.current}`
            : 'проверка ещё не запускалась'}
        </div>
      </div>
      <div className="flex shrink-0 items-center gap-2">
        <button
          type="button"
          disabled={busy}
          onClick={onCheck}
          className={cn(
            'inline-flex h-9 w-9 items-center justify-center rounded-xl border border-line',
            'text-mist transition hover:border-mist/40 hover:text-foam',
            busy && 'animate-spin cursor-wait',
          )}
          aria-label="Проверить обновления"
        >
          <RefreshCw size={16} />
        </button>
        {available && (
          <button
            type="button"
            disabled={busy}
            onClick={onApply}
            className="rounded-xl bg-signal px-3 py-2 text-xs font-semibold text-ink transition hover:brightness-110 disabled:opacity-50"
          >
            {info?.current === 'none' ? 'Установить' : 'Обновить'}
          </button>
        )}
      </div>
    </div>
  )
}
