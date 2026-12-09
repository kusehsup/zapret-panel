import {
  CircleAlert,
  CircleCheck,
  CircleDashed,
  Download,
  FlaskConical,
  LoaderCircle,
  Power,
  RefreshCw,
  Route,
  ShieldAlert,
  Square,
} from 'lucide-react'
import type { ReactNode } from 'react'
import { Button, Card, Progress } from '../components/ui'
import { cn } from '../lib/cn'
import { formatAgo, formatUptime, strategyLabel, useNow } from '../lib/format'
import { useApp } from '../store'

export function Home() {
  const elevated = useApp((s) => s.elevated)
  return (
    <div className="flex flex-col gap-4">
      {elevated === false ? <AdminBanner /> : null}
      <HealthAlertBanner />
      <Hero />
      <StatusGrid />
      <FlowsealBanner />
    </div>
  )
}

export function AdminBanner() {
  const relaunch = useApp((s) => s.relaunchAdmin)
  const busy = useApp((s) => s.busy.admin)
  return (
    <Card className="flex flex-wrap items-center gap-3 border-warn/30 bg-warn-bg px-4 py-3">
      <ShieldAlert size={20} className="shrink-0 text-warn" />
      <div className="min-w-[200px] flex-1">
        <div className="font-medium text-warn">Нужны права администратора</div>
        <div className="text-[13px] text-warn/90">
          Без них zapret не может перехватывать трафик. Telegram-прокси работает и так.
        </div>
      </div>
      <Button variant="secondary" loading={busy} onClick={() => void relaunch()}>
        Перезапустить от администратора
      </Button>
    </Card>
  )
}

function HealthAlertBanner() {
  const alert = useApp((s) => s.healthAlert)
  const dismiss = useApp((s) => s.dismissHealthAlert)
  const runProbe = useApp((s) => s.runProbe)
  if (!alert) return null
  return (
    <Card className="flex flex-wrap items-center gap-3 border-bad/30 bg-bad-bg px-4 py-3">
      <CircleAlert size={20} className="shrink-0 text-bad" />
      <div className="min-w-[200px] flex-1 text-[13px] text-bad">{alert}</div>
      <Button variant="ghost" size="sm" onClick={dismiss}>
        Скрыть
      </Button>
      <Button
        variant="secondary"
        size="sm"
        onClick={() => {
          dismiss()
          void runProbe(true)
        }}
      >
        Подобрать заново
      </Button>
    </Card>
  )
}

function Hero() {
  const status = useApp((s) => s.status)
  const progress = useApp((s) => s.probeProgress)
  const strategies = useApp((s) => s.strategies)
  const selected = useApp((s) => s.selected)
  const busy = useApp((s) => s.busy.bypass)
  const elevated = useApp((s) => s.elevated)
  const toggle = useApp((s) => s.toggleBypass)
  const runProbe = useApp((s) => s.runProbe)
  const setPage = useApp((s) => s.setPage)
  const job = useApp((s) => s.job)
  const now = useNow()

  const probing = status.probing
  const running = status.running && !probing
  const current = strategies.find((s) => s.id === (running ? status.strategy : selected))
  const name = current ? strategyLabel(current.name) : null

  let title: string
  let subtitle: ReactNode
  if (probing) {
    title = 'Подбираю стратегию'
    subtitle = progress?.message ?? 'Проверяю, какая стратегия открывает Discord и YouTube'
  } else if (busy) {
    title = running ? 'Останавливаю…' : 'Запускаю…'
    subtitle = name
  } else if (running) {
    title = 'Обход включён'
    subtitle = (
      <>
        {name ?? status.strategy ?? 'стратегия не определена'}
        {status.started_at ? ` · работает ${formatUptime(status.started_at, now)}` : ''}
      </>
    )
  } else {
    title = 'Обход выключен'
    subtitle = name
      ? `Нажми, чтобы включить «${name}»`
      : strategies.length === 0
        ? 'Скачиваю стратегии Flowseal…'
        : 'Стратегия ещё не выбрана — запусти автотест'
  }

  const pct =
    progress && progress.total > 0
      ? ((progress.index + (progress.phase === 'probe' ? 0.6 : 0.2)) / progress.total) * 100
      : 4

  return (
    <Card className="p-5 sm:p-6">
      <div className="flex flex-col items-center gap-5 text-center sm:flex-row sm:text-left">
        <button
          type="button"
          onClick={() => void toggle()}
          disabled={busy || elevated === false}
          aria-label={running || probing ? 'Выключить обход' : 'Включить обход'}
          className={cn(
            'flex h-[104px] w-[104px] shrink-0 items-center justify-center rounded-full border-2 transition-all',
            'disabled:cursor-not-allowed disabled:opacity-60',
            running && 'pulse-ok border-ok/50 bg-ok-bg text-ok hover:brightness-110',
            probing && 'border-accent/40 bg-accent-bg text-accent',
            !running && !probing && 'border-line-strong bg-raised text-muted hover:text-fg',
          )}
        >
          {busy || probing ? (
            <LoaderCircle size={40} className="spin" />
          ) : (
            <Power size={40} strokeWidth={2.2} />
          )}
        </button>

        <div className="min-w-0 flex-1">
          <div className="text-[22px] font-semibold tracking-tight">{title}</div>
          <div className="mt-1 text-[13.5px] break-words text-muted">{subtitle}</div>

          {probing ? (
            <div className="mt-4 space-y-2">
              <Progress value={pct} />
              <div className="flex items-center justify-between gap-2 text-[12.5px] text-faint">
                <span className="tabular">
                  {progress ? `${progress.index + 1} из ${progress.total}` : 'Готовлюсь…'}
                </span>
                <Button
                  variant="ghost"
                  size="sm"
                  icon={<Square size={13} />}
                  onClick={() => void toggle()}
                >
                  Остановить
                </Button>
              </div>
            </div>
          ) : (
            <div className="mt-4 flex flex-wrap justify-center gap-2 sm:justify-start">
              <Button size="sm" icon={<Route size={15} />} onClick={() => setPage('strategies')}>
                Сменить стратегию
              </Button>
              <Button
                size="sm"
                icon={<FlaskConical size={15} />}
                disabled={busy || elevated === false || strategies.length === 0}
                onClick={() => void runProbe(true)}
              >
                Подобрать автоматически
              </Button>
            </div>
          )}
          {job ? (
            <div className="mt-3 flex items-center justify-center gap-2 text-[12.5px] text-accent sm:justify-start">
              <LoaderCircle size={13} className="spin" /> {job}
            </div>
          ) : null}
        </div>
      </div>
    </Card>
  )
}

