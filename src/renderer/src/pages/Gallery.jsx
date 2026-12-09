import { useEffect, useState } from 'react'
import { Icon } from '../components/Icons.jsx'

export default function Gallery({ instances, selectedId, notify }) {
  const [filter, setFilter] = useState(selectedId || '')
  const [shots, setShots] = useState([])
  const [loading, setLoading] = useState(false)

  useEffect(() => {
    let alive = true
    setLoading(true)
    window.rust.shots
      .list(filter || null)
      .then((list) => {
        if (alive) setShots(list)
      })
      .catch((e) => notify(e.message, 'error'))
      .finally(() => alive && setLoading(false))
    return () => {
      alive = false
    }
  }, [filter])

  async function remove(shot) {
    if (!window.confirm(`Удалить скриншот ${shot.name}?`)) return
    try {
      await window.rust.shots.remove(shot.path)
      setShots((prev) => prev.filter((s) => s.path !== shot.path))
      notify('Скриншот удалён', 'success')
    } catch (e) {
      notify(e.message, 'error')
    }
  }

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <div className="eyebrow">Галерея</div>
          <h1 className="page-title">Скриншоты</h1>
          <p className="page-sub">Снимки из папки screenshots каждой сборки.</p>
        </div>
        <label className="select-inline">
          <span>Сборка</span>
          <select value={filter} onChange={(e) => setFilter(e.target.value)}>
            <option value="">Все сборки</option>
            {instances.map((i) => (
              <option key={i.id} value={i.id}>
                {i.name}
              </option>
            ))}
          </select>
        </label>
      </header>

      {loading && shots.length === 0 && <div className="empty-inline">Загрузка галереи…</div>}
      {!loading && shots.length === 0 && (
        <div className="empty-panel">
          <h2>Скриншотов пока нет</h2>
          <p>Нажмите F2 в игре — снимок появится здесь.</p>
        </div>
      )}

      <div className="gallery-grid">
        {shots.map((shot) => (
          <ShotCard
            key={shot.path}
            shot={shot}
            onOpen={() => window.rust.shots.open(shot.path).catch((e) => notify(e.message, 'error'))}
            onRemove={() => remove(shot)}
            showInstance={!filter}
          />
        ))}
      </div>
      <div className="gallery-count">{shots.length ? `Снимков: ${shots.length}` : ''}</div>
    </div>
  )
}

function ShotCard({ shot, onOpen, onRemove, showInstance }) {
  const [thumb, setThumb] = useState(null)
  const [failed, setFailed] = useState(false)

  useEffect(() => {
    let alive = true
    window.rust.shots
      .thumb(shot.path)
      .then((value) => {
        if (alive) {
          if (value) setThumb(value)
          else setFailed(true)
        }
      })
      .catch(() => alive && setFailed(true))
    return () => {
      alive = false
    }
  }, [shot.path])

  return (
    <figure className="shot-card">
      <button className="shot-frame" onClick={onOpen} title="Открыть">
        {thumb ? (
          <img src={thumb} alt={shot.name} loading="lazy" />
        ) : (
          <span className="shot-placeholder">
            {failed ? <Icon name="image" size={26} /> : 'Загрузка…'}
          </span>
        )}
      </button>
      <figcaption>
        <div>
          <strong>{shot.name}</strong>
          <small>
            {showInstance ? shot.instanceName + ' · ' : ''}
            {new Date(shot.mtime).toLocaleString('ru-RU')}
          </small>
        </div>
        <button className="icon-btn danger" title="Удалить" onClick={onRemove}>
          <Icon name="trash" size={14} />
        </button>
      </figcaption>
    </figure>
  )
}
