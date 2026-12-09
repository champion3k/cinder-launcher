<p align="center">
  <img src="build/icon.png" width="96" alt="CINDER LAUNCHER" />
</p>

<h1 align="center">CINDER LAUNCHER</h1>

<p align="center">
  Персональный лаунчер Minecraft для Windows x64: <b>Rust (Tauri 2) + React</b>.<br/>
  Java Edition (Vanilla, Fabric, Forge, NeoForge, Quilt, Horizon 26.3), Bedrock Edition,<br/>
  Modrinth, аккаунты Microsoft / Ely.by / офлайн, скины, серверы, бэкапы, Discord RPC.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%2F11%20x64-0078D4?logo=windows11&logoColor=white" alt="Windows x64" />
  <img src="https://img.shields.io/badge/Linux-x64-FCC624?logo=linux&logoColor=black" alt="Linux x64" />
  <img src="https://img.shields.io/badge/Rust-1.92%2B-DEA584?logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white" alt="Tauri" />
  <img src="https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black" alt="React" />
  <img src="https://img.shields.io/badge/установщик-4.6%20МБ-5FB87A" alt="installer size" />
  <img src="https://img.shields.io/badge/холодный%20старт-~0.3%20с-E2591F" alt="cold start" />
  <img src="https://img.shields.io/badge/лицензия-MIT-5FB87A" alt="MIT" />
  <img src="https://img.shields.io/github/downloads/champion3k/cinder-launcher/total?label=%D1%81%D0%BA%D0%B0%D1%87%D0%B8%D0%B2%D0%B0%D0%BD%D0%B8%D0%B9&color=E2591F&logo=github" alt="downloads" />
</p>

<p align="center">
  <a href="https://github.com/champion3k/cinder-launcher/releases/latest">
    <img src="https://img.shields.io/badge/Скачать-CINDER%20LAUNCHER%202.6.0-E2591F?style=for-the-badge&logo=windows11&logoColor=white" alt="Скачать" />
  </a>
  <img src="https://img.shields.io/github/v/release/champion3k/cinder-launcher?label=%D0%B2%D0%B5%D1%80%D1%81%D0%B8%D1%8F&color=5FB87A" alt="версия" />
  <img src="https://img.shields.io/github/downloads/champion3k/cinder-launcher/latest/total?label=%D1%81%D0%BA%D0%B0%D1%87%D0%B8%D0%B2%D0%B0%D0%BD%D0%B8%D0%B9%20%D0%BF%D0%BE%D1%81%D0%BB%D0%B5%D0%B4%D0%BD%D0%B5%D0%B9" alt="downloads latest" />
</p>

<p align="center">
  <b>Теги / topics:</b>
  <code>minecraft</code>
  <code>minecraft-launcher</code>
  <code>rust</code>
  <code>rust-minecraft</code>
  <code>tauri</code>
  <code>react</code>
  <code>modrinth</code>
  <code>ely-by</code>
  <code>bedrock</code>
  <code>horizon</code>
  <code>fabric</code>
  <code>forge</code>
  <code>neoforge</code>
  <code>quilt</code>
  <code>discord-rpc</code>
  <code>no-ads</code>
</p>

---

## Скриншоты

| Главная | Поиск Modrinth |
| --- | --- |
| ![Главная](docs/screenshots/home.png) | ![Поиск](docs/screenshots/search.png) |

| Настройки | Bedrock |
| --- | --- |
| ![Настройки](docs/screenshots/settings.png) | ![Bedrock](docs/screenshots/bedrock.png) |

| Аккаунты (Microsoft / Ely.by / офлайн) | Установщик |
| --- | --- |
| ![Аккаунты](docs/screenshots/accounts.png) | ![Установщик](docs/installer-demo.png) |

## Возможности