function StatusCard({
  label,
  state,
  detail,
  onClick,
}: {
  label: string
  state: 'ok' | 'bad' | 'unknown' | 'off'
  detail: string
  onClick?: () => void
}) {
  const icon = {
    ok: <CircleCheck size={17} className="text-ok" />,
    bad: <CircleAlert size={17} className="text-bad" />,
    unknown: <CircleDashed size={17} className="text-faint" />,
    off: <CircleDashed size={17} className="text-faint" />,
  }[state]
  const Tag = onClick ? 'button' : 'div'
  return (
    <Tag
      type={onClick ? 'button' : undefined}
      onClick={onClick}
      className={cn(
        'rounded-card border border-line bg-card px-4 py-3.5 text-left',
        onClick && 'transition-colors hover:bg-hover',
      )}
    >
      <div className="text-[12.5px] text-muted">{label}</div>
      <div
        className={cn(
          'mt-1.5 flex items-center gap-2 font-medium',
          state === 'ok' && 'text-ok',
          state === 'bad' && 'text-bad',
        )}
      >
        {icon}
        <span className="truncate">{detail}</span>
      </div>
    </Tag>
  )
}

function StatusGrid() {
  const health = useApp((s) => s.health)
  const tg = useApp((s) => s.tg)
  const status = useApp((s) => s.status)
  const busy = useApp((s) => s.busy.health)
  const check = useApp((s) => s.checkHealth)
  const setPage = useApp((s) => s.setPage)
  const now = useNow()

  const target = (name: string) => {
    const t = health?.targets.find((x) => x.name.toLowerCase() === name.toLowerCase())
    if (!t) return { state: 'unknown' as const, detail: 'не проверялся' }
    return t.ok
      ? { state: 'ok' as const, detail: 'открывается' }
      : { state: 'bad' as const, detail: 'не открывается' }
  }
  const discord = target('Discord')
  const youtube = target('YouTube')

  return (
    <div className="space-y-2">
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
        <StatusCard label="Discord" {...discord} />
        <StatusCard label="YouTube" {...youtube} />
        <StatusCard
          label="Telegram-прокси"
          state={tg?.running ? 'ok' : 'off'}
          detail={tg?.running ? `${tg.host}:${tg.port}` : tg?.installed ? 'выключен' : 'не установлен'}
          onClick={() => setPage('telegram')}
        />
      </div>
      <div className="flex items-center justify-between gap-2 px-1 text-[12.5px] text-faint">
        <span>
          {health
            ? `Проверено ${formatAgo(health.checked_at, now)}`
            : status.running
              ? 'Доступность ещё не проверялась'
              : 'Включи обход, чтобы проверить доступность'}
        </span>
        <Button
          variant="ghost"
          size="sm"
          loading={busy}
          icon={<RefreshCw size={13} />}
          onClick={() => void check()}
        >
          Проверить
        </Button>
      </div>
    </div>
  )
}

function FlowsealBanner() {
  const info = useApp((s) => s.flowseal)
  const busy = useApp((s) => s.busy.flowseal)
  const job = useApp((s) => s.job)
  const apply = useApp((s) => s.applyFlowseal)
  if (!info?.available) return null
  const installed = info.current !== 'none'
  return (
    <Card className="flex flex-wrap items-center gap-3 border-accent/25 bg-accent-bg px-4 py-3">
      <Download size={20} className="shrink-0 text-accent" />
      <div className="min-w-[200px] flex-1">
        <div className="font-medium text-accent">
          {installed ? `Доступен Flowseal ${info.latest}` : 'Нужно скачать стратегии Flowseal'}
        </div>
        <div className="text-[13px] text-accent/85">
          {installed
            ? `Установлен ${info.current}. Если обход включён, он перезапустится сам.`
            : 'Без них обход не запустится.'}
        </div>
      </div>
      <Button variant="secondary" loading={busy || !!job} onClick={() => void apply()}>
        {installed ? 'Обновить' : 'Скачать'}
      </Button>
    </Card>
  )
}
