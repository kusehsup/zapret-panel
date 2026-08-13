import { ChevronDown, Terminal } from 'lucide-react'
import { useEffect, useMemo, useRef, useState } from 'react'
import { cn } from '../lib/cn'

type Props = {
  lines: string[]
  className?: string
}

function tidyLine(raw: string): string {
  return raw
    .replace(/\\/g, '/')
    .replace(/.*?\/vendor\/zapret\//gi, '')
    .replace(/src-tauri\/\.\.\//gi, '')
    .replace(/C:\/Users\/[^/]+\/Projects\/zapret-panel\//gi, '')
    .trim()
}

function lineTone(line: string): 'ok' | 'err' | 'start' | 'mute' | 'plain' {
  if (line.startsWith('▶')) return 'start'
  if (/error|fail|denied|unable/i.test(line)) return 'err'
  if (/initialized|capture is started|loading hostlist|loading ipset/i.test(line)) return 'ok'
  if (/^we have |github version/i.test(line)) return 'mute'
  return 'plain'
}

function summarize(lines: string[]): string {
  const lastOk = [...lines].reverse().find((l) => /capture is started|initialized/i.test(l))
  if (lastOk) return 'WinDivert активен · capture started'
  const start = [...lines].reverse().find((l) => l.startsWith('▶'))
  if (start) return tidyLine(start).replace(/^▶\s*/, 'Старт · ')
  if (lines.length) return tidyLine(lines[lines.length - 1])
  return 'Ожидание запуска'
}

export function LogConsole({ lines, className }: Props) {
  const [open, setOpen] = useState(false)
  const scroller = useRef<HTMLDivElement>(null)
  const pretty = useMemo(() => lines.map(tidyLine).filter(Boolean), [lines])
  const summary = useMemo(() => summarize(pretty), [pretty])
  const alive = pretty.some((l) => /capture is started|initialized/i.test(l))

  useEffect(() => {
    if (!open) return
    const el = scroller.current
    if (!el) return
    el.scrollTop = el.scrollHeight
  }, [pretty, open])

  return (
    <div
      className={cn(
        'overflow-hidden rounded-2xl border border-line/80 bg-gradient-to-b from-ink-2/90 to-ink/90',
        className,
      )}
    >
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        className="flex w-full items-center gap-3 px-4 py-3 text-left transition hover:bg-ink-3/40"
      >
        <span
          className={cn(
            'grid h-8 w-8 shrink-0 place-items-center rounded-xl border',
            alive
              ? 'border-signal/30 bg-signal/10 text-signal'
              : 'border-line bg-ink-3/60 text-mist',
          )}
        >
          <Terminal size={15} />
        </span>
        <span className="min-w-0 flex-1">
          <span className="flex items-center gap-2">
            <span className="text-[11px] font-medium uppercase tracking-[0.22em] text-mist/65">
              Activity
            </span>
            {pretty.length > 0 ? (
              <span className="font-mono text-[10px] text-mist/40">{pretty.length}</span>
            ) : null}
          </span>
          <span className="mt-0.5 block truncate text-sm text-foam/90">{summary}</span>
        </span>
        <ChevronDown
          size={16}
          className={cn(
            'shrink-0 text-mist/50 transition duration-200',
            open && 'rotate-180 text-signal/70',
          )}
        />
      </button>

      {open ? (
        <div className="border-t border-line/70 px-2 pb-2">
          <div
            ref={scroller}
            className="log-scroll mt-1 max-h-44 overflow-y-auto rounded-xl bg-ink/50 px-3 py-2"
          >
            {pretty.length === 0 ? (
              <p className="py-3 text-center text-xs text-mist/45">Пока тихо — запусти обход</p>
            ) : (
              <ul className="space-y-1.5">
                {pretty.map((line, i) => {
                  const tone = lineTone(line)
                  return (
                    <li
                      key={`${i}-${line.slice(0, 32)}`}
                      className={cn(
                        'grid grid-cols-[8px_1fr] gap-2 font-mono text-[11px] leading-snug',
                        tone === 'ok' && 'text-signal/90',
                        tone === 'err' && 'text-danger',
                        tone === 'start' && 'text-foam',
                        tone === 'mute' && 'text-mist/45',
                        tone === 'plain' && 'text-mist/75',
                      )}
                    >
                      <span
                        className={cn(
                          'mt-1.5 h-1.5 w-1.5 rounded-full',
                          tone === 'ok' && 'bg-signal',
                          tone === 'err' && 'bg-danger',
                          tone === 'start' && 'bg-foam',
                          tone === 'mute' && 'bg-mist/30',
                          tone === 'plain' && 'bg-mist/40',
                        )}
                      />
                      <span className="min-w-0 break-words">{line}</span>
                    </li>
                  )
                })}
              </ul>
            )}
          </div>
        </div>
      ) : null}
    </div>
  )
}
