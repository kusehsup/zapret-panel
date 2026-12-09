import * as RSelect from '@radix-ui/react-select'
import * as RSwitch from '@radix-ui/react-switch'
import * as RTooltip from '@radix-ui/react-tooltip'
import { Check, ChevronDown, LoaderCircle } from 'lucide-react'
import type { ButtonHTMLAttributes, InputHTMLAttributes, ReactNode } from 'react'
import { cn } from '../lib/cn'

// --- Button -----------------------------------------------------------------

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: 'primary' | 'secondary' | 'ghost' | 'danger'
  size?: 'sm' | 'md'
  loading?: boolean
  icon?: ReactNode
}

export function Button({
  variant = 'secondary',
  size = 'md',
  loading,
  icon,
  className,
  children,
  disabled,
  ...rest
}: ButtonProps) {
  return (
    <button
      type="button"
      disabled={disabled || loading}
      className={cn(
        'inline-flex shrink-0 items-center justify-center gap-2 rounded-lg font-medium whitespace-nowrap transition-colors',
        'disabled:cursor-not-allowed disabled:opacity-55',
        size === 'sm' ? 'h-8 px-3 text-[13px]' : 'h-9 px-3.5 text-sm',
        variant === 'primary' && 'bg-accent text-on-accent hover:brightness-110',
        variant === 'secondary' &&
          'border border-line-strong bg-card text-fg hover:bg-hover',
        variant === 'ghost' && 'text-muted hover:bg-hover hover:text-fg',
        variant === 'danger' && 'border border-bad/30 bg-bad-bg text-bad hover:brightness-110',
        className,
      )}
      {...rest}
    >
      {loading ? <LoaderCircle size={15} className="spin" /> : icon}
      {children}
    </button>
  )
}

// --- Card -------------------------------------------------------------------

export function Card({ className, children }: { className?: string; children: ReactNode }) {
  return (
    <div className={cn('rounded-card border border-line bg-card', className)}>{children}</div>
  )
}

export function PageHeader({
  title,
  subtitle,
  actions,
}: {
  title: string
  subtitle?: ReactNode
  actions?: ReactNode
}) {
  return (
    <div className="flex flex-wrap items-end justify-between gap-3">
      <div className="min-w-0">
        <h1 className="text-xl font-semibold tracking-tight">{title}</h1>
        {subtitle ? <div className="mt-0.5 text-[13px] text-muted">{subtitle}</div> : null}
      </div>
      {actions ? <div className="flex flex-wrap gap-2">{actions}</div> : null}
    </div>
  )
}

export function SectionLabel({ children }: { children: ReactNode }) {
  return (
    <div className="px-1 pb-1.5 text-[12px] font-medium tracking-wide text-faint uppercase">
      {children}
    </div>
  )
}

// --- Badge ------------------------------------------------------------------

export type Tone = 'ok' | 'warn' | 'bad' | 'accent' | 'neutral'

const toneClass: Record<Tone, string> = {
  ok: 'bg-ok-bg text-ok',
  warn: 'bg-warn-bg text-warn',
  bad: 'bg-bad-bg text-bad',
  accent: 'bg-accent-bg text-accent',
  neutral: 'bg-hover text-muted',
}

export function Badge({ tone = 'neutral', children }: { tone?: Tone; children: ReactNode }) {
  return (
    <span
      className={cn(
        'inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-[12px] font-medium whitespace-nowrap',
        toneClass[tone],
      )}
    >
      {children}
    </span>
  )
}

export function Dot({ tone }: { tone: Tone }) {
  const color = {
    ok: 'bg-ok',
    warn: 'bg-warn',
    bad: 'bg-bad',
    accent: 'bg-accent',
    neutral: 'bg-faint',
  }[tone]
  return <span className={cn('inline-block h-2 w-2 shrink-0 rounded-full', color)} />
}

// --- Rows -------------------------------------------------------------------

export function Row({
  title,
  hint,
  children,
  className,
}: {
  title: ReactNode
  hint?: ReactNode
  children?: ReactNode
  className?: string
}) {
  return (
    <div
      className={cn(
        'flex items-center justify-between gap-4 border-t border-line px-4 py-3 first:border-t-0',
        className,
      )}
    >
      <div className="min-w-0">
        <div className="text-sm">{title}</div>
        {hint ? <div className="mt-0.5 text-[12.5px] leading-snug text-muted">{hint}</div> : null}
      </div>
      {children ? <div className="flex shrink-0 items-center gap-2">{children}</div> : null}
    </div>
  )
}

// --- Switch -----------------------------------------------------------------

