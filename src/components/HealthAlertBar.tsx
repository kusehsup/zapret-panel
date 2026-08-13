type Props = {
  message: string
  busy?: boolean
  onProbe: () => void
  onDismiss: () => void
}

export function HealthAlertBar({ message, busy, onProbe, onDismiss }: Props) {
  return (
    <div className="rounded-2xl border border-amber-500/30 bg-amber-500/10 px-3 py-3">
      <div className="text-sm text-foam">{message}</div>
      <div className="mt-2 flex gap-2">
        <button
          type="button"
          disabled={busy}
          onClick={onProbe}
          className="rounded-xl bg-signal px-3 py-1.5 text-xs font-semibold text-ink disabled:opacity-50"
        >
          Перепрогнать автотест
        </button>
        <button
          type="button"
          disabled={busy}
          onClick={onDismiss}
          className="rounded-xl border border-line px-3 py-1.5 text-xs font-semibold text-mist transition hover:text-foam disabled:opacity-50"
        >
          Позже
        </button>
      </div>
    </div>
  )
}
