import { Copy } from 'lucide-react'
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
    <div className="surface space-y-2 p-3">
      <div className="flex items-center justify-between gap-3">
        <div className="min-w-0">
          <div className="text-sm font-medium text-foam">Telegram</div>
          <div className="truncate text-[11px] text-mist">
            {running ? 'MTProto proxy активен' : 'Локальный MTProto proxy'}
          </div>
        </div>
        <button
          type="button"
          disabled={busy}
          onClick={onToggle}
          className={cn(
            'shrink-0 rounded-full px-3 py-1 text-xs font-semibold transition',
            running ? 'bg-signal/15 text-signal' : 'bg-ink-3 text-mist hover:text-foam',
            busy && 'cursor-wait opacity-60',
          )}
        >
          {running ? 'On' : 'Off'}
        </button>
      </div>

      <div className="flex items-center gap-2 rounded-lg bg-ink/50 px-2.5 py-2 font-mono text-[11px]">
        <div className="min-w-0 flex-1 space-y-0.5 text-mist/80">
          <div className="truncate">{endpoint}</div>
          <div className="truncate text-mist/55">{secret}</div>
        </div>
        <button
          type="button"
          onClick={() => void copySecret()}
          className="rounded-md p-1.5 text-mist transition hover:bg-ink-3 hover:text-foam"
          title="Скопировать secret"
        >
          <Copy size={14} />
        </button>
      </div>
      {copied ? <div className="text-[10px] text-signal">Скопировано</div> : null}
    </div>
  )
}
