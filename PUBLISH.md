# Публикация на GitHub

Репозиторий выкладывается **после проверки владельцем**. План:

## 1. Создать репозиторий

На github.com → New repository → имя например `cinder-launcher`, Public, без README (он уже есть).

## 2. Инициализировать git и залить

```powershell
cd C:\Users\vladt\RustLauncher
git init
git add .
git commit -m "feat: CINDER LAUNCHER 2.6.0 — Rust/Tauri edition"
git branch -M main
git remote add origin https://github.com/<ВЛОГИН>/cinder-launcher.git
git push -u origin main
```

`.gitignore` уже исключает `node_modules/`, `out/`, `release/`, `src-tauri/target/`.

## 3. Топики (теги репозитория)

Settings → General → Topics:

```
minecraft, minecraft-launcher, rust, rust-minecraft, tauri, react,
modrinth, ely-by, bedrock, horizon, fabric, forge, neoforge, quilt,
discord-rpc, no-ads
```

## 4. Первый релиз

```powershell
git tag v2.6.0
git push origin v2.6.0
```

GitHub Actions (`.github/workflows/release.yml`) сам:

1. ставит Node 22 и Rust stable;
2. `npm ci && npm run build`;
3. генерирует `latest.json` (version, url, sha256, notes);
4. публикует релиз с `CINDER-LAUNCHER-Setup-<версия>_x64-setup.exe` и `latest.json`.

## 5. Проверить автообновление

В лаунчере: Настройки → Обновления → «GitHub репозиторий» = `<ВЛОГИН>/cinder-launcher`
→ «Проверить обновления». Должен найтись релиз v2.6.0 (доступен/недоступен по версии).

Следующий релиз: поднять `version` в `package.json` + `src-tauri/tauri.conf.json` (+ `Cargo.toml`),
закоммитить, тег `v2.6.1`, push тега.

## SmartScreen

Установщик не подписан. Варианты:

- оставить как есть (пользователь жмёт «Подробнее → Выполнить в любом случае»);
- подписать сертификатом Code Signing: env `TAURI_SIGNING_PRIVATE_KEY` не нужен —
  подписывать `signtool sign /fd SHA256 /tr <timestamp> /td SHA256 setup.exe` в конце workflow.
