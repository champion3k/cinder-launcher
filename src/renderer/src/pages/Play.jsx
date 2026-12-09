import { useEffect, useRef } from 'react'
import { Icon } from '../components/Icons.jsx'

const LOADER_NAMES = {
  vanilla: 'Vanilla',
  fabric: 'Fabric',
  forge: 'Forge',
  neoforge: 'NeoForge',
  quilt: 'Quilt',
  horizon: 'Horizon'
}

export default function Play({
  instance,
  account,
  settings,
  busy,
  progress,
  logs,
  onPlay,
  onStop,
  onInstall,
  onOpenFolder,
  onNavigate
}) {
  const logRef = useRef(null)

  useEffect(() => {
    const el = logRef.current
    if (el) el.scrollTop = el.scrollHeight
  }, [logs])

  if (!instance) {
    return (
      <div className="page">
        <div className="empty-hero">
          <div className="empty-watermark">R</div>
          <h1>Пора собрать первую сборку</h1>
          <p>
            Выберите версию Minecraft и загрузчик. Лаунчер сам скачает игру, Java и моды.
          </p>
          <button className="btn btn-primary btn-lg" onClick={() => onNavigate('instances')}>
            <Icon name="plus" size={18} /> Создать сборку
          </button>
        </div>
      </div>
    )
  }

  const running = busy === 'running'
  const installing = busy === 'install'
  const launching = busy === 'launch'
  const percent =
    progress && progress.total > 0
      ? Math.max(0, Math.min(100, Math.round((progress.progress / progress.total) * 100)))
      : null

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <div className="eyebrow">Активная сборка</div>
          <h1 className="page-title">{instance.name}</h1>
        </div>
        <div className="head-actions">
          <button className="btn btn-ghost" onClick={() => onOpenFolder(instance.id)}>
            <Icon name="folder" size={16} /> Папка сборки
          </button>
        </div>
      </header>

      {!account && (
        <div className="banner banner-warn">
          <Icon name="user" size={18} />
          <div>
            <strong>Аккаунт не выбран.</strong> Добавьте оффлайн-ник или войдите через Microsoft,
            иначе Minecraft не запустится.
          </div>
          <button className="btn btn-sm" onClick={() => onNavigate('accounts')}>
            Добавить
          </button>
        </div>
      )}

      <div className="play-grid">
        <section className="hero-card">
          <div className="hero-bg" />
          <div className="hero-content">
            <div className="hero-badges">
              <span className="badge badge-rust">{instance.mcVersion}</span>
              <span className="badge">{LOADER_NAMES[instance.loader] || instance.loader}</span>
              {instance.loaderVersion && (
                <span className="badge badge-dim">{instance.loaderVersion}</span>
              )}
              {!instance.installed && <span className="badge badge-warn">не установлена</span>}
            </div>

            <div className="hero-logo">
              <span className="hero-letter">R</span>
              <span className="hero-scan" />
            </div>

            <div className="hero-meta">
              <div>
                <small>{instance.loader === 'horizon' ? 'Движок' : 'Память'}</small>
                <strong>{instance.loader === 'horizon' ? 'Horizon · Rust' : `${instance.memoryMb} МБ`}</strong>
              </div>
              <div>
                <small>Аккаунт</small>
                <strong>{account ? account.name : 'не выбран'}</strong>
              </div>
              <div>
                <small>Последний запуск</small>
                <strong>{formatDate(instance.lastPlayed)}</strong>
              </div>
            </div>

            <div className="hero-action">
              {running ? (
                <button className="btn btn-danger btn-play" onClick={() => onStop(instance.id)}>
                  <Icon name="stop" size={20} /> ОСТАНОВИТЬ
                </button>
              ) : (
                <button
                  className="btn btn-primary btn-play"
                  disabled={installing || launching || !account}
                  onClick={() => onPlay(instance.id)}
                >
                  <Icon name="play" size={20} />
                  {installing ? 'УСТАНОВКА…' : launching ? 'ЗАПУСК…' : 'ИГРАТЬ'}
                </button>
              )}
              {!instance.installed && !running && !installing && (
                <button className="btn btn-ghost" onClick={() => onInstall(instance.id)}>
                  <Icon name="download" size={16} /> Только установить
                </button>
              )}
            </div>

            {(installing || launching) && (
              <div className="progress-block">
                <div className="progress-line">
                  <span>{progress?.stage || (launching ? 'Подготовка запуска' : 'Подготовка')}</span>
                  {percent !== null && <span className="mono">{percent}%</span>}
                </div>
                <div className={'progress-bar' + (percent === null ? ' indeterminate' : '')}>
                  <span style={percent !== null ? { width: percent + '%' } : undefined} />
                </div>
              </div>
            )}
          </div>
        </section>

        <section className="console-card">
          <div className="console-head">
            <span className="dot dot-rust" />
            <span>Консоль</span>
            <span className="console-hint">{running ? 'игра запущена' : 'ожидание'}</span>
          </div>
          <div className="console-body" ref={logRef}>
            {logs.length === 0 ? (
              <div className="console-empty">
                Здесь появятся сообщения установки и лог игры.
              </div>
            ) : (
              logs.map((line, i) => (
                <div className="console-line" key={i}>
                  {line}
                </div>
              ))
            )}
          </div>
        </section>
      </div>

      <div className="quick-row">
        <QuickCard
          icon="layers"
          title="Сменить сборку"
          text="Версии, загрузчики, память"
          onClick={() => onNavigate('instances')}
        />
        <QuickCard
          icon="puzzle"
          title="Моды"
          text={
            instance.loader === 'horizon'
              ? 'Java-моды для Horizon не подходят'
              : 'Каталог Modrinth под эту сборку'
          }
          onClick={() => onNavigate('mods')}
        />
        <QuickCard
          icon="settings"
          title={instance.loader === 'horizon' ? 'Java для Horizon' : 'Java и память'}
          text={
            instance.loader === 'horizon'
              ? 'JDK 25 нужен только для подготовки'
              : settings?.javaPath
                ? 'Своя Java выбрана'
                : 'Автопоиск и установка Java'
          }
          onClick={() => onNavigate('settings')}
        />
      </div>
    </div>
  )
}

function QuickCard({ icon, title, text, onClick }) {
  return (
    <button className="quick-card" onClick={onClick}>
      <span className="quick-icon">
        <Icon name={icon} size={20} />
      </span>
      <span>
        <strong>{title}</strong>
        <small>{text}</small>
      </span>
      <Icon name="chevron" size={16} className="quick-arrow" />
    </button>
  )
}

function formatDate(value) {
  if (!value) return 'ещё не было'
  const date = new Date(value)
  if (Number.isNaN(date.getTime())) return 'ещё не было'
  return date.toLocaleString('ru-RU', {
    day: '2-digit',
    month: '2-digit',
    year: '2-digit',
    hour: '2-digit',
    minute: '2-digit'
  })
}
