import { useEffect, useMemo, useState } from 'react'
import { Icon } from '../components/Icons.jsx'

export default function Stats({ instances, notify }) {
  const [stats, setStats] = useState({ instances: {}, sessions: [] })
  const [instanceId, setInstanceId] = useState(instances[0]?.id || '')

  useEffect(() => {
    let alive = true
    window.rust.stats
      .get()
      .then((value) => {
        if (alive) setStats(value || { instances: {}, sessions: [] })
      })
      .catch((e) => notify(e.message, 'error'))
    return () => {
      alive = false
    }
  }, [])

  const aggregated = useMemo(() => {
    const totalMs = Object.values(stats.instances || {}).reduce((sum, item) => sum + (item.totalMs || 0), 0)
    const launches = Object.values(stats.instances || {}).reduce(
      (sum, item) => sum + (item.launches || 0),
      0
    )
    const daily = {}
    for (const item of Object.values(stats.instances || {})) {
      for (const [date, ms] of Object.entries(item.daily || {})) {
        daily[date] = (daily[date] || 0) + ms
      }
    }
    return { totalMs, launches, daily }
  }, [stats])

  const daily = useMemo(() => buildDaily(instanceId ? stats.instances?.[instanceId]?.daily : aggregated.daily, 30), [
    stats,
    instanceId,
    aggregated.daily
  ])
  const maxDay = Math.max(1, ...daily.map((d) => d.ms))
  const sessions = (stats.sessions || []).slice(-10).reverse()

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <div className="eyebrow">Активность</div>
          <h1 className="page-title">Статистика</h1>
          <p className="page-sub">Время в игре, запуски и последние сессии.</p>
        </div>
        <label className="select-inline">
          <span>Период</span>
          <select value={instanceId} onChange={(e) => setInstanceId(e.target.value)}>
            <option value="">Все сборки</option>
            {instances.map((i) => (
              <option key={i.id} value={i.id}>
                {i.name}
              </option>
            ))}
          </select>
        </label>
      </header>

      <div className="stat-cards">
        <StatCard icon="clock" label="Всего в игре" value={formatDuration(aggregated.totalMs)} />
        <StatCard icon="play" label="Запусков" value={String(aggregated.launches)} />
        <StatCard
          icon="chart"
          label="Сегодня"
          value={formatDuration(aggregated.daily[today()] || 0)}
        />
        <StatCard
          icon="sparkles"
          label="Средняя сессия"
          value={formatDuration(
            aggregated.launches ? Math.round(aggregated.totalMs / aggregated.launches) : 0
          )}
        />
      </div>

      <section className="panel chart-panel">
        <div className="panel-head">
          <h2>30 дней</h2>
          <span className="badge badge-dim">{instanceId ? instances.find((i) => i.id === instanceId)?.name : 'Все сборки'}</span>
        </div>
        <div className="chart">
          {daily.map((day) => (
            <div className="chart-col" key={day.date} title={`${day.date}: ${formatDuration(day.ms)}`}>
              <div className="chart-bar" style={{ height: `${Math.max(2, (day.ms / maxDay) * 100)}%` }} />
              <span>{day.date.slice(8)}</span>
            </div>
          ))}
        </div>
        <div className="chart-legend">Максимум: {formatDuration(maxDay)}</div>
      </section>

      <div className="stats-grid">
        <section className="panel">
          <div className="panel-head">
            <h2>По сборкам</h2>
          </div>
          <div className="stats-table">
            <div className="stats-row head">
              <span>Сборка</span>
              <span>Время</span>
              <span>Запуски</span>
              <span>Последний</span>
            </div>
            {instances.map((inst) => {
              const item = stats.instances?.[inst.id]
              return (
                <div className="stats-row" key={inst.id}>
                  <span className="stats-name">
                    <span className="mini-mark small">{inst.name.slice(0, 1).toUpperCase()}</span>
                    {inst.name}
                  </span>
                  <span>{formatDuration(item?.totalMs || 0)}</span>
                  <span>{item?.launches || 0}</span>
                  <span>{item?.lastPlayed ? new Date(item.lastPlayed).toLocaleDateString('ru-RU') : '—'}</span>
                </div>
              )
            })}
            {!instances.length && <div className="empty-inline small">Сборок пока нет.</div>}
          </div>
        </section>

        <section className="panel">
          <div className="panel-head">
            <h2>Последние сессии</h2>
          </div>
          <div className="session-list">
            {sessions.length === 0 && <div className="empty-inline small">Ещё не играли.</div>}
            {sessions.map((session, i) => {
              const inst = instances.find((x) => x.id === session.instanceId)
              return (
                <div className="session-row" key={i}>
                  <Icon name="clock" size={14} />
                  <div>
                    <strong>{inst?.name || 'Удалённая сборка'}</strong>
                    <small>
                      {new Date(session.startedAt).toLocaleString('ru-RU')} ·{' '}
                      {formatDuration(session.ms)}
                    </small>
                  </div>
                </div>
              )
            })}
          </div>
        </section>
      </div>
    </div>
  )
}

function StatCard({ icon, label, value }) {
  return (
    <div className="stat-card glass-panel">
      <span className="stat-icon">
        <Icon name={icon} size={18} />
      </span>
      <div>
        <small>{label}</small>
        <strong>{value}</strong>
      </div>
    </div>
  )
}

function today() {
  return new Date().toISOString().slice(0, 10)
}

function buildDaily(source, days) {
  const daily = source || {}
  const result = []
  const now = new Date()
  for (let i = days - 1; i >= 0; i--) {
    const date = new Date(now)
    date.setDate(date.getDate() - i)
    const key = date.toISOString().slice(0, 10)
    result.push({ date: key, ms: daily[key] || 0 })
  }
  return result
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
