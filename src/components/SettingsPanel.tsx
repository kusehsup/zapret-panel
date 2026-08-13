import { ChevronDown, Settings2 } from 'lucide-react'
import { useEffect, useState, type ReactNode } from 'react'
import type { SettingsSnapshot, TgSettingsPatch } from '../lib/api'
import { cn } from '../lib/cn'

type Props = {
  settings: SettingsSnapshot | null
  busy?: boolean
  onPanelChange: (patch: {
    auto_probe_on_start?: boolean
    auto_start_best?: boolean
    stop_bypass_on_exit?: boolean
    stop_tg_on_exit?: boolean
    tg_auto_start?: boolean
  }) => void
  onTgSave: (patch: TgSettingsPatch) => void
  onGameFilter: (mode: string) => void
  onIpsetFilter: (mode: string) => void
  onUpdateIpset: () => void
}

function ToggleRow({
  label,
  hint,
  checked,
  disabled,
  onChange,
}: {
  label: string
  hint?: string
  checked: boolean
  disabled?: boolean
  onChange: (v: boolean) => void
}) {
  return (
    <label className="flex cursor-pointer items-start justify-between gap-3 py-1.5">
      <div className="min-w-0">
        <div className="text-xs text-foam">{label}</div>
        {hint ? <div className="mt-0.5 text-[11px] text-mist/60">{hint}</div> : null}
      </div>
      <input
        type="checkbox"
        className="mt-0.5 h-4 w-4 accent-[var(--signal)]"
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
      />
    </label>
  )
}

function Field({
  label,
  children,
}: {
  label: string
  children: ReactNode
}) {
  return (
    <label className="block space-y-1">
      <div className="text-[11px] uppercase tracking-[0.18em] text-mist/55">{label}</div>
      {children}
    </label>
  )
}

const inputClass =
  'w-full rounded-xl border border-line bg-ink/50 px-3 py-2 font-mono text-xs text-foam outline-none focus:border-signal/40'

