import { ChevronDown, Copy, Eye, EyeOff, Send } from 'lucide-react'
import { useEffect, useState } from 'react'
import { Badge, Button, Card, PageHeader, Row, SectionLabel, Switch, SwitchRow, TextField } from '../components/ui'
import { cn } from '../lib/cn'
import { useApp } from '../store'

export function Telegram() {
  const tg = useApp((s) => s.tg)
  const busy = useApp((s) => s.busy.tg)
  const toggle = useApp((s) => s.toggleTg)
  const openLink = useApp((s) => s.openTgLink)
  const copy = useApp((s) => s.copy)
  const [reveal, setReveal] = useState(false)

  const running = !!tg?.running
  const secret = tg?.secret ?? ''
  const masked = secret ? `${secret.slice(0, 4)}••••••••••••${secret.slice(-4)}` : '—'

  return (
    <div className="flex flex-col gap-5">
      <PageHeader
        title="Telegram"
        subtitle="Локальный MTProto-прокси (tg-ws-proxy): Telegram работает через него, даже когда сам zapret выключен."
      />

      <Card>
        <Row
          title={<span className="font-medium">Прокси</span>}
          hint={
            tg
              ? `${tg.message}${tg.version && tg.version !== 'none' ? ` · ${tg.version}` : ''}`
              : 'Загружаю…'
          }
        >
          <Badge tone={running ? 'ok' : 'neutral'}>{running ? 'Включён' : 'Выключен'}</Badge>
          <Switch
            checked={running}
            onChange={() => void toggle()}
            disabled={busy || !tg}
            label="Включить прокси"
          />
        </Row>
        <Row title="Адрес">
          <span className="selectable font-mono text-[13px]">
            {tg ? `${tg.host}:${tg.port}` : '—'}
          </span>
        </Row>
        <Row title="Secret">
          <span className="selectable font-mono text-[13px]">{reveal ? secret : masked}</span>
          <Button
            variant="ghost"
            size="sm"
            aria-label={reveal ? 'Скрыть secret' : 'Показать secret'}
            onClick={() => setReveal((v) => !v)}
          >
            {reveal ? <EyeOff size={14} /> : <Eye size={14} />}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            aria-label="Скопировать secret"
            onClick={() => void copy(secret, 'Secret')}
          >
            <Copy size={14} />
          </Button>
        </Row>
        <div className="flex flex-wrap gap-2 border-t border-line px-4 py-3.5">
          <Button
            variant="primary"
            icon={<Send size={15} />}
            disabled={!tg?.link}
            onClick={() => void openLink()}
          >
            Подключить в Telegram
          </Button>
          <Button
            icon={<Copy size={14} />}
            disabled={!tg?.link}
            onClick={() => tg && void copy(tg.link, 'Ссылка')}
          >
            Скопировать ссылку
          </Button>
        </div>
      </Card>

      <TgSettings />
    </div>
  )
}

