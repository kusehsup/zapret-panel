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
    <label className="block space-y-1.5">
      <span className="text-[11px] font-medium text-mist">Режим обхода</span>
      <select
        value={value}
        disabled={disabled || strategies.length === 0}
        onChange={(e) => onChange(e.target.value)}
        className={cn(
          'w-full appearance-none rounded-[14px] border border-line bg-ink-2 px-3 py-2.5',
          'text-sm text-foam outline-none transition',
          'hover:border-mist/20 focus:border-signal/35',
          'disabled:cursor-not-allowed disabled:opacity-50',
        )}
      >
        {strategies.length === 0 ? (
          <option value="">Нет стратегий</option>
        ) : (
          strategies.map((s) => (
            <option key={s.id} value={s.id}>
              {s.name}
            </option>
          ))
        )}
      </select>
    </label>
  )
}
