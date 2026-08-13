# Zapret Panel

Личный UI-пульт над [Flowseal/zapret-discord-youtube](https://github.com/Flowseal/zapret-discord-youtube) и [Flowseal/tg-ws-proxy](https://github.com/Flowseal/tg-ws-proxy).

## Возможности

- Одна кнопка On/Off для zapret
- **Автообновление самой панели** с GitHub Releases
- Автообновление стратегий Flowseal
- Автотест стратегий (Discord / YouTube) и автозапуск лучшей
- Встроенный **tg-ws-proxy** для Telegram Desktop
- Перезапуск от администратора из UI

## Установка

1. Скачай **setup** `.exe` из [Releases](../../releases/latest) и установи
2. Запусти
3. Нажми **Admin** (нужно для WinDivert / winws)
4. Дождись автотеста — панель сама выберет рабочую стратегию

Дальше обновления панели ставятся из UI (блок **Zapret Panel** → Обновить).  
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

### Релиз с автообновлением

1. Секреты репозитория:
   - `TAURI_SIGNING_PRIVATE_KEY` — содержимое `~/.tauri/zapret-panel.key`
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — пустая строка (если ключ без пароля)
2. Подними версию в `package.json` и `src-tauri/tauri.conf.json` / `Cargo.toml`
3. Запушь тег: `git tag v0.2.0 && git push origin v0.2.0`
4. GitHub Actions соберёт NSIS + `latest.json` и опубликует Release

Ключ подписи уже сгенерирован локально; публичный ключ прописан в `tauri.conf.json`.  
**Не коммить приватный ключ.** Если ключ потерян — обновления для уже установленных сборок перестанут работать.

## Важно

- Это обёртка над официальными бинарями Flowseal / bol-van, не свой DPI-engine
- WinDivert может вызывать ложные срабатывания антивируса
- Скачивай только из этого репозитория / официальных релизов Flowseal
- Автообновление панели работает для **установленной** (NSIS) сборки