function TgSettings() {
  const settings = useApp((s) => s.settings)
  const busy = useApp((s) => s.busy.tgSettings)
  const save = useApp((s) => s.saveTgSettings)
  const setPanel = useApp((s) => s.setPanel)

  const [host, setHost] = useState('')
  const [port, setPort] = useState('')
  const [secret, setSecret] = useState('')
  const [fakeTls, setFakeTls] = useState('')
  const [bufKb, setBufKb] = useState('')
  const [pool, setPool] = useState('')
  const [noCf, setNoCf] = useState(false)
  const [advanced, setAdvanced] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const reset = () => {
    if (!settings) return
    setHost(settings.tg_host)
    setPort(String(settings.tg_port))
    setSecret(settings.tg_secret)
    setFakeTls(settings.tg_fake_tls_domain)
    setBufKb(String(settings.tg_buf_kb))
    setPool(String(settings.tg_pool_size))
    setNoCf(settings.tg_no_cfproxy)
    setError(null)
  }
  // Подтягиваем значения при первой загрузке настроек.
  const loaded = settings !== null
  useEffect(reset, [loaded]) // eslint-disable-line react-hooks/exhaustive-deps

  if (!settings) return null

  const dirty =
    host !== settings.tg_host ||
    port !== String(settings.tg_port) ||
    secret !== settings.tg_secret ||
    fakeTls !== settings.tg_fake_tls_domain ||
    bufKb !== String(settings.tg_buf_kb) ||
    pool !== String(settings.tg_pool_size) ||
    noCf !== settings.tg_no_cfproxy

  async function submit() {
    const p = Number(port)
    if (!Number.isInteger(p) || p < 1 || p > 65535) return setError('Порт — число от 1 до 65535')
    const s = secret.trim()
    if (s && !/^[0-9a-fA-F]{32}$/.test(s)) return setError('Secret — 32 шестнадцатеричных символа')
    const b = Number(bufKb)
    const pl = Number(pool)
    if (!Number.isInteger(b) || b < 4) return setError('buf-kb — целое число от 4')
    if (!Number.isInteger(pl) || pl < 1) return setError('pool-size — целое число от 1')
    setError(null)
    await save({
      host,
      port: p,
      secret: s,
      fake_tls_domain: fakeTls,
      buf_kb: b,
      pool_size: pl,
      no_cfproxy: noCf,
    })
  }

  return (
    <div>
      <SectionLabel>Настройки прокси</SectionLabel>
      <Card>
        <SwitchRow
          title="Запускать вместе с панелью"
          checked={settings.tg_auto_start}
          onChange={(v) => void setPanel({ tg_auto_start: v })}
        />
        <div className="grid grid-cols-1 gap-3 border-t border-line px-4 py-4 sm:grid-cols-[1fr_120px]">
          <TextField label="Адрес" value={host} onChange={(e) => setHost(e.target.value)} placeholder="127.0.0.1" />
          <TextField label="Порт" value={port} inputMode="numeric" onChange={(e) => setPort(e.target.value)} />
          <div className="sm:col-span-2">
            <TextField
              label="Secret"
              value={secret}
              onChange={(e) => setSecret(e.target.value)}
              hint="32 hex-символа. После смены переподключи прокси в Telegram."
            />
          </div>
          <div className="sm:col-span-2">
            <TextField
              label="Fake TLS домен"
              value={fakeTls}
              placeholder="не используется"
              onChange={(e) => setFakeTls(e.target.value)}
              hint="Маскировка под TLS к этому домену. Обычно не нужна."
            />
          </div>
        </div>

        <button
          type="button"
          onClick={() => setAdvanced((v) => !v)}
          className="flex w-full items-center gap-2 border-t border-line px-4 py-3 text-left text-[13px] text-muted hover:text-fg"
        >
          <ChevronDown size={15} className={cn('transition-transform', advanced && 'rotate-180')} />
          Дополнительно
        </button>
        {advanced ? (
          <div className="border-t border-line">
            <div className="grid grid-cols-2 gap-3 px-4 py-4">
              <TextField label="Буфер, КБ (buf-kb)" value={bufKb} inputMode="numeric" onChange={(e) => setBufKb(e.target.value)} />
              <TextField label="Пул соединений (pool-size)" value={pool} inputMode="numeric" onChange={(e) => setPool(e.target.value)} />
            </div>
            <SwitchRow
              title="Не использовать Cloudflare-прокси"
              hint="Флаг --no-cfproxy"
              checked={noCf}
              onChange={setNoCf}
            />
          </div>
        ) : null}

        <div className="flex flex-wrap items-center justify-end gap-2 border-t border-line px-4 py-3">
          {error ? <span className="mr-auto text-[13px] text-bad">{error}</span> : null}
          <Button variant="ghost" disabled={!dirty || busy} onClick={reset}>
            Отменить
          </Button>
          <Button variant="primary" disabled={!dirty} loading={busy} onClick={() => void submit()}>
            Сохранить
          </Button>
        </div>
      </Card>
    </div>
  )
}
