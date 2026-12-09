import { FolderOpen, RefreshCw } from 'lucide-react'
import type { ReactNode } from 'react'
import { Badge, Button, Card, PageHeader, Row, SectionLabel, Select, SwitchRow } from '../components/ui'
import { openDataDir, openLogDir } from '../lib/api'
import { useApp } from '../store'

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section>
      <SectionLabel>{title}</SectionLabel>
      <Card>{children}</Card>
    </section>
  )
}

const HEALTH_OPTIONS = [
  { value: '0', label: 'Не проверять' },
  { value: '5', label: 'Каждые 5 минут' },
  { value: '15', label: 'Каждые 15 минут' },
  { value: '30', label: 'Каждые 30 минут' },
  { value: '60', label: 'Раз в час' },
]

const GAME_OPTIONS = [
  { value: 'off', label: 'Выключен' },
  { value: 'all', label: 'TCP и UDP' },
  { value: 'tcp', label: 'Только TCP' },
  { value: 'udp', label: 'Только UDP' },
]

const IPSET_OPTIONS = [
  { value: 'loaded', label: 'Из списка' },
  { value: 'any', label: 'Все адреса' },
  { value: 'none', label: 'Выключен' },
]

export function Settings() {
  const s = useApp((st) => st.settings)
  const setPanel = useApp((st) => st.setPanel)
  const setGame = useApp((st) => st.setGameFilter)
  const setIpset = useApp((st) => st.setIpsetFilter)
  const updateIpset = useApp((st) => st.updateIpset)
  const filterBusy = useApp((st) => st.busy.filter)
  const elevated = useApp((st) => st.elevated)
  const toast = useApp((st) => st.toast)

  if (!s) return <PageHeader title="Настройки" subtitle="Загружаю…" />

  const healthValue = HEALTH_OPTIONS.some((o) => o.value === String(s.health_check_minutes))
    ? String(s.health_check_minutes)
    : '15'

  return (
    <div className="flex flex-col gap-5">
      <PageHeader title="Настройки" />

      <Section title="Запуск">
        <SwitchRow
          title="Запускать вместе с Windows"
          hint={
            elevated === false && !s.windows_autostart
              ? 'Чтобы включить, перезапусти панель от администратора.'
              : 'Сразу с правами администратора, без запроса UAC. Панель стартует в трее.'
          }
          checked={s.windows_autostart}
          onChange={(v) => void setPanel({ windows_autostart: v })}
        />
        <SwitchRow
          title="Сворачивать в трей при закрытии"
          hint="Выключено — крестик полностью закрывает панель."
          checked={s.minimize_to_tray}
          onChange={(v) => void setPanel({ minimize_to_tray: v })}
        />
        <SwitchRow
          title="Подбирать стратегию при первом запуске"
          hint="Если сохранённой стратегии нет — сам запустить автотест."
          checked={s.auto_probe_on_start}
          onChange={(v) => void setPanel({ auto_probe_on_start: v })}
        />
        <SwitchRow
          title="Включать лучшую стратегию после автотеста"
          checked={s.auto_start_best}
          onChange={(v) => void setPanel({ auto_start_best: v })}
        />
      </Section>

      <Section title="Надёжность">
        <SwitchRow
          title="Перезапускать упавшие процессы"
          hint="Если zapret или Telegram-прокси завершились сами — тихо поднять снова."
          checked={s.watchdog_enabled}
          onChange={(v) => void setPanel({ watchdog_enabled: v })}
        />
        <Row
          title="Проверять Discord и YouTube"
          hint="Если доступ пропадёт — придёт уведомление с предложением подобрать стратегию заново."
        >
          <Select
            label="Интервал проверки"
            value={healthValue}
            options={HEALTH_OPTIONS}
            onChange={(v) => void setPanel({ health_check_minutes: Number(v) })}
          />
        </Row>
      </Section>

      <Section title="Обход">
        <Row title="Game Filter" hint="Обход для игр: широкий диапазон портов. Может замедлить остальной трафик.">
          <Select
            label="Game Filter"
            value={s.game_filter}
            options={GAME_OPTIONS}
            disabled={filterBusy}
            onChange={(v) => void setGame(v)}
          />
        </Row>
        <Row title="IPSet" hint="Какие IP-адреса обрабатывать помимо списков доменов.">
          <Select
            label="IPSet"
            value={s.ipset_filter}
            options={IPSET_OPTIONS}
            disabled={filterBusy}
            onChange={(v) => void setIpset(v)}
          />
        </Row>
        <Row title="Список IP-адресов" hint="Скачать свежий ipset-all.txt из репозитория Flowseal.">
          <Button
            size="sm"
            icon={<RefreshCw size={13} />}
            loading={filterBusy}
            onClick={() => void updateIpset()}
          >
            Обновить
          </Button>
        </Row>
      </Section>

      <Section title="При выходе">
        <SwitchRow
          title="Выключать zapret"
          checked={s.stop_bypass_on_exit}
          onChange={(v) => void setPanel({ stop_bypass_on_exit: v })}
        />
        <SwitchRow
          title="Выключать Telegram-прокси"
          hint="По умолчанию прокси продолжает работать и после закрытия панели."
          checked={s.stop_tg_on_exit}
          onChange={(v) => void setPanel({ stop_tg_on_exit: v })}
        />
      </Section>

      <UpdatesSection />

      <Section title="Файлы">
        <Row title="Папка с данными" hint="Стратегии Flowseal, tg-ws-proxy и настройки панели.">
          <Button
            size="sm"
            icon={<FolderOpen size={14} />}
            onClick={() => void openDataDir().catch((e) => toast('error', String(e)))}
          >
            Открыть
          </Button>
        </Row>
        <Row title="Логи панели" hint="Пригодятся, если что-то пошло не так.">
          <Button
            size="sm"
            icon={<FolderOpen size={14} />}
            onClick={() => void openLogDir().catch((e) => toast('error', String(e)))}
          >
            Открыть
          </Button>
        </Row>
      </Section>
    </div>
  )
}

