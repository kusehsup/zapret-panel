import { House, Route, ScrollText, Send, Settings, ShieldCheck } from 'lucide-react'
import type { ReactNode } from 'react'
import { cn } from '../lib/cn'
import { useApp, type Page } from '../store'
import { Dot, Tip, type Tone } from './ui'

type Item = { page: Page; label: string; icon: ReactNode; dot?: Tone }

export function Sidebar() {
  const page = useApp((s) => s.page)
  const setPage = useApp((s) => s.setPage)
  const status = useApp((s) => s.status)
  const tg = useApp((s) => s.tg)
  const flowseal = useApp((s) => s.flowseal)

  const bypassDot: Tone = status.probing ? 'accent' : status.running ? 'ok' : 'neutral'
  const main: Item[] = [
    { page: 'home', label: 'Главная', icon: <House size={18} />, dot: bypassDot },
    { page: 'strategies', label: 'Стратегии', icon: <Route size={18} /> },
    {
      page: 'telegram',
      label: 'Telegram',
      icon: <Send size={18} />,
      dot: tg?.running ? 'ok' : 'neutral',
    },
    { page: 'log', label: 'Журнал', icon: <ScrollText size={18} /> },
  ]

  return (
    <nav className="flex w-[60px] shrink-0 flex-col border-r border-line bg-side px-2 py-3 md:w-[208px] md:px-3">
      <div className="mb-4 flex items-center gap-2.5 px-2 pt-1">
        <ShieldCheck size={22} className={status.running ? 'text-ok' : 'text-faint'} />
        <span className="hidden text-[15px] font-semibold tracking-tight md:inline">
          Zapret Panel
        </span>
      </div>

      <div className="flex flex-col gap-0.5">
        {main.map((item) => (
          <NavButton key={item.page} item={item} active={page === item.page} onClick={setPage} />
        ))}
      </div>

      <div className="flex-1" />

      <NavButton
        item={{
          page: 'settings',
          label: 'Настройки',
          icon: <Settings size={18} />,
          dot: flowseal?.available ? 'accent' : undefined,
        }}
        active={page === 'settings'}
        onClick={setPage}
      />
      <div className="hidden px-2.5 pt-3 text-[11.5px] leading-relaxed text-faint md:block">
        v{__APP_VERSION__}
        {flowseal ? ` · Flowseal ${flowseal.current}` : ''}
      </div>
    </nav>
  )
}

function NavButton({
  item,
  active,
  onClick,
}: {
  item: Item
  active: boolean
  onClick: (p: Page) => void
}) {
  const button = (
    <button
      type="button"
      onClick={() => onClick(item.page)}
      aria-current={active ? 'page' : undefined}
      aria-label={item.label}
      className={cn(
        'relative flex h-9 w-full items-center justify-center gap-3 rounded-lg px-2.5 text-sm transition-colors md:justify-start',
        active ? 'bg-selected text-fg' : 'text-muted hover:bg-hover hover:text-fg',
      )}
    >
      {item.icon}
      <span className="hidden flex-1 text-left md:inline">{item.label}</span>
      {item.dot && item.dot !== 'neutral' ? (
        <span className="absolute top-1.5 right-1.5 md:static">
          <Dot tone={item.dot} />
        </span>
      ) : null}
    </button>
  )
  // На узкой ширине подписи скрыты — показываем подсказку.
  return (
    <Tip text={item.label}>
      <div>{button}</div>
    </Tip>
  )
}
