type Props = {
  elevated: boolean | null
  onRelaunch: () => void
}

export function AdminBar({ elevated, onRelaunch }: Props) {
  // Still loading / unknown — don't flash the gate.
  if (elevated !== false) return null

  return (
    <div className="absolute inset-0 z-50 flex items-center justify-center bg-ink/55 px-8 backdrop-blur-md">
      <div className="max-w-[280px] text-center">
        <h2 className="text-xl font-semibold tracking-tight text-foam">
          Нужны права администратора
        </h2>
        <p className="mt-3 text-sm leading-relaxed text-mist">
          Без этого обход не сможет включиться. Нажми кнопку ниже и подтверди запрос Windows.
        </p>
        <button
          type="button"
          onClick={onRelaunch}
          className="mt-7 rounded-2xl bg-[#e8913a] px-6 py-3 text-sm font-semibold text-ink transition hover:brightness-110 active:scale-[0.98]"
        >
          Перезапустить с правами
        </button>
      </div>
    </div>
  )
}