- **Java Edition**: Vanilla, Fabric, Forge, NeoForge, Quilt — установка и запуск целиком на Rust (версии, библиотеки, ресурсы, нативы, Java от Mojang/Temurin);
- **Horizon 26.3**: проверка Ed25519-подписи сборки, фиксированные хэши Minecraft, подготовка ресурсов и запуск;
- **Bedrock Edition**: запуск установленной игры (`minecraft://`), добавление серверов, установка из `.appx`;
- **Modrinth**: поиск, категории, карточки проектов, установка модов/ресурспаков/шейдеров и `.mrpack`-модпаков;
- **Аккаунты**: Microsoft (device code), **Ely.by** (authlib-injector), офлайн-ники;
- **Скины и плащи**: профиль Microsoft, офлайн-скины, 3D-просмотр с вращением;
- **Серверы**: Minecraft Server List Ping, добавление и мониторинг;
- **Статистика**: время игры, сессии, графики по дням;
- **Бэкапы миров**: ZIP до запуска, восстановление, ротация;
- **Discord Rich Presence** и автообновление через GitHub Releases;
- **Оформление**: темы (акцент и цвета), отдельный пункт «Фоны» — 6 анимированных пиксельных сцен (Осень, Зима, Лето, Вечер, Ночь, Полдень) или своя картинка, «жидкое стекло», плотность, масштаб 80–130 %;
- **Настройки запуска**: размер окна игры и лаунчера, авто-память (¼ ОЗУ), выбор видеокарты, действие при запуске игры, журнал событий, полная команда, анализ крашей, фильтры списка версий;
- **Интеграция с ОС**: трей, автозапуск, single instance, сворачивание в трей.

## Установка

