type Props = {
  open: boolean
  current: string
  latest: string | null
  notes?: string | null
  busy?: boolean
  progress?: string | null
  onUpdate: () => void
  onLater: () => void
}

export function AppUpdateGate({
  open,
  current,
  latest,
  notes,
  busy,
  progress,
  onUpdate,
  onLater,
}: Props) {
  if (!open) return null

  return (
    <div className="absolute inset-0 z-40 flex items-center justify-center bg-ink/55 px-8 backdrop-blur-md">
      <div className="max-w-[300px] text-center">
        <h2 className="text-xl font-semibold tracking-tight text-foam">Есть новая версия</h2>
        <p className="mt-3 text-sm leading-relaxed text-mist">
          {progress
            ? progress
            : `Доступно обновление${latest ? ` до ${latest}` : ''}${
                current ? ` (сейчас ${current})` : ''
              }. Можно поставить прямо сейчас.`}
        </p>
        {notes && !progress ? (
          <p className="mt-2 line-clamp-3 text-[11px] leading-relaxed text-mist/70">{notes}</p>
        ) : null}
        <button
          type="button"
          disabled={busy}
          onClick={onUpdate}
          className="mt-7 w-full rounded-2xl bg-[#e8913a] px-6 py-3 text-sm font-semibold text-ink transition hover:brightness-110 active:scale-[0.98] disabled:opacity-60"
        >
          {busy ? 'Обновляю…' : 'Обновить'}
        </button>
        {!busy ? (
          <button
            type="button"
            onClick={onLater}
            className="mt-3 text-sm text-mist transition hover:text-foam"
          >
            Позже
          </button>
        ) : null}
      </div>
    </div>
  )
}
