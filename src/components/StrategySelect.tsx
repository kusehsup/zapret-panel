import type { StrategyInfo } from '../lib/api'
import { cn } from '../lib/cn'

type Props = {
  strategies: StrategyInfo[]
  value: string
  disabled?: boolean
  onChange: (id: string) => void
}

export function StrategySelect({ strategies, value, disabled, onChange }: Props) {
  return (
    <label className="block space-y-2">
      <span className="text-[11px] font-medium uppercase tracking-[0.22em] text-mist/70">
        Стратегия
      </span>
      <div className="relative">
        <select
          value={value}
          disabled={disabled || strategies.length === 0}
          onChange={(e) => onChange(e.target.value)}
          className={cn(
            'w-full appearance-none rounded-2xl border border-line bg-ink-2/80 px-4 py-3 pr-10',
            'text-sm text-foam outline-none transition',
            'hover:border-mist/30 focus:border-signal/40',
            'disabled:cursor-not-allowed disabled:opacity-50',
          )}
        >
          {strategies.length === 0 ? (
            <option value="">Нет стратегий — положи Flowseal в vendor/zapret</option>
          ) : (
            strategies.map((s) => (
              <option key={s.id} value={s.id}>
                {s.name}
              </option>
            ))
          )}
        </select>
        <span className="pointer-events-none absolute right-4 top-1/2 -translate-y-1/2 text-mist/60">
          ▾
        </span>
      </div>
    </label>
  )
}