Готовые файлы — в [Releases](https://github.com/champion3k/cinder-launcher/releases/latest).

**Windows 10/11 x64** (≈4,6 МБ):

- `CINDER LAUNCHER_2.6.0_x64-setup.exe` — установщик, ставится в `%LOCALAPPDATA%\CINDER LAUNCHER`;
- `CINDER LAUNCHER 2.6.0 portable.exe` — портативная версия;
- WebView2 в Windows 11 уже есть, в Windows 10 установщик его скачает;
- установщик не подписан — SmartScreen предупредит;
- данные живут в `%APPDATA%\CINDER LAUNCHER` и совместимы между версиями.

**Linux x64** (Arch, Ubuntu 22.04+):

- `cinder-launcher-2.6.0-linux-x86_64.tar.gz` — бинарник, `.desktop` и иконка;
- `.AppImage`, `.deb`, `.rpm` — из релиза;
- данные живут в `$XDG_DATA_HOME/CINDER LAUNCHER` (обычно `~/.local/share/CINDER LAUNCHER`).

### Arch Linux

```bash
git clone https://github.com/champion3k/cinder-launcher.git
cd cinder-launcher/packaging/arch
makepkg -si
```

PKGBUILD `cinder-launcher-bin` ставит бинарник, меню, иконку и зависимости: `webkit2gtk-4.1`, `gtk3`, `libayatana-appindicator`.

Вручную из релиза:

```bash
tar -xzf cinder-launcher-2.6.0-linux-x86_64.tar.gz
sudo install -Dm755 cinder-launcher /usr/bin/cinder-launcher
sudo install -Dm644 cinder-launcher.desktop /usr/share/applications/cinder-launcher.desktop
sudo install -Dm644 cinder-launcher.png /usr/share/icons/hicolor/512x512/apps/cinder-launcher.png
```

Ограничения Linux-сборки: Bedrock Edition и Horizon-сборки доступны только на Windows; Discord Rich Presence пока не подключён; токены аккаунтов лежат в файле с правами `600`, но без системного шифрования (на Windows — DPAPI).

## Сборка из исходников

Нужны Node.js 20+, Rust 1.92+, WebView2 (Windows) или WebKitGTK 4.1 (Linux).

```powershell
npm ci
npm run dev      # tauri dev
npm run build    # release + NSIS
```

Linux: `npm run build` собирает `.deb`, `.AppImage` и `.rpm` (конфиг `src-tauri/tauri.linux.conf.json`).

## Аккаунты

| Тип | Как работает |
| --- | --- |
| Microsoft | вход по коду устройства (нужен свой Azure Client ID), refresh-токен в DPAPI (Windows) или в файле с правами `600` (Linux) |
| Ely.by | логин/пароль, сессия через [authlib-injector](https://github.com/yushijinhun/authlib-injector) на `authserver.ely.by`, токен хранится так же, пароль не хранится |
| Оффлайн | ник, UUID по правилам `OfflinePlayer:` |

## Обновления лаунчера

В настройках → «Обновления»:

- **GitHub репозиторий** (`owner/repo`) — лаунчер читает последний релиз:
  приоритет у файла `latest.json` (`version`, `url`, `sha256`, `notes`), иначе — `.exe`-установщик из релиза (SHA-256 берётся из поля `digest` GitHub API);
- **HTTPS-фид** — произвольный JSON того же формата.

Найденное обновление подсвечивается точкой у версии в меню; клик по версии открывает «Обновления».

## Телеметрия

**Телеметрии нет.** Лаунчер не отправляет данные, не считает аналитику и не встраивает рекламу.
Исходящие запросы только к:

`piston-meta.mojang.com`, `resources.download.minecraft.net`, `libraries.minecraft.net`,
`meta.fabricmc.net`, `meta.quiltmc.org`, `maven.minecraftforge.net`, `maven.neoforged.net`,
`api.modrinth.com`, `authserver.ely.by`, `github.com` / `api.github.com`, `api.adoptium.net`,
`launchermeta.mojang.com`, `horizon-mirror.nikitagrimm.de`, `dl.playhorizon.dev`.

## Производительность

Замеры на той же машине (Windows 11, RTX 5070, NVMe), метод — «процесс запущен → окно с заголовком»:

| Метрика | Значение |
| --- | --- |
| Установщик | **4,6 МБ** (ранее Electron-сборка — 119 МБ) |
| Холодный старт до окна | **0,25–0,30 с** (медиана 3 запусков) |
| RAM: нативный процесс | ~28 МБ |
| RAM: весь лаунчер (WebView2 + UI) | ~0,38–0,42 ГБ |
| Скачивание ресурсов | параллельно, 8 потоков, с проверкой SHA-1 |
| Установка модпака (48 модов, Fabulously Optimized) | ~13 с |

Старт и запуск игры — те же официальные пакеты Mojang, что качает любой лаунчер; разница только в надстройке.

## Сравнение с популярными лаунчерами

Данные по конкурентам — из открытых описаний; цифры RAM/старта ориентировочные.

| | **CINDER LAUNCHER** | TLauncher | MultiMC/Prism | ATLauncher |
| --- | --- | --- | --- | --- |
| Ядро | Rust + WebView2 | Java | Java | Java |
| Установщик | ~4,6 МБ | десятки МБ + Java | десятки МБ + Java | десятки МБ + Java |
| Холодный старт | ~0,3 с | ~1–3 с | ~1–3 с | ~1–3 с |
| Реклама | нет | есть | нет | нет |
| Исходники | открытые | закрытые | открытые | открытые |
| Официальные версии | да | да | да | да |
| Загрузчики | Fabric/Forge/NeoForge/Quilt | Fabric/Forge/Quilt/TL | Fabric/Forge/NeoForge/Quilt | Fabric/Forge/NeoForge/Quilt |
| Modrinth | поиск, карточки, `.mrpack` | свой каталог | Modrinth/CurseForge | CurseForge |
| Ely.by | да (authlib-injector) | да | нет | нет |
| Horizon 26.3 | да | нет | нет | нет |
| Bedrock (запуск/серверы) | да | нет | нет | нет |
| Бэкапы миров | да | нет | частично | частично |
| Discord RPC | да | нет | нет | нет |
| Автообновление | GitHub Releases + SHA-256 | свой канал | само | само |

## Roadmap

- [ ] подпись установщика (убрать SmartScreen);
- [ ] загрузка Bedrock напрямую через Xbox GDK-канал;
- [ ] страница «Скины»: загрузка на Ely.by;
- [ ] импорт настроек между сборками.

## Публикация на GitHub

Пошагово — в [PUBLISH.md](PUBLISH.md). Репозиторий выкладывается только после проверки владельцем.

## Структура

- `src/renderer` — React UI;
- `src-tauri` — Rust-бэкенд (все сетевые, игровые и файловые операции);
- `rust/` — карта переноса, ADR, handoff;
- `docs/screenshots` — скриншоты интерфейса;
- `build/` — исходные иконки и брендинг установщика.

## Лицензия

[MIT](LICENSE) © 2026 vladt. Проект не связан с Mojang Studios и Microsoft. Minecraft — товарный знак Mojang Studios.
