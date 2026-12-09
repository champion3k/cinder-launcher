import { useEffect, useMemo, useState } from 'react'
import { Icon } from '../components/Icons.jsx'
import Modal from '../components/Modal.jsx'

const LOADERS = [
  { id: 'vanilla', label: 'Vanilla', hint: 'чистая игра' },
  { id: 'fabric', label: 'Fabric', hint: 'лёгкие моды' },
  { id: 'forge', label: 'Forge', hint: 'классические моды' },
  { id: 'neoforge', label: 'NeoForge', hint: 'новый Forge' },
  { id: 'quilt', label: 'Quilt', hint: 'форк Fabric' },
  { id: 'horizon', label: 'Horizon', hint: 'Minecraft на Rust' }
]

const LOADER_NAMES = Object.fromEntries(LOADERS.map((l) => [l.id, l.label]))

export default function Instances({
  instances,
  selectedId,
  busy,
  settings,
  defaultMemory,
  onSelect,
  onCreate,
  onUpdate,
  onDelete,
  onPlay,
  onOpenFolder,
  notify
}) {
  const [showCreate, setShowCreate] = useState(false)
  const [editing, setEditing] = useState(null)

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <div className="eyebrow">Локальные сборки</div>
          <h1 className="page-title">Сборки</h1>
          <p className="page-sub">
            Каждая сборка — отдельные моды, настройки и миры. Версии игры общие, поэтому диск не
            раздувается.
          </p>
        </div>
        <button className="btn btn-primary" onClick={() => setShowCreate(true)}>
          <Icon name="plus" size={17} /> Новая сборка
        </button>
      </header>

      {instances.length === 0 ? (
        <div className="empty-panel">
          <div className="empty-watermark small">R</div>
          <h2>Список пуст</h2>
          <p>Создайте сборку: выберите версию Minecraft, загрузчик и объём памяти.</p>
          <button className="btn btn-primary" onClick={() => setShowCreate(true)}>
            <Icon name="plus" size={17} /> Создать первую
          </button>
        </div>
      ) : (
        <div className="cards">
          {instances.map((instance) => {
            const state = busy[instance.id]
            return (
              <article
                key={instance.id}
                className={'inst-card' + (selectedId === instance.id ? ' selected' : '')}
              >
                <div className="inst-top">
                  <div className="inst-mark">{instance.name.slice(0, 1).toUpperCase()}</div>
                  <div className="inst-title">
                    <h3>{instance.name}</h3>
                    <div className="inst-badges">
                      <span className="badge badge-rust">{instance.mcVersion}</span>
                      <span className="badge">{LOADER_NAMES[instance.loader]}</span>
                      {!instance.installed && <span className="badge badge-dim">без файлов</span>}
                      {state === 'running' && <span className="badge badge-live">запущена</span>}
                    </div>
                  </div>
                </div>

                <dl className="inst-stats">
                  <div>
                    <dt>{instance.loader === 'horizon' ? 'Движок' : 'Память'}</dt>
                    <dd>{instance.loader === 'horizon' ? 'Rust' : `${instance.memoryMb} МБ`}</dd>
                  </div>
                  <div>
                    <dt>{instance.loader === 'horizon' ? 'Сборка' : 'Загрузчик'}</dt>
                    <dd>{instance.loader === 'horizon' ? 'nightly' : instance.loaderVersion || '—'}</dd>
                  </div>
                  <div>
                    <dt>Последний запуск</dt>
                    <dd>{formatDate(instance.lastPlayed)}</dd>
                  </div>
                </dl>

                <div className="inst-actions">
                  <button
                    className="btn btn-primary btn-sm"
                    disabled={state === 'running' || state === 'install' || state === 'launch'}
                    onClick={() => {
                      onSelect(instance.id)
                      onPlay(instance.id)
                    }}
                  >
                    <Icon name="play" size={14} />
                    {state === 'running' ? 'В игре' : instance.installed ? 'Играть' : 'Установить'}
                  </button>
                  <button
                    className="icon-btn"
                    title="Папка сборки"
                    onClick={() => onOpenFolder(instance.id)}
                  >
                    <Icon name="folder" size={16} />
                  </button>
                  <button className="icon-btn" title="Настройки сборки" onClick={() => setEditing(instance)}>
                    <Icon name="settings" size={16} />
                  </button>
                  <button
                    className="icon-btn danger"
                    title="Удалить сборку"
                    disabled={state === 'running'}
                    onClick={async () => {
                      if (!window.confirm(`Удалить сборку «${instance.name}» вместе с модами и мирами?`))
                        return
                      try {
                        await onDelete(instance.id)
                      } catch (e) {
                        notify(e.message, 'error')
                      }
                    }}
                  >
                    <Icon name="trash" size={16} />
                  </button>
                </div>
              </article>
            )
          })}

          <button className="inst-card inst-add" onClick={() => setShowCreate(true)}>
            <Icon name="plus" size={26} />
            <span>Добавить сборку</span>
          </button>
        </div>
      )}

      {showCreate && (
        <CreateModal
          onClose={() => setShowCreate(false)}
          onCreate={onCreate}
          notify={notify}
          defaultMemory={defaultMemory || 4096}
                settings={settings}
        />
      )}

      {editing && (
        <EditModal
          instance={editing}
          onClose={() => setEditing(null)}
          onSave={async (patch) => {
            await onUpdate(editing.id, patch)
            setEditing(null)
          }}
          notify={notify}
        />
      )}
    </div>
  )
}