export function Switch({
  checked,
  onChange,
  disabled,
  label,
}: {
  checked: boolean
  onChange: (v: boolean) => void
  disabled?: boolean
  label: string
}) {
  return (
    <RSwitch.Root
      checked={checked}
      onCheckedChange={onChange}
      disabled={disabled}
      aria-label={label}
      className={cn(
        'relative h-[22px] w-[38px] shrink-0 rounded-full transition-colors',
        'bg-line-strong data-[state=checked]:bg-accent disabled:opacity-50',
      )}
    >
      <RSwitch.Thumb className="block h-[18px] w-[18px] translate-x-[2px] rounded-full bg-white shadow-sm transition-transform data-[state=checked]:translate-x-[18px]" />
    </RSwitch.Root>
  )
}

export function SwitchRow({
  title,
  hint,
  checked,
  onChange,
  disabled,
}: {
  title: string
  hint?: ReactNode
  checked: boolean
  onChange: (v: boolean) => void
  disabled?: boolean
}) {
  return (
    <Row title={title} hint={hint}>
      <Switch checked={checked} onChange={onChange} disabled={disabled} label={title} />
    </Row>
  )
}

// --- Select -----------------------------------------------------------------

export type Option = { value: string; label: string }

export function Select({
  value,
  options,
  onChange,
  disabled,
  label,
  className,
}: {
  value: string
  options: Option[]
  onChange: (v: string) => void
  disabled?: boolean
  label: string
  className?: string
}) {
  return (
    <RSelect.Root value={value} onValueChange={onChange} disabled={disabled}>
      <RSelect.Trigger
        aria-label={label}
        className={cn(
          'inline-flex h-8 min-w-[150px] items-center justify-between gap-2 rounded-lg border border-line-strong bg-card px-3 text-[13px]',
          'hover:bg-hover disabled:opacity-55',
          className,
        )}
      >
        <RSelect.Value />
        <RSelect.Icon>
          <ChevronDown size={14} className="text-muted" />
        </RSelect.Icon>
      </RSelect.Trigger>
      <RSelect.Portal>
        <RSelect.Content
          position="popper"
          sideOffset={4}
          className="z-50 min-w-[var(--radix-select-trigger-width)] overflow-hidden rounded-lg border border-line-strong bg-card p-1 shadow-xl"
        >
          <RSelect.Viewport>
            {options.map((o) => (
              <RSelect.Item
                key={o.value}
                value={o.value}
                className="relative flex h-8 cursor-default items-center rounded-md pr-3 pl-7 text-[13px] outline-none data-[highlighted]:bg-hover"
              >
                <RSelect.ItemIndicator className="absolute left-2">
                  <Check size={13} />
                </RSelect.ItemIndicator>
                <RSelect.ItemText>{o.label}</RSelect.ItemText>
              </RSelect.Item>
            ))}
          </RSelect.Viewport>
        </RSelect.Content>
      </RSelect.Portal>
    </RSelect.Root>
  )
}

// --- Input ------------------------------------------------------------------

export function TextField({
  label,
  hint,
  className,
  ...rest
}: InputHTMLAttributes<HTMLInputElement> & { label: string; hint?: string }) {
  return (
    <label className="block min-w-0 space-y-1.5">
      <div className="text-[12.5px] text-muted">{label}</div>
      <input
        className={cn(
          'h-9 w-full rounded-lg border border-line-strong bg-app px-3 font-mono text-[13px] outline-none',
          'focus:border-accent',
          className,
        )}
        spellCheck={false}
        {...rest}
      />
      {hint ? <div className="text-[12px] text-faint">{hint}</div> : null}
    </label>
  )
}

// --- Tooltip ----------------------------------------------------------------

export function Tip({ text, children }: { text: string; children: ReactNode }) {
  return (
    <RTooltip.Root delayDuration={350}>
      <RTooltip.Trigger asChild>{children}</RTooltip.Trigger>
      <RTooltip.Portal>
        <RTooltip.Content
          side="right"
          sideOffset={8}
          className="z-50 rounded-md bg-fg px-2 py-1 text-[12px] text-app shadow-lg"
        >
          {text}
        </RTooltip.Content>
      </RTooltip.Portal>
    </RTooltip.Root>
  )
}

export const TooltipProvider = RTooltip.Provider

// --- Progress ---------------------------------------------------------------

export function Progress({ value }: { value: number }) {
  return (
    <div className="h-1.5 w-full overflow-hidden rounded-full bg-hover">
      <div
        className="h-full rounded-full bg-accent transition-[width] duration-500"
        style={{ width: `${Math.max(3, Math.min(100, value))}%` }}
      />
    </div>
  )
}
