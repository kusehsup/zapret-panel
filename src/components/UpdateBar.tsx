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
    <div className="flex items-center justify-between gap-3 px-1 py-1">
      <div className="min-w-0">
        <div className="text-[11px] font-medium text-mist">Flowseal</div>
        <div className="mt-0.5 truncate font-mono text-xs text-foam/85">
          {info
            ? available
              ? `${info.current} → ${info.latest}`
              : info.current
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
            busy && 'animate-spin',
          )}
          aria-label="Проверить обновления Flowseal"
        >
          <RefreshCw size={14} />
        </button>
        {available ? (
          <button
            type="button"
            disabled={busy}
            onClick={onApply}
            className="rounded-lg bg-signal px-2.5 py-1.5 text-xs font-semibold text-ink disabled:opacity-50"
          >
            {info?.current === 'none' ? 'Установить' : 'Обновить'}
          </button>
        ) : null}
      </div>
    </div>
  )
}
