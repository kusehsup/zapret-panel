# Zapret Panel

Личный UI-пульт над [Flowseal/zapret-discord-youtube](https://github.com/Flowseal/zapret-discord-youtube) и [Flowseal/tg-ws-proxy](https://github.com/Flowseal/tg-ws-proxy).

## Возможности

- Одна кнопка On/Off для zapret
- Автообновление стратегий с GitHub Releases Flowseal
- Автотест стратегий (Discord / YouTube) и автозапуск лучшей
- Встроенный **tg-ws-proxy** для Telegram Desktop
- Перезапуск от администратора из UI

## Установка

1. Скачай `.exe` из [Releases](../../releases/latest)
2. Запусти
3. Нажми **Admin** (нужно для WinDivert / winws)
4. Дождись автотеста — панель сама выберет рабочую стратегию

Flowseal и tg-ws-proxy скачиваются автоматически при первом запуске.

### Telegram Desktop

В панели блок **Telegram · tg-ws-proxy**:

- Type: **MTProto**
- Server / Port / Secret — из UI

## Разработка

Нужны: Node.js, Rust (rustup), Visual Studio Build Tools (MSVC).

```bash
npm install
npm run tauri:dev
npm run tauri:build
```

Сборка: `src-tauri/target/release/bundle/`

## Важно

- Это обёртка над официальными бинарями Flowseal / bol-van, не свой DPI-engine
- WinDivert может вызывать ложные срабатывания антивируса
- Скачивай только из этого репозитория / официальных релизов Flowseal
