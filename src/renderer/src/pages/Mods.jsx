import { useEffect, useState } from 'react'
import { Icon } from '../components/Icons.jsx'
import HorizonMods from '../components/HorizonMods.jsx'

const LOADER_NAMES = {
  vanilla: 'Vanilla',
  fabric: 'Fabric',
  forge: 'Forge',
  neoforge: 'NeoForge',
  quilt: 'Quilt',
  horizon: 'Horizon'
}

export default function Mods({ instances, selectedId, onSelect, notify }) {
  const instance = instances.find((i) => i.id === selectedId) || null
  const [tab, setTab] = useState('catalog')
  const [query, setQuery] = useState('')
  const [results, setResults] = useState([])
  const [total, setTotal] = useState(0)
  const [offset, setOffset] = useState(0)
  const [loading, setLoading] = useState(false)
  const [installing, setInstalling] = useState(null)
  const [installed, setInstalled] = useState([])
  const [installedProjects, setInstalledProjects] = useState(new Set())
  const [updates, setUpdates] = useState([])
  const [checkingUpdates, setCheckingUpdates] = useState(false)
  const [updating, setUpdating] = useState(false)

  useEffect(() => {
    if (!instance) return
    let alive = true
    window.rust.mods
      .list(instance.id)
      .then((list) => {
        if (!alive) return
        setInstalled(list)
        setInstalledProjects(new Set(list.map((m) => m.projectId).filter(Boolean)))
      })
      .catch(() => {})
    return () => {
      alive = false
    }
  }, [instance?.id])

  useEffect(() => {
    setResults([])
    setOffset(0)
    setTotal(0)
  }, [instance?.id])

  async function search(nextOffset = 0) {
    if (!instance) return
    setLoading(true)
    try {
      const data = await window.rust.mods.search({
        instanceId: instance.id,
        query,
        offset: nextOffset,
        limit: 20
      })
      setResults((prev) => (nextOffset === 0 ? data.hits : [...prev, ...data.hits]))
      setOffset(nextOffset)
      setTotal(data.total)
      setTab('catalog')
    } catch (e) {
      notify(e.message, 'error')
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    if (instance && results.length === 0 && !loading) search(0)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [instance?.id])

  async function install(project) {
    setInstalling(project.id)
    try {
      const mod = await window.rust.mods.install(instance.id, project.id)
      notify(`Установлено: ${mod?.title || project.title}`, 'success')
      const list = await window.rust.mods.list(instance.id)
      setInstalled(list)
      setInstalledProjects(new Set(list.map((m) => m.projectId).filter(Boolean)))
    } catch (e) {
      notify(e.message, 'error')
    } finally {
      setInstalling(null)
    }
  }

  async function remove(filename) {
    try {
      const list = await window.rust.mods.remove(instance.id, filename)
      setInstalled(list)
      setInstalledProjects(new Set(list.map((m) => m.projectId).filter(Boolean)))
      notify('Мод удалён', 'success')
    } catch (e) {
      notify(e.message, 'error')
    }
  }

  async function checkUpdates() {
    setCheckingUpdates(true)
    try {
      const list = await window.rust.mods.checkUpdates(instance.id)
      setUpdates(list)
      notify(
        list.length ? `Доступно обновлений: ${list.length}` : 'Все моды актуальны',
        list.length ? 'warn' : 'success'
      )
    } catch (e) {
      notify(e.message, 'error')
    } finally {
      setCheckingUpdates(false)
    }
  }

  async function updateAll() {
    setUpdating(true)
    try {
      await window.rust.mods.updateAll(instance.id, updates)
      setUpdates([])
      const list = await window.rust.mods.list(instance.id)
      setInstalled(list)
      notify('Моды обновлены', 'success')
    } catch (e) {
      notify(e.message, 'error')
    } finally {
      setUpdating(false)
    }
  }

  if (!instances.length) {
    return (
      <div className="page">
        <header className="page-head">
          <div>
            <div className="eyebrow">Modrinth</div>
            <h1 className="page-title">Моды</h1>
          </div>
        </header>
        <div className="empty-panel">
          <h2>Сначала нужна сборка</h2>
          <p>Создайте сборку с Fabric, Forge, NeoForge или Quilt — и ставьте моды в один клик.</p>
        </div>
      </div>
    )
  }

  if (instance?.loader === 'horizon') {
    return (
      <HorizonMods
        instance={instance}
        instances={instances}
        selectedId={selectedId}
        onSelect={onSelect}
        notify={notify}
      />
    )
  }

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <div className="eyebrow">Каталог Modrinth</div>
          <h1 className="page-title">Моды</h1>
          <p className="page-sub">
            Фильтр уже настроен на {instance.mcVersion} и {LOADER_NAMES[instance.loader] || instance.loader}.
            Файлы кладутся в папку выбранной сборки.
          </p>
        </div>
        <label className="select-inline">
          <span>Сборка</span>
          <select value={selectedId || ''} onChange={(e) => onSelect(e.target.value)}>
            {instances.map((i) => (
              <option key={i.id} value={i.id}>
                {i.name} · {i.mcVersion}
              </option>
            ))}
          </select>
        </label>
      </header>

      <div className="toolbar">
        <div className="tabs">
          <button className={'tab' + (tab === 'catalog' ? ' active' : '')} onClick={() => setTab('catalog')}>
            Каталог
          </button>
          <button
            className={'tab' + (tab === 'installed' ? ' active' : '')}
            onClick={() => setTab('installed')}
          >
            Установленные <span className="tab-count">{installed.length}</span>
          </button>
        </div>
        {tab === 'catalog' && (
          <form
            className="search"
            onSubmit={(e) => {
              e.preventDefault()
              search(0)
            }}
          >
            <Icon name="search" size={16} />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Sodium, JEI, Create…"
            />
            <button className="btn btn-sm" type="submit" disabled={loading}>
              {loading ? 'Поиск…' : 'Найти'}
            </button>
          </form>
        )}
      </div>

      {tab === 'catalog' && (
        <>
          {instance.loader === 'vanilla' && (
            <div className="banner banner-warn">
              <Icon name="shield" size={18} />
              <div>
                Сборка на Vanilla: моды из каталога не заработают без загрузчика. Создайте сборку с
                Fabric или NeoForge.
              </div>
            </div>
          )}
          <div className="mod-list">
            {results.map((hit) => {
              const isInstalled = installedProjects.has(hit.id)
              return (
                <article className="mod-row" key={hit.id}>
                  <div className="mod-icon">
                    {hit.icon ? (
                      <img src={hit.icon} alt="" loading="lazy" />
                    ) : (
                      <Icon name="puzzle" size={22} />
                    )}
                  </div>
                  <div className="mod-main">
                    <div className="mod-title-line">
                      <h3>{hit.title}</h3>
                      <span className="mod-author">by {hit.author}</span>
                    </div>
                    <p>{hit.description}</p>
                    <div className="mod-meta">
                      <span>{formatNumber(hit.downloads)} скачиваний</span>
                      {hit.categories.slice(0, 3).map((c) => (
                        <span className="badge badge-dim" key={c}>
                          {c}
                        </span>
                      ))}
                    </div>
                  </div>
                  <button
                    className={'btn btn-sm ' + (isInstalled ? 'btn-ghost' : 'btn-primary')}
                    disabled={installing === hit.id}
                    onClick={() => install(hit)}
                  >
                    {installing === hit.id ? (
                      'Установка…'
                    ) : isInstalled ? (
                      <>
                        <Icon name="check" size={14} /> Обновить
                      </>
                    ) : (
                      <>
                        <Icon name="download" size={14} /> Установить
                      </>
                    )}
                  </button>
                </article>
              )
            })}
            {!loading && results.length === 0 && (
              <div className="empty-inline">Ничего не найдено. Попробуйте другой запрос.</div>
            )}
          </div>
          {results.length > 0 && results.length < total && (
            <div className="load-more">
              <button className="btn btn-ghost" onClick={() => search(offset + 20)} disabled={loading}>
                {loading ? 'Загрузка…' : `Показать ещё (${total - results.length})`}
              </button>
            </div>
          )}
        </>
      )}

      {tab === 'installed' && (
        <>
          <div className="installed-toolbar">
            <button className="btn btn-sm btn-ghost" onClick={checkUpdates} disabled={checkingUpdates || updating}>
              <Icon name="refresh" size={14} /> {checkingUpdates ? 'Проверка…' : 'Проверить обновления'}
            </button>
            {updates.length > 0 && (
              <button className="btn btn-sm btn-primary" onClick={updateAll} disabled={updating}>
                <Icon name="download" size={14} />{' '}
                {updating ? 'Обновление…' : `Обновить всё (${updates.length})`}
              </button>
            )}
          </div>
          <div className="mod-list">
            {installed.length === 0 && (
              <div className="empty-inline">В этой сборке пока нет модов.</div>
            )}
            {installed.map((mod) => {
              const update = updates.find((u) => u.filename === mod.filename)
              return (
                <article className="mod-row" key={mod.filename}>
                  <div className="mod-icon">
                    {mod.icon ? <img src={mod.icon} alt="" loading="lazy" /> : <Icon name="puzzle" size={22} />}
                  </div>
                  <div className="mod-main">
                    <div className="mod-title-line">
                      <h3>{mod.title}</h3>
                      {mod.version && <span className="mod-author">v{mod.version}</span>}
                      {update && <span className="badge badge-warn">есть {update.latest}</span>}
                    </div>
                    <p className="mono small">{mod.filename}</p>
                    <div className="mod-meta">
                      <span>{formatBytes(mod.size)}</span>
                    </div>
                  </div>
                  <button className="icon-btn danger" title="Удалить" onClick={() => remove(mod.filename)}>
                    <Icon name="trash" size={16} />
                  </button>
                </article>
              )
            })}
          </div>
        </>
      )}
    </div>
  )
}

function formatNumber(n) {
  if (n >= 1_000_000) return (n / 1_000_000).toFixed(1).replace('.0', '') + ' млн'
  if (n >= 1_000) return (n / 1_000).toFixed(1).replace('.0', '') + ' тыс.'
  return String(n || 0)
}

function formatBytes(n) {
  if (!n) return '0 Б'
  if (n > 1024 * 1024) return (n / 1024 / 1024).toFixed(1) + ' МБ'
  return Math.round(n / 1024) + ' КБ'
}
