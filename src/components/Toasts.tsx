import { CircleAlert, CircleCheck, Info, X } from 'lucide-react'
import { cn } from '../lib/cn'
import { useApp } from '../store'

export function Toasts() {
  const toasts = useApp((s) => s.toasts)
  const dismiss = useApp((s) => s.dismissToast)
  return (
    <div
      className="pointer-events-none absolute right-4 bottom-4 z-50 flex w-[min(380px,calc(100%-2rem))] flex-col gap-2"
      role="status"
      aria-live="polite"
    >
      {toasts.map((t) => (
        <div
          key={t.id}
          className={cn(
            'pointer-events-auto flex items-start gap-2.5 rounded-xl border bg-card px-3.5 py-3 text-[13px] shadow-xl',
            t.kind === 'error' ? 'border-bad/30' : 'border-line-strong',
          )}
        >
          {t.kind === 'error' ? (
            <CircleAlert size={17} className="mt-px shrink-0 text-bad" />
          ) : t.kind === 'ok' ? (
            <CircleCheck size={17} className="mt-px shrink-0 text-ok" />
          ) : (
            <Info size={17} className="mt-px shrink-0 text-accent" />
          )}
          <div className="selectable min-w-0 flex-1 leading-snug break-words">{t.text}</div>
          <button
            type="button"
            onClick={() => dismiss(t.id)}
            className="shrink-0 rounded p-0.5 text-faint hover:text-fg"
            aria-label="Закрыть"
          >
            <X size={14} />
          </button>
        </div>
      ))}
    </div>
  )
}