export function SettingsPanel({
  settings,
  busy,
  onPanelChange,
  onTgSave,
  onGameFilter,
  onIpsetFilter,
  onUpdateIpset,
}: Props) {
  const [open, setOpen] = useState(false)
  const [host, setHost] = useState('127.0.0.1')
  const [port, setPort] = useState('1443')
  const [secret, setSecret] = useState('')
  const [fakeTls, setFakeTls] = useState('')
  const [bufKb, setBufKb] = useState('256')
  const [poolSize, setPoolSize] = useState('4')
  const [noCfproxy, setNoCfproxy] = useState(false)

  useEffect(() => {
    if (!settings) return
    setHost(settings.tg_host)
    setPort(String(settings.tg_port))
    setSecret(settings.tg_secret)
    setFakeTls(settings.tg_fake_tls_domain)
    setBufKb(String(settings.tg_buf_kb))
    setPoolSize(String(settings.tg_pool_size))
    setNoCfproxy(settings.tg_no_cfproxy)
  }, [settings])

  if (!settings) {
    return (
      <div className="rounded-2xl border border-line bg-ink-2/50 px-4 py-3 text-xs text-mist">
        Настройки загружаются…
      </div>
    )
  }

  return (
    <div className="rounded-2xl border border-line bg-ink-2/50">
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        className="flex w-full items-center justify-between gap-3 px-4 py-3 text-left"
      >
        <div className="flex items-center gap-2 text-[11px] font-medium uppercase tracking-[0.22em] text-mist/70">
          <Settings2 size={14} />
          Настройки
        </div>
        <ChevronDown
          size={16}
          className={cn('text-mist transition', open && 'rotate-180')}
        />
      </button>

      {open ? (
        <div className="space-y-5 border-t border-line px-4 pb-4 pt-3">
          <section>
            <div className="mb-1 text-[11px] font-medium uppercase tracking-[0.2em] text-signal-dim">
              При закрытии
            </div>
            <ToggleRow
              label="Гасить zapret (winws)"
              hint="По умолчанию включено"
              checked={settings.stop_bypass_on_exit}
              disabled={busy}
              onChange={(v) => onPanelChange({ stop_bypass_on_exit: v })}
            />
            <ToggleRow
              label="Гасить TG WS Proxy"
              hint="По умолчанию выключено — proxy остаётся в трее"
              checked={settings.stop_tg_on_exit}
              disabled={busy}
              onChange={(v) => onPanelChange({ stop_tg_on_exit: v })}
            />
          </section>

          <section>
            <div className="mb-1 text-[11px] font-medium uppercase tracking-[0.2em] text-signal-dim">
              Zapret
            </div>
            <div className="grid gap-3 sm:grid-cols-2">
              <Field label="Game Filter">
                <select
                  className={inputClass}
                  value={settings.game_filter}
                  disabled={busy}
                  onChange={(e) => onGameFilter(e.target.value)}
                >
                  <option value="off">Выкл</option>
                  <option value="all">TCP + UDP</option>
                  <option value="tcp">Только TCP</option>
                  <option value="udp">Только UDP</option>
                </select>
              </Field>
              <Field label="IPSet Filter">
                <select
                  className={inputClass}
                  value={settings.ipset_filter}
                  disabled={busy}
                  onChange={(e) => onIpsetFilter(e.target.value)}
                >
                  <option value="loaded">loaded</option>
                  <option value="none">none</option>
                  <option value="any">any</option>
                </select>
              </Field>
            </div>
            <button
              type="button"
              disabled={busy}
              onClick={onUpdateIpset}
              className="mt-3 rounded-xl border border-line px-3 py-2 text-xs font-semibold text-foam transition hover:border-signal/40 hover:text-signal disabled:opacity-50"
            >
              Обновить IPSet
            </button>
            <div className="mt-2 space-y-0.5">
              <ToggleRow
                label="Автотест при старте"
                hint="Только если нет сохранённой стратегии"
                checked={settings.auto_probe_on_start}
                disabled={busy}
                onChange={(v) => onPanelChange({ auto_probe_on_start: v })}
              />
              <ToggleRow
                label="Автостарт лучшей после теста"
                checked={settings.auto_start_best}
                disabled={busy}
                onChange={(v) => onPanelChange({ auto_start_best: v })}
              />
            </div>
          </section>

          <section>
            <div className="mb-1 text-[11px] font-medium uppercase tracking-[0.2em] text-signal-dim">
              Telegram · tg-ws-proxy
            </div>
            <div className="grid gap-3 sm:grid-cols-2">
              <Field label="Host">
                <input
                  className={inputClass}
                  value={host}
                  disabled={busy}
                  onChange={(e) => setHost(e.target.value)}
                />
              </Field>
              <Field label="Port">
                <input
                  className={inputClass}
                  value={port}
                  disabled={busy}
                  onChange={(e) => setPort(e.target.value)}
                />
              </Field>
              <Field label="Secret (32 hex)">
                <input
                  className={inputClass}
                  value={secret}
                  disabled={busy}
                  onChange={(e) => setSecret(e.target.value)}
                />
              </Field>
              <Field label="Fake TLS domain">
                <input
                  className={inputClass}
                  value={fakeTls}
                  placeholder="пусто = выкл"
                  disabled={busy}
                  onChange={(e) => setFakeTls(e.target.value)}
                />
              </Field>
              <Field label="buf-kb">
                <input
                  className={inputClass}
                  value={bufKb}
                  disabled={busy}
                  onChange={(e) => setBufKb(e.target.value)}
                />
              </Field>
              <Field label="pool-size">
                <input
                  className={inputClass}
                  value={poolSize}
                  disabled={busy}
                  onChange={(e) => setPoolSize(e.target.value)}
                />
              </Field>
            </div>
            <div className="mt-2">
              <ToggleRow
                label="Автостарт TG"
                checked={settings.tg_auto_start}
                disabled={busy}
                onChange={(v) => onPanelChange({ tg_auto_start: v })}
              />
              <ToggleRow
                label="Отключить CF proxy fallback"
                checked={noCfproxy}
                disabled={busy}
                onChange={setNoCfproxy}
              />
            </div>
            <button
              type="button"
              disabled={busy}
              onClick={() =>
                onTgSave({
                  host,
                  port: Number(port) || 1443,
                  secret,
                  fake_tls_domain: fakeTls,
                  no_cfproxy: noCfproxy,
                  buf_kb: Number(bufKb) || 256,
                  pool_size: Number(poolSize) || 4,
                })
              }
              className="mt-3 rounded-xl bg-signal px-3 py-2 text-xs font-semibold text-ink transition hover:brightness-110 disabled:opacity-50"
            >
              Сохранить TG
            </button>
            <p className="mt-2 text-[11px] text-mist/55">
              Если proxy уже запущен — после сохранения он перезапустится с новыми параметрами.
            </p>
          </section>
        </div>
      ) : null}
    </div>
  )
}
