import { FlaskConical } from 'lucide-react'
import type { ProbeProgress, ProbeResult } from '../lib/api'
import { cn } from '../lib/cn'

type Props = {
  busy?: boolean
  progress: ProbeProgress | null
  result: ProbeResult | null
  onProbe: () => void
}

function formatWhen(testedAt: string | null | undefined): string | null {
  if (!testedAt) return null
  const secs = Number(testedAt)
  if (!Number.isFinite(secs) || secs <= 0) return null
  const d = new Date(secs * 1000)
  return d.toLocaleString('ru-RU', {
    day: 'numeric',
    month: 'short',
    hour: '2-digit',
    minute: '2-digit',
  })
}

function targetOk(result: ProbeResult['results'][number], name: string): boolean | null {
  const t = result.targets.find((x) => x.name.toLowerCase() === name.toLowerCase())
  if (!t) return null
  return t.ok
}

function Mark({ ok }: { ok: boolean | null }) {
  if (ok === null) return <span className="text-mist/35">·</span>
  return (
    <span className={ok ? 'text-signal' : 'text-danger'}>{ok ? 'ок' : 'нет'}</span>
  )
}

export function ProbeBar({ busy, progress, result, onProbe }: Props) {
  const pct =
    progress && progress.total > 0
      ? Math.round(((progress.index + (progress.phase === 'done' ? 1 : 0.5)) / progress.total) * 100)
      : 0
  const when = formatWhen(result?.tested_at)
  const rows = result?.results ?? []

  return (
    <div className="surface space-y-2.5 p-3">
      <div className="flex items-center justify-between gap-3">
        <div className="min-w-0">
          <div className="text-sm font-medium text-foam">Проверка доступа</div>
          <div className="mt-0.5 truncate text-[11px] text-mist">
            {progress?.message ||
              (when ? `Последняя проверка · ${when}` : 'Проверит Discord и YouTube')}
          </div>
        </div>
        <button
          type="button"
          disabled={busy}
          onClick={onProbe}
          className={cn(
            'inline-flex shrink-0 items-center gap-1.5 rounded-lg bg-ink-3 px-2.5 py-1.5',
            'text-xs font-semibold text-foam transition hover:bg-ink-3/80',
            busy && 'cursor-wait opacity-60',
          )}
        >
          <FlaskConical size={13} />
          {busy ? 'Проверка…' : rows.length ? 'Ещё раз' : 'Проверить'}
        </button>
      </div>

      {busy && progress ? (
        <div className="h-1 overflow-hidden rounded-full bg-ink-3">
          <div
            className="h-full rounded-full bg-signal transition-all duration-500"
            style={{ width: `${Math.min(100, Math.max(8, pct))}%` }}
          />
        </div>
      ) : null}

      {rows.length > 0 ? (
        <div className="max-h-36 space-y-1 overflow-y-auto panel-scroll">
          {rows
            .slice()
            .sort((a, b) => b.score - a.score)
            .map((row) => {
              const isBest = result?.best_id === row.id
              return (
                <div
                  key={row.id}
                  className={cn(
                    'flex items-center justify-between gap-2 rounded-lg px-2 py-1.5 text-[11px]',
                    isBest ? 'bg-signal/10' : 'bg-ink/40',
                  )}
                >
                  <div className="min-w-0 truncate text-foam/90">
                    {row.name}
                    {isBest ? <span className="ml-1.5 text-signal">лучший</span> : null}
                  </div>
                  <div className="shrink-0 font-mono text-mist/80">
                    Discord <Mark ok={targetOk(row, 'Discord')} />
                    <span className="mx-1.5 text-mist/25">·</span>
                    YouTube <Mark ok={targetOk(row, 'YouTube')} />
                  </div>
                </div>
              )
            })}
        </div>
      ) : null}

      {result?.message && !busy ? (
        <div className="text-[11px] text-mist/80">{result.message}</div>
      ) : null}
    </div>
  )
}
