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
        'group relative mx-auto grid h-44 w-44 place-items-center rounded-full transition duration-500',
        'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-signal/60',
        busy && 'cursor-wait opacity-70',
      )}
    >
      <span
        className={cn(
          'absolute inset-0 rounded-full border transition duration-500',
          active
            ? 'border-signal/40 shadow-[0_0_60px_rgba(61,255,168,0.22)]'
            : 'border-line',
        )}
      />
      <span
        className={cn(
          'absolute inset-3 rounded-full transition duration-500',
          active
            ? 'bg-[radial-gradient(circle_at_30%_25%,#214c3a,transparent_55%),linear-gradient(160deg,#163028,#0d1713)]'
            : 'bg-[radial-gradient(circle_at_30%_25%,#24302b,transparent_55%),linear-gradient(160deg,#151f1b,#0c1210)]',
        )}
      />
      <span
        className={cn(
          'relative z-10 h-16 w-16 rounded-full border-4 transition duration-300',
          active
            ? 'border-signal bg-signal/15 text-signal'
            : 'border-mist/40 bg-transparent text-mist',
        )}
      >
        <span className="absolute left-1/2 top-2 h-5 w-1 -translate-x-1/2 rounded-full bg-current" />
      </span>
      <span
        className={cn(
          'absolute -bottom-1 text-[11px] font-medium tracking-[0.28em] uppercase',
          active ? 'text-signal' : 'text-mist/70',
        )}
      >
        {active ? 'Active' : 'Idle'}
      </span>
    </button>
  )
}
