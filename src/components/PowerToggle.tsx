import { cn } from '../lib/cn'

type Props = {
  active: boolean
  busy?: boolean
  onToggle: () => void
}

export function PowerToggle({ active, busy, onToggle }: Props) {
  return (
    <button
      type="button"
      aria-pressed={active}
      disabled={busy}
      onClick={onToggle}
      className={cn(
        'group relative mx-auto grid h-28 w-28 place-items-center rounded-full transition',
        'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-signal/50',
        busy && 'cursor-wait opacity-70',
      )}
    >
      <span
        className={cn(
          'absolute inset-0 rounded-full border transition',
          active ? 'border-signal/35 bg-signal/10' : 'border-line bg-ink-2',
        )}
      />
      <span
        className={cn(
          'relative z-10 h-12 w-12 rounded-full border-[3px] transition',
          active ? 'border-signal text-signal' : 'border-mist/35 text-mist',
        )}
      >
        <span className="absolute left-1/2 top-1.5 h-3.5 w-0.5 -translate-x-1/2 rounded-full bg-current" />
      </span>
      <span
        className={cn(
          'absolute -bottom-0.5 text-[10px] font-semibold tracking-[0.2em] uppercase',
          active ? 'text-signal' : 'text-mist/60',
        )}
      >
        {active ? 'On' : 'Off'}
      </span>
    </button>
  )
}
