import { Component, useEffect, type ErrorInfo, type ReactNode } from 'react'
import { AppUpdateDialog } from './components/AppUpdateDialog'
import { Sidebar } from './components/Sidebar'
import { Toasts } from './components/Toasts'
import { TooltipProvider } from './components/ui'
import { Home } from './pages/Home'
import { Log } from './pages/Log'
import { Settings } from './pages/Settings'
import { Strategies } from './pages/Strategies'
import { Telegram } from './pages/Telegram'
import { useApp } from './store'

function CurrentPage() {
  const page = useApp((s) => s.page)
  switch (page) {
    case 'strategies':
      return <Strategies />
    case 'telegram':
      return <Telegram />
    case 'log':
      return <Log />
    case 'settings':
      return <Settings />
    default:
      return <Home />
  }
}

function NotInTauri() {
  return (
    <div className="flex h-full items-center justify-center p-8 text-center text-muted">
      Это интерфейс десктопного приложения. Запусти его через `npm run tauri:dev`.
    </div>
  )
}

/** Ошибка рендера не должна оставлять пустое окно. */
class ErrorBoundary extends Component<{ children: ReactNode }, { error: Error | null }> {
  state = { error: null as Error | null }

  static getDerivedStateFromError(error: Error) {
    return { error }
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error(error, info.componentStack)
  }

  render() {
    if (!this.state.error) return this.props.children
    return (
      <div className="flex h-full flex-col items-center justify-center gap-3 p-8 text-center">
        <div className="text-lg font-semibold">Интерфейс споткнулся</div>
        <div className="selectable max-w-md text-[13px] text-muted">{this.state.error.message}</div>
        <button
          type="button"
          className="mt-2 h-9 rounded-lg border border-line-strong px-4 text-sm hover:bg-hover"
          onClick={() => window.location.reload()}
        >
          Перезагрузить
        </button>
      </div>
    )
  }
}

export default function App() {
  const init = useApp((s) => s.init)
  const isTauri = useApp((s) => s.isTauri)
  const page = useApp((s) => s.page)

  useEffect(() => {
    void init()
  }, [init])

  if (!isTauri) return <NotInTauri />

  return (
    <ErrorBoundary>
      <TooltipProvider>
        <div className="relative flex h-full overflow-hidden bg-app">
          <Sidebar />
          <main
            key={page}
            className="scroll-thin min-w-0 flex-1 overflow-y-auto px-4 py-5 sm:px-7 sm:py-6"
          >
            <div className={page === 'log' ? 'mx-auto h-full max-w-[860px]' : 'mx-auto max-w-[860px]'}>
              <CurrentPage />
            </div>
          </main>
          <Toasts />
          <AppUpdateDialog />
        </div>
      </TooltipProvider>
    </ErrorBoundary>
  )
}
