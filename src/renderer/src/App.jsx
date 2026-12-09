import { useCallback, useEffect, useMemo, useState } from 'react'
import { Icon } from './components/Icons.jsx'
import Scene from './components/Scene.jsx'
import { appearanceStyle } from './theme.js'
import Home from './pages/Home.jsx'
import Search from './pages/Search.jsx'
import Instances from './pages/Instances.jsx'
import Mods from './pages/Mods.jsx'
import Bedrock from './pages/Bedrock.jsx'
import Skins from './pages/Skins.jsx'
import Gallery from './pages/Gallery.jsx'
import Stats from './pages/Stats.jsx'
import Servers from './pages/Servers.jsx'
import Accounts from './pages/Accounts.jsx'
import Settings from './pages/Settings.jsx'

const api = window.rust

const NAV = [
  { id: 'home', label: 'Главная', icon: 'home' },
  { id: 'search', label: 'Поиск', icon: 'search' },
  { id: 'instances', label: 'Библиотека', icon: 'layers' },
  { id: 'mods', label: 'Моды', icon: 'puzzle' },
  { id: 'bedrock', label: 'Bedrock', icon: 'bed' },
  { id: 'skins', label: 'Скины', icon: 'user' },
  { id: 'gallery', label: 'Скриншоты', icon: 'image' },
  { id: 'stats', label: 'Статистика', icon: 'chart' },
  { id: 'servers', label: 'Серверы', icon: 'server' }
]

