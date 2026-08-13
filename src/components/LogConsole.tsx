import { useEffect, useMemo, useRef } from 'react'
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

export function LogConsole({ lines, className }: Props) {
  const scroller = useRef<HTMLDivElement>(null)
  const pretty = useMemo(() => lines.map(tidyLine).filter(Boolean), [lines])

  useEffect(() => {
    const el = scroller.current
    if (!el) return
    el.scrollTop = el.scrollHeight
  }, [pretty])

  return (
    <div className={cn('surface flex min-h-0 flex-col overflow-hidden', className)}>
      <div className="flex items-center justify-between border-b border-line px-3 py-2">
        <div className="text-[11px] font-medium text-mist">События</div>
        <div className="font-mono text-[10px] text-mist/50">{pretty.length}</div>
      </div>
      <div ref={scroller} className="panel-scroll min-h-0 flex-1 overflow-y-auto px-3 py-2">
        {pretty.length === 0 ? (
          <p className="py-6 text-center text-xs text-mist/45">Пока тихо — запусти обход</p>
        ) : (
          <ul className="space-y-1">
            {pretty.map((line, i) => {
              const tone = lineTone(line)
              return (
                <li
                  key={`${i}-${line.slice(0, 40)}`}
                  className={cn(
                    'font-mono text-[11px] leading-relaxed break-words',
                    tone === 'ok' && 'text-signal/90',
                    tone === 'err' && 'text-danger',
                    tone === 'start' && 'text-foam',
                    tone === 'mute' && 'text-mist/40',
                    tone === 'plain' && 'text-mist/75',
                  )}
                >
                  {line}
                </li>
              )
            })}
          </ul>
        )}
      </div>
    </div>
  )
}
