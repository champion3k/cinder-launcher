import { useEffect, useState } from 'react'
import { Icon } from '../components/Icons.jsx'

export default function Servers({ instances, selectedId, onSelect, onPlayServer, notify }) {
  const [servers, setServers] = useState([])
  const [status, setStatus] = useState({})
  const [loading, setLoading] = useState(false)
  const [name, setName] = useState('')
  const [host, setHost] = useState('')
  const [port, setPort] = useState('25565')
  const [adding, setAdding] = useState(false)

  useEffect(() => {
    load()
  }, [])

  async function load() {
    try {
      const list = await window.rust.servers.list()
      setServers(list)
      pingAll(list)
    } catch (e) {
      notify(e.message, 'error')
    }
  }

  function pingAll(list = servers) {
    setLoading(true)
    Promise.all(
      list.map(async (server) => {
        setStatus((prev) => ({ ...prev, [server.id]: { loading: true } }))
        try {
          const result = await window.rust.servers.ping(server.host, server.port)
          setStatus((prev) => ({ ...prev, [server.id]: result }))
        } catch (e) {
          setStatus((prev) => ({ ...prev, [server.id]: { online: false, error: e.message } }))
        }
      })
    ).finally(() => setLoading(false))
  }

  async function add(e) {
    e.preventDefault()
    setAdding(true)
    try {
      await window.rust.servers.add({ name, host, port: Number(port) })
      setName('')
      setHost('')
      setPort('25565')
      await load()
      notify('Сервер добавлен', 'success')
    } catch (error) {
      notify(error.message, 'error')
    } finally {
      setAdding(false)
    }
  }

  async function remove(id) {
    if (!window.confirm('Удалить сервер из списка?')) return
    try {
      const list = await window.rust.servers.remove(id)
      setServers(list)
    } catch (e) {
      notify(e.message, 'error')
    }
  }

  const instance = instances.find((i) => i.id === selectedId) || instances[0]

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <div className="eyebrow">Мультиплеер</div>
          <h1 className="page-title">Серверы</h1>
          <p className="page-sub">Пинг, версия и игроки. Запуск сразу на выбранный сервер.</p>
        </div>
        <div className="head-actions">
          {instances.length > 0 && (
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
          )}
          <button className="btn btn-ghost" onClick={() => pingAll()} disabled={loading}>
            <Icon name="refresh" size={15} /> {loading ? 'Пинг…' : 'Обновить'}
          </button>
        </div>
      </header>

      <form className="server-add glass-panel" onSubmit={add}>
        <label className="field">
          <span>Название</span>
          <input value={name} onChange={(e) => setName(e.target.value)} placeholder="Мой сервер" />
        </label>
        <label className="field grow">
          <span>Адрес</span>
          <input
            value={host}
            onChange={(e) => setHost(e.target.value)}
            placeholder="play.example.com"
            required
          />
        </label>
        <label className="field port">
          <span>Порт</span>
          <input value={port} onChange={(e) => setPort(e.target.value)} type="number" min="1" max="65535" />
        </label>
        <button className="btn btn-primary" type="submit" disabled={adding || !host.trim()}>
          <Icon name="plus" size={15} /> Добавить
        </button>
      </form>

      <div className="server-list">
        {servers.length === 0 && (
          <div className="empty-panel">
            <h2>Список пуст</h2>
            <p>Добавьте адрес сервера — лаунчер покажет статус и запустит игру сразу на нём.</p>
          </div>
        )}
        {servers.map((server) => {
          const info = status[server.id]
          const online = info?.online
          return (
            <article className="server-row glass-panel" key={server.id}>
              <div className="server-icon">
                {online && info.icon ? (
                  <img src={info.icon} alt="" />
                ) : (
                  <Icon name="server" size={22} />
                )}
              </div>
              <div className="server-main">
                <div className="server-title">
                  <strong>{server.name}</strong>
                  <span className={'server-dot' + (online ? ' on' : info && !info.loading ? ' off' : '')} />
                  <small className="mono">
                    {server.host}:{server.port}
                  </small>
                </div>
                <div className="server-meta">
                  {info?.loading ? (
                    <span>Проверка…</span>
                  ) : online ? (
                    <>
                      <span>{info.players.online}/{info.players.max} игроков</span>
                      <span>{info.version}</span>
                      <span>{info.latency} мс</span>
                      <span className="server-motd">{info.motd}</span>
                    </>
                  ) : (
                    <span>{info?.error ? `Недоступен · ${info.error}` : 'Ожидание'}</span>
                  )}
                </div>
              </div>
              <div className="server-actions">
                <button
                  className="btn btn-sm btn-primary"
                  disabled={!instance}
                  onClick={() => {
                    if (!instance) {
                      notify('Сначала создайте сборку', 'error')
                      return
                    }
                    onPlayServer(instance.id, server)
                  }}
                >
                  <Icon name="play" size={13} /> Играть
                </button>
                <button className="icon-btn danger" onClick={() => remove(server.id)} title="Удалить">
                  <Icon name="trash" size={15} />
                </button>
              </div>
            </article>
          )
        })}
      </div>
    </div>
  )
}
