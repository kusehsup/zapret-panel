import { X } from 'lucide-react'
import { useEffect, useState, type ReactNode } from 'react'
import type { SettingsSnapshot, TgSettingsPatch } from '../lib/api'

type Props = {
  open: boolean
  onClose: () => void
  settings: SettingsSnapshot | null
  busy?: boolean
  onPanelChange: (patch: {
    auto_probe_on_start?: boolean
    auto_start_best?: boolean
    stop_bypass_on_exit?: boolean
    stop_tg_on_exit?: boolean
    minimize_to_tray?: boolean
    tg_auto_start?: boolean
    windows_autostart?: boolean
    watchdog_enabled?: boolean
    health_check_minutes?: number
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
    <label className="flex cursor-pointer items-start justify-between gap-3 py-2">
      <div className="min-w-0">
        <div className="text-sm text-foam">{label}</div>
        {hint ? <div className="mt-0.5 text-[11px] text-mist">{hint}</div> : null}
      </div>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={`relative h-6 w-10 shrink-0 rounded-full transition ${
          checked ? 'bg-signal' : 'bg-ink-3'
        } disabled:opacity-50`}
      >
        <span
          className={`absolute top-0.5 left-0.5 h-5 w-5 rounded-full bg-foam transition ${
            checked ? 'translate-x-4' : ''
          }`}
        />
      </button>
    </label>
  )
}

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label className="block space-y-1">
      <div className="text-[11px] text-mist">{label}</div>
      {children}
    </label>
  )
}

const inputClass =
  'w-full rounded-xl border border-line bg-ink px-3 py-2 font-mono text-xs text-foam outline-none focus:border-signal/35'

export function SettingsPanel({
  open,
  onClose,
  settings,
  busy,
  onPanelChange,
  onTgSave,
  onGameFilter,
  onIpsetFilter,
  onUpdateIpset,
}: Props) {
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

  if (!open) return null

  return (
    <div className="absolute inset-0 z-40 flex flex-col bg-ink/95 backdrop-blur-sm">
      <div className="flex items-center justify-between border-b border-line px-4 py-3">
        <div className="text-base font-semibold text-foam">Настройки</div>
        <button
          type="button"
          onClick={onClose}
          className="rounded-lg p-1.5 text-mist transition hover:bg-ink-3 hover:text-foam"
          aria-label="Закрыть"
        >
          <X size={18} />
        </button>
      </div>

      <div className="panel-scroll flex-1 overflow-y-auto px-4 py-4">
        {!settings ? (
          <p className="text-sm text-mist">Загрузка…</p>
        ) : (
          <div className="space-y-6 pb-6">
            <section>
              <div className="mb-1 text-[11px] font-semibold uppercase tracking-[0.16em] text-mist">
                Автозапуск и надзор
              </div>
              <ToggleRow
                label="Запускать с Windows"
                hint="Через Планировщик задач, сразу с правами админа"
                checked={settings.windows_autostart}
                disabled={busy}
                onChange={(v) => onPanelChange({ windows_autostart: v })}
              />
              <ToggleRow
                label="Следить за процессами"
                hint="Если zapret или TG упали — тихо поднять снова"
                checked={settings.watchdog_enabled}
                disabled={busy}
                onChange={(v) => onPanelChange({ watchdog_enabled: v })}
              />
              <Field label="Проверка Discord / YouTube">
                <select
                  className={inputClass}
                  value={settings.health_check_minutes}
                  disabled={busy}
                  onChange={(e) =>
                    onPanelChange({ health_check_minutes: Number(e.target.value) || 0 })
                  }
                >
                  <option value={0}>Выкл</option>
                  <option value={10}>Каждые 10 мин</option>
                  <option value={15}>Каждые 15 мин</option>
                  <option value={30}>Каждые 30 мин</option>
                  <option value={60}>Каждый час</option>
                </select>
              </Field>
            </section>

            <section>
              <div className="mb-1 text-[11px] font-semibold uppercase tracking-[0.16em] text-mist">
                Окно
              </div>
              <ToggleRow
                label="Крестик сворачивает в трей"
                hint="Выкл — полное закрытие приложения"
                checked={settings.minimize_to_tray}
                disabled={busy}
                onChange={(v) => onPanelChange({ minimize_to_tray: v })}
              />
              <ToggleRow
                label="Гасить zapret при выходе"
                checked={settings.stop_bypass_on_exit}
                disabled={busy}
                onChange={(v) => onPanelChange({ stop_bypass_on_exit: v })}
              />
              <ToggleRow
                label="Гасить TG при выходе"
                hint="По умолчанию proxy остаётся"
                checked={settings.stop_tg_on_exit}
                disabled={busy}
                onChange={(v) => onPanelChange({ stop_tg_on_exit: v })}
              />
            </section>

            <section>
              <div className="mb-2 text-[11px] font-semibold uppercase tracking-[0.16em] text-mist">
                Zapret
              </div>
              <div className="grid gap-3">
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
                className="mt-3 rounded-xl border border-line px-3 py-2 text-xs font-semibold text-foam transition hover:border-signal/40 disabled:opacity-50"
              >
                Обновить IPSet
              </button>
              <div className="mt-2">
                <ToggleRow
                  label="Автотест при старте"
                  hint="Если нет сохранённой стратегии"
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
              <div className="mb-2 text-[11px] font-semibold uppercase tracking-[0.16em] text-mist">
                Telegram
              </div>
              <div className="grid gap-3">
                <Field label="Host">
                  <input className={inputClass} value={host} disabled={busy} onChange={(e) => setHost(e.target.value)} />
                </Field>
                <Field label="Port">
                  <input className={inputClass} value={port} disabled={busy} onChange={(e) => setPort(e.target.value)} />
                </Field>
                <Field label="Secret">
                  <input className={inputClass} value={secret} disabled={busy} onChange={(e) => setSecret(e.target.value)} />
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
                <div className="grid grid-cols-2 gap-3">
                  <Field label="buf-kb">
                    <input className={inputClass} value={bufKb} disabled={busy} onChange={(e) => setBufKb(e.target.value)} />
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
              </div>
              <ToggleRow
                label="Автостарт TG"
                checked={settings.tg_auto_start}
                disabled={busy}
                onChange={(v) => onPanelChange({ tg_auto_start: v })}
              />
              <ToggleRow
                label="Отключить CF proxy"
                checked={noCfproxy}
                disabled={busy}
                onChange={setNoCfproxy}
              />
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
                className="mt-3 w-full rounded-xl bg-signal px-3 py-2.5 text-xs font-semibold text-ink disabled:opacity-50"
              >
                Сохранить TG
              </button>
            </section>
          </div>
        )}
      </div>
    </div>
  )
}