function UpdatesSection() {
  const app = useApp((s) => s.appUpdate)
  const flowseal = useApp((s) => s.flowseal)
  const appBusy = useApp((s) => s.busy.app)
  const fsBusy = useApp((s) => s.busy.flowseal)
  const job = useApp((s) => s.job)
  const checkApp = useApp((s) => s.checkApp)
  const checkFlowseal = useApp((s) => s.checkFlowseal)
  const applyFlowseal = useApp((s) => s.applyFlowseal)

  return (
    <Section title="Обновления">
      <Row
        title={
          <span className="flex items-center gap-2">
            Zapret Panel {__APP_VERSION__}
            {app?.available ? <Badge tone="accent">есть {app.latest}</Badge> : null}
          </span>
        }
        hint={
          app && !app.available && !app.latest
            ? 'Не удалось проверить обновления.'
            : 'Обновления панели ставятся сами после подтверждения.'
        }
      >
        <Button size="sm" loading={appBusy} onClick={() => void checkApp(true)}>
          Проверить
        </Button>
      </Row>
      <Row
        title={
          <span className="flex items-center gap-2">
            Стратегии Flowseal {flowseal && flowseal.current !== 'none' ? flowseal.current : ''}
            {flowseal?.available ? <Badge tone="accent">есть {flowseal.latest}</Badge> : null}
          </span>
        }
        hint={job ?? 'Сборка zapret-discord-youtube, которую запускает панель.'}
      >
        {flowseal?.available ? (
          <Button
            size="sm"
            variant="primary"
            loading={fsBusy || !!job}
            onClick={() => void applyFlowseal()}
          >
            {flowseal.current === 'none' ? 'Скачать' : 'Обновить'}
          </Button>
        ) : (
          <Button size="sm" onClick={() => void checkFlowseal(true)}>
            Проверить
          </Button>
        )}
      </Row>
    </Section>
  )
}
