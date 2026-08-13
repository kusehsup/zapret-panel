import { FlaskConical } from 'lucide-react'
import type { ProbeProgress, ProbeResult } from '../lib/api'
import { cn } from '../lib/cn'

type Props = {
  busy?: boolean
  progress: ProbeProgress | null
  result: ProbeResult | null
  onProbe: () => void
}

export function ProbeBar({ busy, progress, result, onProbe }: Props) {
  const pct =
    progress && progress.total > 0
      ? Math.round(((progress.index + (progress.phase === 'done' ? 1 : 0.5)) / progress.total) * 100)
      : 0

  return (
    <div className="space-y-2 rounded-2xl border border-line bg-ink-2/50 p-4">
      <div className="flex items-center justify-between gap-3">
        <div className="min-w-0">
          <div className="text-[11px] font-medium uppercase tracking-[0.22em] text-mist/70">
            Автотест стратегий
          </div>
          <div className="mt-1 truncate text-xs text-mist">
            {progress?.message ||
              result?.message ||
              'Прогоняет general*.bat по Discord/YouTube и выбирает лучшую'}
          </div>
        </div>
        <button
          type="button"
          disabled={busy}
          onClick={onProbe}
          className={cn(
            'inline-flex shrink-0 items-center gap-2 rounded-xl border border-line px-3 py-2',
            'text-xs font-semibold text-foam transition hover:border-signal/40 hover:text-signal',
            busy && 'cursor-wait opacity-60',
          )}
        >
          <FlaskConical size={14} />
          {busy ? 'Тест…' : 'Найти'}
        </button>
      </div>

      {busy && progress ? (
        <div className="h-1.5 overflow-hidden rounded-full bg-ink-3">
          <div
            className="h-full rounded-full bg-signal transition-all duration-500"
            style={{ width: `${Math.min(100, Math.max(8, pct))}%` }}
          />
        </div>
      ) : null}

      {result?.best_name ? (
        <div className="font-mono text-[11px] text-signal">best · {result.best_name}</div>
      ) : null}
    </div>
  )
}