function EditModal({ instance, onClose, onSave, notify }) {
  const [name, setName] = useState(instance.name)
  const [memoryMb, setMemoryMb] = useState(instance.memoryMb)
  const [javaPath, setJavaPath] = useState(instance.javaPath || '')
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState('')
  const [backups, setBackups] = useState([])
  const [backupBusy, setBackupBusy] = useState(false)

  useEffect(() => {
    let alive = true
    window.rust.backups
      .list(instance.id)
      .then((list) => {
        if (alive) setBackups(list)
      })
      .catch(() => {})
    return () => {
      alive = false
    }
  }, [instance.id])

  async function createBackup() {
    setBackupBusy(true)
    try {
      const before = new Set(backups.map((b) => b.name))
      const list = await window.rust.backups.create(instance.id)
      setBackups(list)
      const added = list.some((b) => !before.has(b.name))
      if (added) notify('Резервная копия создана', 'success')
      else notify('Миров для копии не найдено', 'warn')
    } catch (e) {
      notify(e.message, 'error')
    } finally {
      setBackupBusy(false)
    }
  }

  async function restoreBackup(backup) {
    if (!window.confirm(`Восстановить миры из ${backup.name}? Текущие миры будут заменены.`)) return
    setBackupBusy(true)
    try {
      await window.rust.backups.restore(instance.id, backup.name)
      notify('Миры восстановлены', 'success')
    } catch (e) {
      notify(e.message, 'error')
    } finally {
      setBackupBusy(false)
    }
  }

  async function deleteBackup(backup) {
    if (!window.confirm(`Удалить резервную копию ${backup.name}?`)) return
    try {
      const list = await window.rust.backups.remove(instance.id, backup.name)
      setBackups(list)
    } catch (e) {
      notify(e.message, 'error')
    }
  }

  async function browse() {
    try {
      const picked = await window.rust.java.browse()
      if (picked) setJavaPath(picked)
    } catch (e) {
      notify(e.message, 'error')
    }
  }

  async function submit() {
    setError('')
    if (!name.trim()) {
      setError('Введите название сборки')
      return
    }
    setSaving(true)
    try {
      await onSave({
        name: name.trim(),
        memoryMb: Math.max(1024, Math.min(32768, Number(memoryMb) || 4096)),
        javaPath
      })
    } catch (e) {
      setError(e.message)
    } finally {
      setSaving(false)
    }
  }

  return (
    <Modal
      title="Настройки сборки"
      subtitle={`${instance.mcVersion} · ${LOADER_NAMES[instance.loader]}${
        instance.loaderVersion ? ' ' + instance.loaderVersion : ''
      }. Версию и загрузчик нельзя поменять без пересоздания.`}
      onClose={onClose}
      width={560}
      footer={
        <>
          <span className="spacer" />
          <button className="btn btn-ghost" onClick={onClose}>
            Отмена
          </button>
          <button className="btn btn-primary" onClick={submit} disabled={saving}>
            {saving ? 'Сохранение…' : 'Сохранить'}
          </button>
        </>
      }
    >
      <div className="stack">
        <label className="field">
          <span>Название</span>
          <input value={name} maxLength={40} onChange={(e) => setName(e.target.value)} />
        </label>
        {instance.loader !== 'horizon' && (
          <label className="field">
            <span>Память, МБ</span>
            <input
              type="number"
              min={1024}
              max={32768}
              step={512}
              value={memoryMb}
              onChange={(e) => setMemoryMb(e.target.value)}
            />
          </label>
        )}
        <label className="field">
          <span>{instance.loader === 'horizon' ? 'JDK для подготовки Horizon' : 'Java для этой сборки'}</span>
          <div className="path-row">
            <input
              value={javaPath}
              onChange={(e) => setJavaPath(e.target.value)}
              placeholder="Автоматически"
            />
            <button className="btn btn-sm btn-ghost" onClick={browse}>
              <Icon name="folder" size={14} /> Обзор
            </button>
          </div>
          <small className="hint">
            {instance.loader === 'horizon'
              ? 'Нужен JDK 25 с javac. Пусто — лаунчер найдёт или скачает сам.'
              : 'Пусто — подобрать автоматически по версии игры.'}
          </small>
        </label>

        <div className="skin-divider" />
        <div className="panel-head">
          <h2>Резервные копии</h2>
          <div className="row">
            <button className="btn btn-sm btn-ghost" onClick={createBackup} disabled={backupBusy}>
              <Icon name="download" size={14} /> Создать
            </button>
            <button className="btn btn-sm btn-ghost" onClick={() => window.rust.backups.openFolder(instance.id)}>
              <Icon name="folder" size={14} /> Папка
            </button>
          </div>
        </div>
        <div className="backup-list">
          {backups.length === 0 && <div className="empty-inline small">Копий пока нет.</div>}
          {backups.map((backup) => (
            <div className="backup-row" key={backup.name}>
              <div>
                <strong>{backup.name}</strong>
                <small>
                  {new Date(backup.mtime).toLocaleString('ru-RU')} · {formatBytes(backup.size)}
                </small>
              </div>
              <button className="btn btn-sm btn-ghost" onClick={() => restoreBackup(backup)} disabled={backupBusy}>
                Восстановить
              </button>
              <button className="icon-btn danger" onClick={() => deleteBackup(backup)} title="Удалить">
                <Icon name="trash" size={14} />
              </button>
            </div>
          ))}
        </div>

        {error && <div className="form-error">{error}</div>}
      </div>
    </Modal>
  )
}

