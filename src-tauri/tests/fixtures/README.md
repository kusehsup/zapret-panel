# Фикстуры

Несколько `general*.bat` из официальных релизов
[Flowseal/zapret-discord-youtube](https://github.com/Flowseal/zapret-discord-youtube)
(1.10.1 и 2.0.0) — для тестов разбора команды запуска (`src/flowseal.rs`).
Файлы хранятся побайтно (`-text` в `.gitattributes`), чтобы тестировать и CRLF.

Проверка на полной распакованной сборке:

```powershell
$env:ZP_FLOWSEAL_DIRS = "C:\path\to\zapret-1.x;C:\path\to\zapret-2.x"
cargo test real_builds -- --ignored --nocapture
```