export default function App() {
  const [page, setPage] = useState('home')
  const [settings, setSettings] = useState(null)
  const [accounts, setAccounts] = useState({ accounts: [], selected: null })
  const [instances, setInstances] = useState([])
  const [selectedId, setSelectedId] = useState(null)
  const [events, setEvents] = useState({})
  const [busy, setBusy] = useState({})
  const [toast, setToast] = useState(null)
  const [updateLatest, setUpdateLatest] = useState(null)
  const [maximized, setMaximized] = useState(false)
  const [appVersion, setAppVersion] = useState('2.6.0')
  const [ready, setReady] = useState(false)
  const [backgroundUrl, setBackgroundUrl] = useState(null)
  const [windowHidden, setWindowHidden] = useState(false)

  const selectedInstance = useMemo(
    () => instances.find((i) => i.id === selectedId) || null,
    [instances, selectedId]
  )
  const selectedAccount = useMemo(
    () => accounts.accounts.find((a) => a.id === accounts.selected) || null,
    [accounts]
  )
  const selectedEvents = events[selectedId] || {
    logs: [],
    progress: null,
    status: 'idle',
    sys: null
  }
  const selectedBusy = busy[selectedId] || null
  const anyRunning = Object.values(busy).some((state) => state === 'running')

  const notify = useCallback((text, kind = 'info') => {
    setToast({ text, kind, id: Date.now() })
  }, [])

  useEffect(() => {
    if (!toast) return
    const timer = setTimeout(() => setToast(null), 5200)
    return () => clearTimeout(timer)
  }, [toast])

  const refreshInstances = useCallback(async () => {
    const list = await api.instances.list()
    setInstances(list)
    return list
  }, [])

  const refreshAccounts = useCallback(async () => {
    const data = await api.accounts.list()
    setAccounts(data)
    return data
  }, [])

  useEffect(() => {
    let alive = true
    Promise.all([api.settings.get(), api.accounts.list(), api.instances.list(), api.app.info()])
      .then(([s, a, list, info]) => {
        if (!alive) return
        setSettings(s)
        setAccounts(a)
        setInstances(list)
        if (info?.version) setAppVersion(info.version)
        const stored = localStorage.getItem('rust.selectedInstance')
        const pick = list.find((i) => i.id === stored) || list[0]
        if (pick) setSelectedId(pick.id)
        setReady(true)
      })
      .catch((e) => {
        notify('Не удалось загрузить настройки: ' + e.message, 'error')
        setReady(true)
      })
    return () => {
      alive = false
    }
  }, [notify])

  useEffect(() => {
    if (selectedId) localStorage.setItem('rust.selectedInstance', selectedId)
  }, [selectedId])

  useEffect(() => {
    if (!settings?.bgImage) {
      setBackgroundUrl(null)
      return undefined
    }
    let alive = true
    window.rust.appearance
      .readBackground(settings.bgImage)
      .then((url) => {
        if (alive) setBackgroundUrl(url || null)
      })
      .catch(() => {})
    return () => {
      alive = false
    }
  }, [settings?.bgImage])

  useEffect(() => {
    const onVisibility = () => setWindowHidden(document.hidden)
    document.addEventListener('visibilitychange', onVisibility)
    return () => document.removeEventListener('visibilitychange', onVisibility)
  }, [])

  useEffect(() => {
    const off = api.win.onMaximized(setMaximized)
    api.win.isMaximized().then(setMaximized)
    return off
  }, [])

  useEffect(() => {
    if (!ready) return
    api.updates
      .check()
      .then((info) => {
        if (info?.available) {
          setUpdateLatest(info.latest)
          notify(`Доступно обновление ${info.latest}. Откройте настройки.`, 'warn')
        }
      })
      .catch(() => {})
  }, [ready, notify])

  useEffect(() => {
    if (!ready) return
    let alive = true
    api.versions
      .list()
      .then((data) => {
        if (!alive) return
        const notifyNew = settings?.notifyNew || {}
        const releases = data.versions.filter((v) => v.type === 'release')
        const snapshots = data.versions.filter((v) => v.type === 'snapshot')
        const seen = JSON.parse(localStorage.getItem('rust.seenVersions') || '{}')
        const next = { ...seen }
        if (notifyNew.releases !== false && releases.length) {
          const latestRelease = releases[0].id
          if (seen.release && seen.release !== latestRelease) {
            notify(`Новая версия Minecraft: ${latestRelease}`, 'info')
          }
          next.release = latestRelease
        }
        if (notifyNew.snapshots === true && snapshots.length) {
          const latestSnapshot = snapshots[0].id
          if (seen.snapshot && seen.snapshot !== latestSnapshot) {
            notify(`Новый снапшот Minecraft: ${latestSnapshot}`, 'info')
          }
          next.snapshot = latestSnapshot
        }
        localStorage.setItem('rust.seenVersions', JSON.stringify(next))
      })
      .catch(() => {})
    return () => {
      alive = false
    }
  }, [ready, notify, settings?.notifyNew])

  useEffect(() => {
    if (!ready) return
    let timer = null
    const onResize = () => {
      if (timer) clearTimeout(timer)
      timer = setTimeout(() => {
        const width = window.innerWidth
        const height = window.innerHeight
        if (width < 900 || height < 600) return
        api.settings
          .save({ launcherWidth: width, launcherHeight: height })
          .catch(() => {})
      }, 1200)
    }
    window.addEventListener('resize', onResize)
    return () => {
      window.removeEventListener('resize', onResize)
      if (timer) clearTimeout(timer)
    }
  }, [ready])

  useEffect(() => {
    const off = api.onLauncherEvent((payload) => {
      const { instanceId, type } = payload
      if (!instanceId) return
      if (type === 'log') {
        setEvents((prev) => {
          const cur = prev[instanceId] || { logs: [], progress: null, status: 'idle' }
          return {
            ...prev,
            [instanceId]: { ...cur, logs: [...cur.logs, payload.line].slice(-600) }
          }
        })
      } else if (type === 'progress') {
        setEvents((prev) => {
          const cur = prev[instanceId] || { logs: [], progress: null, status: 'idle' }
          return { ...prev, [instanceId]: { ...cur, progress: payload } }
        })
      } else if (type === 'sys') {
        setEvents((prev) => {
          const cur = prev[instanceId] || { logs: [], progress: null, status: 'idle' }
          return {
            ...prev,
            [instanceId]: { ...cur, sys: { cpu: payload.cpu, memory: payload.memory } }
          }
        })
      } else if (type === 'status') {
        if (payload.status === 'running') {
          setBusy((prev) => ({ ...prev, [instanceId]: 'running' }))
        } else {
          setBusy((prev) => ({ ...prev, [instanceId]: null }))
          setEvents((prev) => {
            const cur = prev[instanceId] || { logs: [], progress: null, status: 'idle' }
            return { ...prev, [instanceId]: { ...cur, progress: null, sys: null } }
          })
          refreshInstances().catch(() => {})
          if (payload.error) notify('Игра завершилась с ошибкой: ' + payload.error, 'error')
          else if (payload.code != null && payload.code !== 0) {
            notify(`Игра завершилась с кодом ${payload.code}. Подробности в консоли.`, 'warn')
          }
        }
      }
    })
    return off
  }, [notify, refreshInstances])

  const addLog = useCallback((id, line) => {
    setEvents((prev) => {
      const cur = prev[id] || { logs: [], progress: null, status: 'idle' }
      return { ...prev, [id]: { ...cur, logs: [...cur.logs, `[launcher] ${line}`].slice(-600) } }
    })
  }, [])

  const startInstall = useCallback(
    async (id) => {
      setBusy((prev) => ({ ...prev, [id]: 'install' }))
      addLog(id, 'Начинаю установку компонентов…')
      try {
        await api.game.install(id)
        await refreshInstances()
        addLog(id, 'Установка завершена.')
        notify('Сборка установлена', 'success')
        return true
      } catch (e) {
        const message = cleanError(e)
        addLog(id, 'ОШИБКА: ' + message)
        notify(message, 'error')
        return false
      } finally {
        setBusy((prev) => (prev[id] === 'install' ? { ...prev, [id]: null } : prev))
      }
    },
    [addLog, notify, refreshInstances]
  )

  const startPlay = useCallback(
    async (id, options = {}) => {
      const inst = instances.find((i) => i.id === id)
      if (!inst) return
      setSelectedId(id)
      setPage('home')
      if (!inst.installed) {
        const ok = await startInstall(id)
        if (!ok) return
      }
      setBusy((prev) => ({ ...prev, [id]: 'launch' }))
      addLog(id, options.server ? `Запуск на ${options.server.host}…` : 'Запуск игры…')
      try {
        await api.game.launch(id, options)
        await refreshInstances()
      } catch (e) {
        const message = cleanError(e)
        addLog(id, 'ОШИБКА: ' + message)
        notify(message, 'error')
        setBusy((prev) => ({ ...prev, [id]: null }))
      }
    },
    [addLog, instances, notify, refreshInstances, startInstall]
  )

  const stopGame = useCallback(
    async (id) => {
      await api.game.kill(id)
      addLog(id, 'Отправляю команду завершения игры…')
    },
    [addLog]
  )

  const createInstance = useCallback(
    async (input, installNow) => {
      const inst = await api.instances.create(input)
      await refreshInstances()
      setSelectedId(inst.id)
      if (installNow) {
        setPage('home')
        startInstall(inst.id)
      } else {
        notify('Сборка создана. Нажмите «Играть», чтобы установить её.', 'success')
      }
      return inst
    },
    [notify, refreshInstances, startInstall]
  )

  const deleteInstance = useCallback(
    async (id) => {
      const list = await api.instances.remove(id)
      setInstances(list)
      if (selectedId === id) setSelectedId(list[0]?.id || null)
      notify('Сборка удалена', 'success')
    },
    [notify, selectedId]
  )

  const updateInstance = useCallback(
    async (id, patch) => {
      const updated = await api.instances.update(id, patch)
      await refreshInstances()
      notify('Настройки сборки сохранены', 'success')
      return updated
    },
    [notify, refreshInstances]
  )

  const saveSettings = useCallback(
    async (patch) => {
      const next = await api.settings.save(patch)
      setSettings(next)
      notify('Настройки сохранены', 'success')
      return next
    },
    [notify]
  )

  const saveSettingsSilent = useCallback(async (patch) => {
    const next = await api.settings.save(patch)
    setSettings(next)
    return next
  }, [])

  const navItems = useMemo(
    () =>
      NAV.filter(
        (item) =>
          item.id === 'home' ||
          item.id === 'instances' ||
          settings?.navVisibility?.[item.id] !== false
      ),
    [settings?.navVisibility]
  )

  useEffect(() => {
    if (page === 'home' || page === 'instances' || page === 'settings' || page === 'accounts') return
    if (settings?.navVisibility?.[page] === false) setPage('home')
  }, [page, settings?.navVisibility])

  const handleImportedInstance = useCallback(
    async (instance) => {
      await refreshInstances()
      if (instance?.id) setSelectedId(instance.id)
      setPage('home')
    },
    [refreshInstances]
  )

  if (!ready) {
    return (
      <div className="boot">
        <div className="boot-mark">C</div>
        <div className="boot-text">CINDER LAUNCHER</div>
      </div>
    )
  }

  return (
    <div
      className={
        'app theme-' +
        (settings?.theme || 'cinder') +
        ' density-' +
        (settings?.density || 'normal') +
        ' style-' +
        (settings?.interfaceStyle || 'classic') +
        (settings?.reduceMotion ? ' reduce-motion' : '') +
        (backgroundUrl ? ' has-custom-bg' : '')
      }
      style={appearanceStyle(settings)}
    >
      {backgroundUrl ? (
        <div
          className="custom-bg"
          style={{
            backgroundImage: `url("${backgroundUrl}")`,
            filter: `brightness(${1 - (Number(settings?.bgDim ?? 45) / 100) * 0.75}) blur(${Number(
              settings?.bgBlur ?? 0
            )}px)`
          }}
        />
      ) : (
        <Scene
          theme={settings?.scene || settings?.theme || 'cinder'}
          reduceMotion={!!settings?.reduceMotion}
          paused={!!settings?.pauseInBackground && windowHidden}
        />
      )}

      <div className="titlebar" data-tauri-drag-region>
        <div className="titlebar-drag" data-tauri-drag-region>
          <span className="titlebar-mark">C</span>
          <span className="titlebar-name">CINDER LAUNCHER</span>
        </div>
        <div className="window-controls">
          <button className="win-btn" onClick={() => api.win.minimize()} aria-label="Свернуть">
            <Icon name="minus" size={14} />
          </button>
          <button className="win-btn" onClick={() => api.win.toggleMaximize()} aria-label="Развернуть">
            <Icon name={maximized ? 'restore' : 'maximize'} size={13} />
          </button>
          <button className="win-btn win-close" onClick={() => api.win.close()} aria-label="Закрыть">
            <Icon name="x" size={14} />
          </button>
        </div>
      </div>

      <div className="shell">
        <aside className="sidebar">
          <div className="brand">
            <div className="brand-logo">
              <span>C</span>
            </div>
            <div>
              <div className="brand-title">CINDER</div>
              <div className="brand-sub">LAUNCHER</div>
            </div>
          </div>

          <nav className="nav">
            {navItems.map((item) => (
              <button
                key={item.id}
                className={'nav-item nav-' + item.id + (page === item.id ? ' active' : '')}
                onClick={() => setPage(item.id)}
              >
                <span className="nav-tile">
                  <Icon name={item.icon} size={18} />
                </span>
                <span className="nav-label">{item.label}</span>
                {item.id === 'instances' && instances.length > 0 && (
                  <span className="nav-count">{instances.length}</span>
                )}
                {item.id === 'home' && anyRunning && <span className="nav-live" title="Игра запущена" />}
              </button>
            ))}
            <button
              className={'nav-item nav-settings' + (page === 'settings' ? ' active' : '')}
              onClick={() => setPage('settings')}
            >
              <span className="nav-tile">
                <Icon name="settings" size={18} />
              </span>
              <span className="nav-label">Настройки</span>
            </button>
          </nav>

          <div className="sidebar-foot">
            <button className="account-chip" onClick={() => setPage('accounts')}>
              {selectedAccount ? (
                <>
                  {selectedAccount && selectedAccount.type !== 'ely' ? (
                    <img
                      className="avatar avatar-sm"
                      src={`https://minotar.net/helm/${selectedAccount.uuid}/48.png`}
                      alt=""
                      onError={(e) => {
                        e.currentTarget.style.display = 'none'
                      }}
                    />
                  ) : selectedAccount ? (
                    <span className="avatar avatar-sm avatar-letter">
                      {selectedAccount.name.slice(0, 1).toUpperCase()}
                    </span>
                  ) : null}
                  <span className="account-chip-text">
                    <strong>{selectedAccount.name}</strong>
                    <small>{selectedAccount.type === 'msa' ? 'Microsoft' : 'Оффлайн'}</small>
                  </span>
                </>
              ) : (
                <span className="account-chip-text">
                  <strong>Нет аккаунта</strong>
                  <small>Добавить</small>
                </span>
              )}
              <Icon name="chevron" size={14} />
            </button>
            <button
              className="version-tag"
              onClick={() => {
                setPage('settings')
                if (updateLatest) {
                  notify(`Доступна версия ${updateLatest} — откройте раздел «Обновления»`, 'warn')
                }
              }}
              title={updateLatest ? `Доступно обновление: ${updateLatest}` : 'Версия лаунчера'}
            >
              v{appVersion} · личная сборка
              {updateLatest && <span className="version-dot" />}
            </button>
          </div>
        </aside>

        <main className={'content' + (page === 'home' ? ' home-content' : '')}>
          {page === 'home' && (
            <Home
              instance={selectedInstance}
              instances={instances}
              account={selectedAccount}
              busy={selectedBusy}
              progress={selectedEvents.progress}
              logs={selectedEvents.logs}
              sys={selectedEvents.sys}
              paused={!!settings?.pauseInBackground && windowHidden}
              onPlay={startPlay}
              onStop={stopGame}
              onOpenFolder={(id) => api.instances.openFolder(id)}
              onNavigate={setPage}
              onSelect={setSelectedId}
              notify={notify}
            />
          )}
          {page === 'search' && (
            <Search
              instances={instances}
              selectedId={selectedId}
              onSelect={setSelectedId}
              onInstanceCreated={handleImportedInstance}
              notify={notify}
            />
          )}
          {page === 'instances' && (
            <Instances
              instances={instances}
              selectedId={selectedId}
              busy={busy}
              settings={settings}
              defaultMemory={settings?.memoryMb || 4096}
              onSelect={setSelectedId}
              onCreate={createInstance}
              onUpdate={updateInstance}
              onDelete={deleteInstance}
              onPlay={startPlay}
              onOpenFolder={(id) => api.instances.openFolder(id)}
              notify={notify}
            />
          )}
          {page === 'mods' && (
            <Mods
              instances={instances}
              selectedId={selectedId}
              onSelect={setSelectedId}
              notify={notify}
            />
          )}
          {page === 'skins' && (
            <Skins
              accounts={accounts.accounts}
              selectedAccount={selectedAccount}
              onRefresh={refreshAccounts}
              onNavigate={setPage}
              notify={notify}
            />
          )}
          {page === 'gallery' && (
            <Gallery instances={instances} selectedId={selectedId} notify={notify} />
          )}
          {page === 'stats' && <Stats instances={instances} notify={notify} />}
          {page === 'bedrock' && <Bedrock notify={notify} />}
          {page === 'servers' && (
            <Servers
              instances={instances}
              selectedId={selectedId}
              onSelect={setSelectedId}
              onPlayServer={(id, server) => startPlay(id, { server })}
              notify={notify}
            />
          )}
          {page === 'accounts' && (
            <Accounts
              data={accounts}
              onRefresh={refreshAccounts}
              notify={notify}
              settings={settings}
              onNavigate={setPage}
            />
          )}
          {page === 'settings' && (
            <Settings
              settings={settings}
              onSave={saveSettings}
              onSaveSilent={saveSettingsSilent}
              backgroundUrl={backgroundUrl}
              notify={notify}
            />
          )}
        </main>
      </div>

      {toast && (
        <div className={'toast toast-' + toast.kind} key={toast.id}>
          <span className="toast-mark" />
          {toast.text}
          <button className="toast-close" onClick={() => setToast(null)}>
            <Icon name="x" size={12} />
          </button>
        </div>
      )}
    </div>
  )
}

function cleanError(error) {
  const raw = String(error?.message || error || 'Неизвестная ошибка')
  return raw.replace(/^Error invoking remote method '[^']+': (Error: )?/, '')
}
