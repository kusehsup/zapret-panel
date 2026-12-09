import { Check, FlaskConical, LoaderCircle, Minus, Play, Square, X } from 'lucide-react'
import { Badge, Button, Card, PageHeader, Progress } from '../components/ui'
import type { ProbeStrategyResult } from '../lib/api'
import { cn } from '../lib/cn'
import { formatWhen, strategyLabel } from '../lib/format'
import { useApp } from '../store'
import { AdminBanner } from './Home'

function Mark({ label, ok }: { label: string; ok: boolean | null }) {
  return (
    <span
      className={cn(
        'inline-flex items-center gap-1 text-[12.5px]',
        ok === true && 'text-ok',
        ok === false && 'text-bad',
        ok === null && 'text-faint',
      )}
    >
      {ok === true ? <Check size={13} /> : ok === false ? <X size={13} /> : <Minus size={13} />}
      {label}
    </span>
  )
}

function targetOk(r: ProbeStrategyResult | undefined, name: string): boolean | null {
  const t = r?.targets.find((x) => x.name.toLowerCase() === name.toLowerCase())
  return t ? t.ok : null
}

export function Strategies() {
  const strategies = useApp((s) => s.strategies)
  const status = useApp((s) => s.status)
  const selected = useApp((s) => s.selected)
  const result = useApp((s) => s.probeResult)
  const progress = useApp((s) => s.probeProgress)
  const busy = useApp((s) => s.busy.bypass)
  const elevated = useApp((s) => s.elevated)
  const select = useApp((s) => s.select)
  const start = useApp((s) => s.startStrategy)
  const stop = useApp((s) => s.stopBypass)
  const runProbe = useApp((s) => s.runProbe)

  const probing = status.probing
  const when = formatWhen(result?.tested_at)
  const byId = new Map((result?.results ?? []).map((r) => [r.id, r]))
  const canRun = elevated !== false && !busy

  return (
    <div className="flex flex-col gap-4">
      <PageHeader
        title="Стратегии"
        subtitle={
          when
            ? `Последний автотест: ${when}${result?.best_name ? ` · лучшая — ${strategyLabel(result.best_name)}` : ''}`
            : 'Автотест по очереди пробует стратегии и оставляет ту, с которой открываются Discord и YouTube.'
        }
        actions={
          probing ? (
            <Button icon={<Square size={14} />} onClick={() => void stop()}>
              Остановить автотест
            </Button>
          ) : (
            <Button
              variant="primary"
              icon={<FlaskConical size={15} />}
              disabled={!canRun || strategies.length === 0}
              onClick={() => void runProbe(true)}
            >
              Запустить автотест
            </Button>
          )
        }
      />

      {elevated === false ? <AdminBanner /> : null}

      {probing ? (
        <Card className="space-y-2.5 px-4 py-3.5">
          <div className="flex items-center gap-2 text-[13px]">
            <LoaderCircle size={14} className="spin text-accent" />
            <span className="min-w-0 flex-1 truncate">{progress?.message ?? 'Готовлюсь…'}</span>
            {progress ? (
              <span className="tabular text-faint">
                {progress.index + 1}/{progress.total}
              </span>
            ) : null}
          </div>
          <Progress
            value={progress ? ((progress.index + 0.5) / Math.max(1, progress.total)) * 100 : 3}
          />
        </Card>
      ) : null}

      {strategies.length === 0 ? (
        <Card className="px-5 py-8 text-center text-[13.5px] text-muted">
          Стратегий пока нет. Панель скачает сборку Flowseal автоматически — или нажми
          «Скачать» в разделе «Настройки → Обновления».
        </Card>
      ) : (
        <Card className="overflow-hidden">
          {strategies.map((s) => {
            const r = byId.get(s.id)
            const active = status.running && !probing && status.strategy === s.id
            const testing = probing && progress?.strategy_id === s.id
            const isBest = result?.best_id === s.id
            const launchError = r?.targets.find((t) => t.name === 'launch')
            return (
              <div
                key={s.id}
                onClick={() => select(s.id)}
                className={cn(
                  'flex cursor-default items-center gap-3 border-t border-line px-4 py-3 first:border-t-0',
                  selected === s.id ? 'bg-hover' : 'hover:bg-hover/60',
                )}
              >
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="truncate font-medium">{strategyLabel(s.name)}</span>
                    {active ? <Badge tone="ok">Работает</Badge> : null}
                    {testing ? <Badge tone="accent">Проверяется</Badge> : null}
                    {isBest && !active ? <Badge tone="accent">Лучшая</Badge> : null}
                  </div>
                  <div className="mt-1 flex flex-wrap items-center gap-3">
                    {launchError ? (
                      <span className="truncate text-[12.5px] text-bad" title={launchError.detail}>
                        не запустилась
                      </span>
                    ) : r ? (
                      <>
                        <Mark label="Discord" ok={targetOk(r, 'Discord')} />
                        <Mark label="YouTube" ok={targetOk(r, 'YouTube')} />
                      </>
                    ) : (
                      <span className="text-[12.5px] text-faint">не проверялась</span>
                    )}
                  </div>
                </div>
                {active ? (
                  <Button size="sm" onClick={() => void stop()} disabled={busy}>
                    Выключить
                  </Button>
                ) : (
                  <Button
                    size="sm"
                    icon={<Play size={13} />}
                    disabled={!canRun || probing}
                    onClick={(e) => {
                      e.stopPropagation()
                      void start(s.id)
                    }}
                  >
                    Запустить
                  </Button>
                )}
              </div>
            )
          })}
        </Card>
      )}
    </div>
  )
}
