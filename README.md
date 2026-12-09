# Zapret Panel

Десктопная панель для Windows над [Flowseal/zapret-discord-youtube](https://github.com/Flowseal/zapret-discord-youtube) и [Flowseal/tg-ws-proxy](https://github.com/Flowseal/tg-ws-proxy): включение обхода одной кнопкой, автоподбор стратегии и локальный прокси для Telegram.

## Возможности

- **Одна кнопка** — включить или выключить zapret; в трее то же самое.
- **Автотест стратегий** — панель по очереди пробует стратегии Flowseal и оставляет ту, с которой открываются Discord и YouTube.
- **Flowseal 1.x и 2.x** — сборка скачивается и обновляется сама, пользовательские списки (`*-user.txt`) сохраняются.
- **Telegram-прокси** — встроенный tg-ws-proxy, подключение в Telegram одной кнопкой.
- **Надёжность** — перезапуск упавших процессов, периодическая проверка доступности с уведомлением.
- **Автозапуск с Windows** — сразу с правами администратора, без запроса UAC.
- **Автообновление панели** — подписанные обновления из GitHub Releases.
- Game Filter, IPSet, журнал работы, светлая и тёмная тема.

## Установка

1. Скачай `Zapret Panel_*_x64-setup.exe` из [Releases](https://github.com/kusehsup/zapret-panel/releases/latest) и установи.
2. Запусти панель и нажми **«Перезапустить от администратора»** — без прав zapret не может перехватывать трафик.
3. Нажми **«Подобрать автоматически»**: панель найдёт рабочую стратегию и включит её.

Flowseal и tg-ws-proxy скачиваются при первом запуске. Данные лежат рядом с программой: `%LOCALAPPDATA%\Zapret Panel\vendor`.

### Telegram

Раздел **Telegram** → **«Подключить в Telegram»** откроет ссылку `tg://proxy` — Telegram сам предложит добавить прокси. Вручную: тип MTProto, адрес, порт и secret — из того же раздела.

### Если что-то не работает

- **Журнал** в панели показывает вывод winws и результаты проверок.
- **Настройки → Логи панели** — файлы логов, их стоит приложить к issue.
- Антивирус может ругаться на WinDivert — это драйвер перехвата трафика из сборки Flowseal.

## Разработка

Нужны Node.js (LTS), Rust (rustup, stable) и Visual Studio Build Tools (MSVC).

```bash
npm install
npm run tauri:dev     # dev-режим; данные — в ./vendor
npm run tauri:build   # установщик в src-tauri/target/release/bundle/
```

Проверки (то же запускает CI на каждый PR):

```bash
npm run lint && npm run build
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Тест `real_builds` проверяет разбор настоящих сборок Flowseal и по умолчанию пропускается:
`ZP_FLOWSEAL_DIRS="C:\path\to\zapret-1.x;C:\path\to\zapret-2.x" cargo test -- --ignored`.

### Устройство

- `src-tauri/src/flowseal.rs` — разбор `.bat` стратегий Flowseal и сборка команды запуска winws/winws2.
- `process.rs`, `tg.rs` — запуск и остановка zapret и tg-ws-proxy.
- `probe.rs` — автотест, `monitor.rs` — watchdog и проверки доступности.
- `update.rs` — обновление Flowseal через временную папку с откатом.
- `src/` — интерфейс на React + Tailwind, состояние в `src/store.ts`.

### Релиз

1. В секретах репозитория должны быть `TAURI_SIGNING_PRIVATE_KEY` (содержимое `~/.tauri/zapret-panel.key`) и `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
2. Подними версию в `package.json`, `src-tauri/Cargo.toml` и `src-tauri/tauri.conf.json`, обнови `.github/release-notes.md`.
3. Запушь тег: `git tag v1.0.1 && git push origin v1.0.1`.
4. GitHub Actions прогонит CI, соберёт установщик и `latest.json` и опубликует релиз — установленные панели предложат обновиться.

Приватный ключ подписи не коммить. Если он потерян, установленные копии перестанут получать обновления.

## Важно

- Это оболочка над официальными сборками Flowseal и bol-van/zapret, а не собственный DPI-движок.
- Скачивай панель только из Releases этого репозитория.
