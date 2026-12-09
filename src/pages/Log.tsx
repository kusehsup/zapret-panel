import { ArrowDown, Copy, FolderOpen, Search, Trash2 } from 'lucide-react'
import { useEffect, useMemo, useRef, useState } from 'react'
import { Button, Card, PageHeader } from '../components/ui'
import { openLogDir } from '../lib/api'
import { cn } from '../lib/cn'
import { useApp } from '../store'

function lineTone(text: string): string {
  const t = text.toLowerCase()
  if (t.startsWith('▶')) return 'text-accent'
  if (t.includes('error') || t.includes('ошибк') || t.includes('сбой') || t.includes('не удалось'))
    return 'text-bad'
  if (t.startsWith('[watchdog]') || t.startsWith('[health]')) return 'text-warn'
  return 'text-muted'
}

export function Log() {
  const logs = useApp((s) => s.logs)
  const clear = useApp((s) => s.clearLogs)
  const copy = useApp((s) => s.copy)
  const toast = useApp((s) => s.toast)
  const [query, setQuery] = useState('')
  const [follow, setFollow] = useState(true)
  const box = useRef<HTMLDivElement>(null)

  const visible = useMemo(() => {
    const q = query.trim().toLowerCase()
    return q ? logs.filter((l) => l.text.toLowerCase().includes(q)) : logs
  }, [logs, query])

  useEffect(() => {
    if (follow && box.current) box.current.scrollTop = box.current.scrollHeight
  }, [visible, follow])

  const time = (ms: number) =>
    new Date(ms).toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit', second: '2-digit' })

  return (
    <div className="flex h-full min-h-0 flex-col gap-4">
      <PageHeader
        title="Журнал"
        subtitle="Вывод winws, watchdog и проверок доступности за эту сессию."
        actions={
          <>
            <Button
              size="sm"
              icon={<Copy size={14} />}
              disabled={visible.length === 0}
              onClick={() =>
                void copy(visible.map((l) => `${time(l.at)} ${l.text}`).join('\n'), 'Журнал')
              }
            >
              Копировать
            </Button>
            <Button
              size="sm"
              icon={<FolderOpen size={14} />}
              onClick={() => void openLogDir().catch((e) => toast('error', String(e)))}
            >
              Файлы логов
            </Button>
            <Button size="sm" variant="ghost" icon={<Trash2 size={14} />} onClick={clear}>
              Очистить
            </Button>
          </>
        }
      />

      <div className="relative">
        <Search size={15} className="absolute top-1/2 left-3 -translate-y-1/2 text-faint" />
        <input
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="Фильтр по тексту"
          className="h-9 w-full rounded-lg border border-line-strong bg-card pr-3 pl-9 text-[13px] outline-none focus:border-accent"
        />
      </div>

      <Card className="relative min-h-[220px] flex-1 overflow-hidden">
        <div
          ref={box}
          onScroll={(e) => {
            const el = e.currentTarget
            setFollow(el.scrollHeight - el.scrollTop - el.clientHeight < 24)
          }}
          className="scroll-thin selectable absolute inset-0 overflow-y-auto px-4 py-3 font-mono text-[12px] leading-[1.7]"
        >
          {visible.length === 0 ? (
            <div className="py-10 text-center font-sans text-[13px] text-faint">
              {logs.length === 0
                ? 'Здесь появится вывод, когда запустится обход.'
                : 'Ничего не найдено.'}
            </div>
          ) : (
            visible.map((l) => (
              <div key={l.id} className="flex gap-3">
                <span className="tabular shrink-0 text-faint">{time(l.at)}</span>
                <span className={cn('min-w-0 break-all', lineTone(l.text))}>{l.text}</span>
              </div>
            ))
          )}
        </div>
        {!follow ? (
          <Button
            size="sm"
            className="absolute right-3 bottom-3 shadow-lg"
            icon={<ArrowDown size={14} />}
            onClick={() => setFollow(true)}
          >
            К последним
          </Button>
        ) : null}
      </Card>
    </div>
  )
}