function CreateModal({ onClose, onCreate, notify, defaultMemory, settings }) {
  const [versions, setVersions] = useState(null)
  const [versionsError, setVersionsError] = useState('')
  const [name, setName] = useState('Моя сборка')
  const [mcVersion, setMcVersion] = useState('')
  const [loader, setLoader] = useState('fabric')
  const [loaderVersion, setLoaderVersion] = useState('')
  const [loaderList, setLoaderList] = useState([])
  const [loaderLoading, setLoaderLoading] = useState(false)
  const [memoryMb, setMemoryMb] = useState(defaultMemory)
  const [autoMemory, setAutoMemory] = useState(!!settings?.autoMemory)
  const [installNow, setInstallNow] = useState(true)
  const [submitting, setSubmitting] = useState(false)
  const [error, setError] = useState('')

  useEffect(() => {
    let alive = true
    window.rust.versions
      .list()
      .then((data) => {
        if (!alive) return
        setVersions(data)
        const latest =
          data.versions.find((v) => v.id === data.latest.release) ||
          data.versions.find((v) => v.type === 'release')
        if (latest) setMcVersion(latest.id)
      })
      .catch((e) => alive && setVersionsError(e.message))
    return () => {
      alive = false
    }
  }, [])

  useEffect(() => {
    if (!mcVersion || loader === 'vanilla' || loader === 'horizon') {
      setLoaderList([])
      setLoaderVersion(loader === 'horizon' ? 'nightly' : '')
      return
    }
    let alive = true
    setLoaderLoading(true)
    setLoaderVersion('')
    window.rust.loaders
      .list(mcVersion, loader)
      .then((list) => {
        if (!alive) return
        setLoaderList(list)
        setLoaderVersion(list[0]?.version || '')
      })
      .catch((e) => {
        if (!alive) return
        setLoaderList([])
        setError('Не удалось получить версии загрузчика: ' + e.message)
      })
      .finally(() => alive && setLoaderLoading(false))
    return () => {
      alive = false
    }
  }, [mcVersion, loader])

  const releases = useMemo(() => {
    if (!versions) return []
    const list = versions.versions.filter((v) => v.type === 'release')
    return list
  }, [versions])

  const filters = settings?.versionFilters || {}
  const snapshots = useMemo(() => {
    if (!versions) return []
    return versions.versions
      .filter((v) => {
        if (v.type === 'release') return false
        if (v.type === 'snapshot') return filters.snapshots !== false
        if (v.type === 'old_beta' || v.type === 'old_alpha') return filters.old === true
        if (v.type === 'experimental') return filters.experimental === true
        return true
      })
      .slice(0, 40)
  }, [versions, filters.snapshots, filters.old, filters.experimental])

  async function submit() {
    setError('')
    if (!name.trim()) {
      setError('Введите название сборки')
      return
    }
    if (!mcVersion) {
      setError('Выберите версию Minecraft')
      return
    }
    if (loader !== 'vanilla' && loader !== 'horizon' && !loaderVersion) {
      setError('Выберите версию загрузчика')
      return
    }
    setSubmitting(true)
    try {
      await onCreate(
        {
          name: name.trim(),
          mcVersion: loader === 'horizon' ? '26.3' : mcVersion,
          loader,
          loaderVersion: loader === 'horizon' ? 'nightly' : loaderVersion,
          memoryMb: autoMemory ? undefined : Number(memoryMb),
          autoMemory
        },
        installNow
      )
      onClose()
    } catch (e) {
      setError(e.message)
    } finally {
      setSubmitting(false)
    }
  }

  return (
    <Modal
      title="Новая сборка"
      subtitle={
        loader === 'horizon'
          ? 'Minecraft 26.3 на Rust. Лаунчер скачает официальную сборку Horizon и подготовит ресурсы.'
          : 'Версия Minecraft, загрузчик и память. Память и Java можно менять позже.'
      }
      onClose={onClose}
      width={620}
      footer={
        <>
          <label className="check">
            <input
              type="checkbox"
              checked={installNow}
              onChange={(e) => setInstallNow(e.target.checked)}
            />
            <span>Скачать и установить сразу</span>
          </label>
          <div className="spacer" />
          <button className="btn btn-ghost" onClick={onClose}>
            Отмена
          </button>
          <button className="btn btn-primary" onClick={submit} disabled={submitting}>
            {submitting ? 'Создание…' : 'Создать сборку'}
          </button>
        </>
      }
    >
      <div className="form-grid">
        <label className="field span-2">
          <span>Название</span>
          <input
            value={name}
            maxLength={40}
            onChange={(e) => setName(e.target.value)}
            placeholder="Например, «Техно-мир»"
          />
        </label>

        <label className="field">
          <span>Версия Minecraft</span>
          {versionsError ? (
            <div className="field-error">{versionsError}</div>
          ) : (
            <select
              value={loader === 'horizon' ? '26.3' : mcVersion}
              onChange={(e) => setMcVersion(e.target.value)}
              disabled={!versions || loader === 'horizon'}
            >
              {!versions && <option>Загрузка…</option>}
              <optgroup label="Релизы">
                {releases.map((v) => (
                  <option key={v.id} value={v.id}>
                    {v.id}
                  </option>
                ))}
              </optgroup>
              {snapshots.length > 0 && (
                <optgroup label="Снапшоты и старые">
                  {snapshots.map((v) => (
                    <option key={v.id} value={v.id}>
                      {v.id}
                    </option>
                  ))}
                </optgroup>
              )}
            </select>
          )}
          {loader === 'horizon' && <small className="hint">Horizon работает на Minecraft 26.3.</small>}
        </label>

        {loader !== 'horizon' && (
          <label className="field">
            <span>Память, МБ</span>
            <div className="row">
              <input
                type="number"
                min={1024}
                max={32768}
                step={512}
                value={memoryMb}
                disabled={autoMemory}
                onChange={(e) => setMemoryMb(e.target.value)}
              />
              <label className="check" style={{ whiteSpace: 'nowrap' }}>
                <input
                  type="checkbox"
                  checked={autoMemory}
                  onChange={(e) => setAutoMemory(e.target.checked)}
                />
                <span>Авто (¼ ОЗУ)</span>
              </label>
            </div>
          </label>
        )}

        <div className="field span-2">
          <span>Движок</span>
          <div className="segmented">
            {LOADERS.map((l) => (
              <button
                key={l.id}
                type="button"
                className={'segment' + (loader === l.id ? ' active' : '')}
                onClick={() => {
                  setLoader(l.id)
                  if (l.id === 'horizon') {
                    setMcVersion('26.3')
                    setLoaderVersion('nightly')
                  }
                }}
                title={l.hint}
              >
                {l.label}
              </button>
            ))}
          </div>
        </div>

        {loader === 'horizon' && (
          <div className="horizon-note span-2">
            <strong>Horizon — Minecraft: Java Edition 26.3 на Rust.</strong>
            <span>
              Лаунчер скачает официальную сборку с зеркала Horizon, проверит подпись и подготовит
              ресурсы из Minecraft 26.3. Нужен JDK 25 — лаунчер найдёт или скачает его сам.
            </span>
          </div>
        )}

        {loader !== 'vanilla' && loader !== 'horizon' && (
          <label className="field span-2">
            <span>Версия {LOADER_NAMES[loader]}</span>
            <select
              value={loaderVersion}
              onChange={(e) => setLoaderVersion(e.target.value)}
              disabled={loaderLoading || loaderList.length === 0}
            >
              {loaderLoading && <option>Загрузка списка…</option>}
              {!loaderLoading && loaderList.length === 0 && <option>Нет версий</option>}
              {loaderList.map((v) => (
                <option key={v.version} value={v.version}>
                  {v.version}
                </option>
              ))}
            </select>
            <small className="hint">Берётся самая свежая. Можно выбрать постарше для модов.</small>
          </label>
        )}

        {error && <div className="form-error span-2">{error}</div>}
      </div>
    </Modal>
  )
}

function formatDate(value) {
  if (!value) return '—'
  const d = new Date(value)
  if (Number.isNaN(d.getTime())) return '—'
  return d.toLocaleDateString('ru-RU', { day: '2-digit', month: '2-digit', year: '2-digit' })
}

function formatBytes(n) {
  if (!n) return '0 Б'
  if (n > 1024 * 1024) return (n / 1024 / 1024).toFixed(1) + ' МБ'
  return Math.round(n / 1024) + ' КБ'
}
