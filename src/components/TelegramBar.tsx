import { Copy, MessageCircle } from 'lucide-react'
import { useState } from 'react'
import type { TgStatus } from '../lib/api'
import { cn } from '../lib/cn'

type Props = {
  status: TgStatus | null
  busy?: boolean
  onToggle: () => void
}

export function TelegramBar({ status, busy, onToggle }: Props) {
  const [copied, setCopied] = useState(false)
  const running = Boolean(status?.running)
  const secret = status?.secret ?? '—'
  const endpoint = status ? `${status.host}:${status.port}` : '127.0.0.1:1443'

  async function copySecret() {
    if (!status?.secret) return
    try {
      await navigator.clipboard.writeText(status.secret)
      setCopied(true)
      window.setTimeout(() => setCopied(false), 1200)
    } catch {
      /* ignore */
    }
  }

  return (
    <div className="space-y-2 rounded-2xl border border-line bg-ink-2/50 p-4">
      <div className="flex items-center justify-between gap-3">
        <div className="min-w-0">
          <div className="flex items-center gap-2 text-[11px] font-medium uppercase tracking-[0.22em] text-mist/70">
            <MessageCircle size={14} />
            Telegram · tg-ws-proxy
          </div>
          <div className="mt-1 truncate text-xs text-mist">
            {status?.message || 'Локальный MTProto proxy для Telegram Desktop'}
          </div>
        </div>
        <button
          type="button"
          disabled={busy}
          onClick={onToggle}
          className={cn(
            'shrink-0 rounded-xl px-3 py-2 text-xs font-semibold transition',
            running
              ? 'border border-signal/40 bg-signal/15 text-signal'
              : 'border border-line text-foam hover:border-signal/40 hover:text-signal',
            busy && 'cursor-wait opacity-60',
          )}
        >
          {running ? 'On' : 'Off'}
        </button>
      </div>

      <div className="grid grid-cols-[1fr_auto] gap-2 rounded-xl bg-ink/45 px-3 py-2 font-mono text-[11px]">
        <div className="min-w-0 space-y-1 text-mist/80">
          <div>
            <span className="text-mist/45">mtproto </span>
            {endpoint}
          </div>
          <div className="truncate">
            <span className="text-mist/45">secret </span>
            {secret}
          </div>
        </div>
        <button
          type="button"
          onClick={() => void copySecret()}
          className="self-center rounded-lg border border-line px-2 py-1.5 text-mist transition hover:text-foam"
          title="Скопировать secret"
        >
          <Copy size={14} />
        </button>
      </div>
      {copied ? <div className="text-[10px] text-signal">secret скопирован</div> : null}
    </div>
  )
}
