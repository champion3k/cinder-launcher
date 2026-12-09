import { useEffect, useMemo, useState } from 'react'
import { Icon } from '../components/Icons.jsx'
import Modal from '../components/Modal.jsx'
import CharacterViewer from '../components/CharacterViewer.jsx'

const LOADER_NAMES = {
  vanilla: 'Vanilla',
  fabric: 'Fabric',
  forge: 'Forge',
  neoforge: 'NeoForge',
  quilt: 'Quilt',
  horizon: 'Horizon'
}

export default function Home({
  instance,
  instances,
  account,
  busy,
  progress,
  logs,
  sys,
  paused,
  onPlay,
  onStop,
  onOpenFolder,
  onNavigate,
  onSelect,
  notify
}) {
  const [stats, setStats] = useState(null)
  const [consoleOpen, setConsoleOpen] = useState(false)
  const [animation, setAnimation] = useState('idle')
  const [skinUrl, setSkinUrl] = useState(null)

  const recent = useMemo(
    () =>
      [...instances]
        .sort((a, b) => {
          const aa = a.lastPlayed || a.createdAt || ''
          const bb = b.lastPlayed || b.createdAt || ''
          return aa < bb ? 1 : -1
        })
        .slice(0, 4),
    [instances]
  )

  const current = instance || recent[0] || null
  const running = busy === 'running'
  const installing = busy === 'install'
  const launching = busy === 'launch'
  const percent =
    progress && progress.total > 0
      ? Math.max(0, Math.min(100, Math.round((progress.progress / progress.total) * 100)))
      : null

  useEffect(() => {
    if (!current) {
      setStats(null)
      return
    }
    let alive = true
    window.rust.stats
      .get(current.id)
      .then((value) => {
        if (alive) setStats(value)
      })
      .catch(() => {})
    return () => {
      alive = false
    }
  }, [current?.id, current?.lastPlayed, busy])

  useEffect(() => {
    if (!account) {
      setSkinUrl(null)
      return undefined
    }
    let alive = true
    window.rust.skins
      .texture(account.id)
      .then((value) => {
        if (alive && value?.url) setSkinUrl(value.url)
      })
      .catch(() => {
        if (alive) {
          const key = account.type === 'msa' ? account.uuid : encodeURIComponent(account.name)
          setSkinUrl(`https://minotar.net/skin/${key}`)
        }
      })
    return () => {
      alive = false
    }
  }, [account?.id])

  return (
    <div className="home">
      <header className="home-head">
        <div className="greeting">
          <small>{greetingText()}</small>
          <h1>{account?.name || 'CINDER LAUNCHER'}</h1>
          <div className="greeting-sub">
            {running ? (
              <>
                <span className="live-dot" /> В игре
                {sys?.cpu ? ` · CPU ${sys.cpu}%` : ''}
                {sys?.memory ? ` · ${(sys.memory / 1048576).toFixed(0)} МБ` : ''}
              </>
            ) : account ? (
              <>
                {account.type === 'msa' ? 'Microsoft' : 'Оффлайн'} ·{' '}
                {instances.length} {plural(instances.length, 'сборка', 'сборки', 'сборок')}
              </>
            ) : (
              'Добавьте аккаунт, чтобы начать'
            )}
          </div>
        </div>
        <div className="home-actions">
          <button className="glass-icon" title="Аккаунты" onClick={() => onNavigate('accounts')}>
            <Icon name="user" size={18} />
            {account && account.type !== 'ely' ? (
              <img
                src={`https://minotar.net/helm/${account.uuid}/64.png`}
                alt=""
                onError={(e) => {
                  e.currentTarget.style.display = 'none'
                }}
              />
            ) : null}
          </button>
          <button className="glass-icon" title="Настройки" onClick={() => onNavigate('settings')}>
            <Icon name="settings" size={18} />
          </button>
        </div>
      </header>

      <div className="home-body">
        <section className="home-stage">
          {current ? (
            <>
              <div className="home-avatar with-skin">
                {account ? (
                  <CharacterViewer
                    skin={skinUrl}
                    animation={animation}
                    paused={paused}
                    speed={animation === 'run' ? 1.6 : animation === 'walk' ? 1 : 1}
                  />
                ) : (
                  <div className="home-emblem">
                    {(account?.name || 'C').slice(0, 1).toUpperCase()}
                  </div>
                )}
              </div>
              <div className="home-nameplate">
                <span className="badge badge-rust">{current.mcVersion}</span>
                <span className="badge">{LOADER_NAMES[current.loader]}</span>
                <strong>{current.name}</strong>
              </div>
              {account && (
                <div className="home-anim">
                  {[
                    ['idle', 'Стойка'],
                    ['walk', 'Шаг'],
                    ['run', 'Бег'],
                    ['wave', 'Волна']
                  ].map(([id, label]) => (
                    <button
                      key={id}
                      className={animation === id ? 'active' : ''}
                      onClick={() => setAnimation(id)}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              )}
              {account && <div className="home-hint">Клик по голове — она потрясётся</div>}
            </>
          ) : (
            <div className="home-empty">
              <div className="home-emblem">C</div>
              <h2>Собери свою первую сборку</h2>
              <p>Vanilla, Fabric, NeoForge, Forge, Quilt или Horizon на Rust.</p>
              <button className="btn btn-primary btn-lg" onClick={() => onNavigate('instances')}>
                <Icon name="plus" size={18} /> Создать сборку
              </button>
            </div>
          )}
        </section>

        <aside className="continue-panel glass-panel">
          <div className="continue-head">
            <h3>Продолжить</h3>
            <button className="mini-link" onClick={() => onNavigate('instances')}>
              Все сборки
            </button>
          </div>
          {recent.length === 0 && (
            <div className="continue-empty">
              <span>Пока нет сборок.</span>
              <button className="mini-link" onClick={() => onNavigate('instances')}>
                Создать
              </button>
            </div>
          )}
          {recent.map((item) => {
            const state = item.id === current?.id ? busy : null
            return (
              <div
                className={'continue-row' + (item.id === current?.id ? ' active' : '')}
                key={item.id}
                onClick={() => onSelect(item.id)}
              >
                <div className="mini-mark">{item.name.slice(0, 1).toUpperCase()}</div>
                <div className="continue-main">
                  <strong>{item.name}</strong>
                  <small>
                    {LOADER_NAMES[item.loader]} · {item.mcVersion}
                  </small>
                </div>
                <button
                  className="continue-play"
                  title={item.installed ? 'Играть' : 'Установить'}
                  disabled={state === 'running' || state === 'install' || state === 'launch'}
                  onClick={(e) => {
                    e.stopPropagation()
                    onSelect(item.id)
                    onPlay(item.id)
                  }}
                >
                  <Icon name="play" size={13} />
                </button>
              </div>
            )
          })}
        </aside>
      </div>

      {current && (
        <footer className="last-game glass-panel">
          <div className="last-main">
            <div className="last-icon">
              <Icon name={current.loader === 'horizon' ? 'puzzle' : 'layers'} size={22} />
            </div>
            <div>
              <div className="last-eyebrow">Последняя игра</div>
              <div className="last-title">
                {current.name}
                {!current.installed && <span className="badge badge-warn">не установлена</span>}
              </div>
              <div className="last-meta">
                {LOADER_NAMES[current.loader]} · {current.mcVersion} ·{' '}
                {stats?.totalMs ? `всего ${formatDuration(stats.totalMs)}` : 'ещё не играли'} ·{' '}
                {relativeTime(current.lastPlayed)}
              </div>
            </div>
          </div>
          <div className="last-actions">
            <button className="btn btn-ghost" onClick={() => onOpenFolder(current.id)}>
              <Icon name="folder" size={16} /> Открыть
            </button>
            <button className="btn btn-ghost" onClick={() => setConsoleOpen(true)}>
              <Icon name="terminal" size={16} /> Консоль
            </button>
            {running ? (
              <button className="btn btn-danger" onClick={() => onStop(current.id)}>
                <Icon name="stop" size={16} /> Остановить
              </button>
            ) : (
              <button
                className="btn btn-primary"
                disabled={installing || launching || !account}
                onClick={() => onPlay(current.id)}
              >
                <Icon name="play" size={16} />
                {installing ? 'Установка…' : launching ? 'Запуск…' : current.installed ? 'Играть' : 'Установить'}
              </button>
            )}
          </div>
          {(installing || launching) && (
            <div className="last-progress">
              <div className="progress-line">
                <span>{progress?.stage || 'Подготовка'}</span>
                {percent !== null && <span className="mono">{percent}%</span>}
              </div>
              <div className={'progress-bar' + (percent === null ? ' indeterminate' : '')}>
                <span style={percent !== null ? { width: percent + '%' } : undefined} />
              </div>
            </div>
          )}
        </footer>
      )}

      {consoleOpen && (
        <Modal
          title="Консоль"
          subtitle={current ? `${current.name} · ${current.mcVersion}` : ''}
          onClose={() => setConsoleOpen(false)}
          width={900}
        >
          <div className="console-body modal-console">
            {logs.length === 0 ? (
              <div className="console-empty">Здесь появятся сообщения установки и лог игры.</div>
            ) : (
              logs.map((line, i) => (
                <div className="console-line" key={i}>
                  {line}
                </div>
              ))
            )}
          </div>
        </Modal>
      )}
    </div>
  )
}

function greetingText() {
  const hour = new Date().getHours()
  if (hour < 6) return 'Доброй ночи'
  if (hour < 12) return 'Доброе утро'
  if (hour < 18) return 'Добрый день'
  return 'Добрый вечер'
}

function formatDuration(ms) {
  if (!ms) return '0 сек'
  if (ms < 60000) return `${Math.max(1, Math.round(ms / 1000))} сек`
  const minutes = Math.floor(ms / 60000)
  if (minutes < 60) return `${minutes} мин`
  const hours = Math.floor(minutes / 60)
  const rest = minutes % 60
  return rest ? `${hours} ч ${rest} мин` : `${hours} ч`
}

function relativeTime(value) {
  if (!value) return 'ещё не запускали'
  const diff = Date.now() - new Date(value).getTime()
  const days = Math.floor(diff / 86400000)
  if (days <= 0) return 'сегодня'
  if (days === 1) return 'вчера'
  if (days < 30) return `${days} дн. назад`
  return new Date(value).toLocaleDateString('ru-RU')
}

function plural(n, one, few, many) {
  const mod10 = n % 10
  const mod100 = n % 100
  if (mod10 === 1 && mod100 !== 11) return one
  if (mod10 >= 2 && mod10 <= 4 && (mod100 < 10 || mod100 >= 20)) return few
  return many
}
