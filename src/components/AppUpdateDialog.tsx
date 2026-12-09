import * as Dialog from '@radix-ui/react-dialog'
import { Sparkles } from 'lucide-react'
import { useApp } from '../store'
import { Button } from './ui'

export function AppUpdateDialog() {
  const open = useApp((s) => s.appUpdateDialog)
  const info = useApp((s) => s.appUpdate)
  const progress = useApp((s) => s.appUpdateProgress)
  const busy = useApp((s) => s.busy.app)
  const elevated = useApp((s) => s.elevated)
  const close = useApp((s) => s.closeAppDialog)
  const install = useApp((s) => s.installApp)

  return (
    <Dialog.Root open={open && !!info?.available} onOpenChange={(o) => !o && !busy && close()}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-40 bg-black/45" />
        <Dialog.Content className="fixed top-1/2 left-1/2 z-50 w-[min(420px,calc(100%-2rem))] -translate-x-1/2 -translate-y-1/2 rounded-2xl border border-line-strong bg-card p-6 shadow-2xl">
          <div className="mb-4 flex h-10 w-10 items-center justify-center rounded-xl bg-accent-bg text-accent">
            <Sparkles size={20} />
          </div>
          <Dialog.Title className="text-lg font-semibold">
            Доступна версия {info?.latest}
          </Dialog.Title>
          <Dialog.Description className="mt-1 text-[13px] text-muted">
            Сейчас установлена {info?.current}. Панель обновится и перезапустится сама.
          </Dialog.Description>
          {info?.notes ? (
            <div className="scroll-thin selectable mt-4 max-h-40 overflow-y-auto rounded-lg bg-app px-3 py-2.5 text-[13px] whitespace-pre-wrap text-muted">
              {info.notes}
            </div>
          ) : null}
          {elevated === false ? (
            <p className="mt-3 text-[12.5px] text-warn">
              Установщик может попросить права администратора.
            </p>
          ) : null}
          <div className="mt-6 flex justify-end gap-2">
            <Button variant="ghost" onClick={close} disabled={busy}>
              Позже
            </Button>
            <Button variant="primary" loading={busy} onClick={() => void install()}>
              {progress ?? 'Обновить'}
            </Button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  )
}
