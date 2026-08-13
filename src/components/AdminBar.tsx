import { ShieldAlert, ShieldCheck } from 'lucide-react'
import { cn } from '../lib/cn'

type Props = {
  elevated: boolean | null
  highlight?: boolean
  onRelaunch: () => void
}

export function AdminBar({ elevated, highlight, onRelaunch }: Props) {
  if (elevated === true) {
    return (
      <div className="flex items-center gap-2 rounded-2xl border border-signal/25 bg-signal/10 px-4 py-3 text-xs text-signal">
        <ShieldCheck size={16} />
        Запущено от администратора
      </div>
    )
  }

  return (
    <div
      className={cn(
        'flex items-center justify-between gap-3 rounded-2xl border px-4 py-3',
        highlight
          ? 'border-warn/40 bg-warn/10'
          : 'border-line bg-ink-2/50',
      )}
    >
      <div className="min-w-0">
        <div className="flex items-center gap-2 text-[11px] font-medium uppercase tracking-[0.22em] text-mist/70">
          <ShieldAlert size={14} className={highlight ? 'text-warn' : undefined} />
          Права
        </div>
        <div className="mt-1 text-xs text-mist">
          {highlight
            ? 'winws нужен admin — перезапусти панель с повышением прав'
            : 'Для обхода DPI нужен запуск от администратора'}
        </div>
      </div>
      <button
        type="button"
        onClick={onRelaunch}
        className={cn(
          'shrink-0 rounded-xl px-3 py-2 text-xs font-semibold transition',
          highlight
            ? 'bg-warn text-ink hover:brightness-110'
            : 'border border-line text-foam hover:border-warn/50 hover:text-warn',
        )}
      >
        Admin
      </button>
    </div>
  )
}
