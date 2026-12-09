import { useEffect, useMemo, useState } from 'react'
import ReactMarkdown from 'react-markdown'
import remarkGfm from 'remark-gfm'
import rehypeRaw from 'rehype-raw'
import rehypeSanitize, { defaultSchema } from 'rehype-sanitize'
import { Icon } from '../components/Icons.jsx'

const KIND_LABEL = {
  mod: 'Без компиляции',
  'native-mod': 'Нативный'
}

const MARKDOWN_SCHEMA = {
  ...defaultSchema,
  tagNames: [...(defaultSchema.tagNames || []), 'center'],
  attributes: {
    ...defaultSchema.attributes,
    img: ['src', 'alt', 'title', 'width', 'height'],
    a: ['href', 'title', 'target', 'rel']
  }
}

export default function HorizonMods({ instance, instances, selectedId, onSelect, notify }) {
  const [tab, setTab] = useState('catalog')
  const [query, setQuery] = useState('')
  const [kind, setKind] = useState('supported')
  const [category, setCategory] = useState('')
  const [items, setItems] = useState([])
  const [categories, setCategories] = useState([])
  const [total, setTotal] = useState(0)
  const [offset, setOffset] = useState(0)
  const [loading, setLoading] = useState(false)
  const [installing, setInstalling] = useState(null)
  const [installed, setInstalled] = useState([])
  const [error, setError] = useState('')
  const [detail, setDetail] = useState(null)
  const [detailTab, setDetailTab] = useState('description')
  const [detailLoading, setDetailLoading] = useState(false)

  const installedIds = useMemo(() => new Set(installed.map((m) => m.id)), [installed])

  useEffect(() => {
    if (!instance) return
    let alive = true
    window.rust.horizon.mods
      .list(instance.id)
      .then((list) => {
        if (alive) setInstalled(list)
      })
      .catch(() => {})
    return () => {
      alive = false
    }
  }, [instance?.id])

  useEffect(() => {
    if (!instance || tab !== 'catalog') return
    let alive = true
    const timer = setTimeout(async () => {
      setLoading(true)
      setError('')
      try {
        const data = await window.rust.horizon.mods.catalog({
          query,
          kind,
          category,
          offset: 0,
          limit: 40
        })
        if (!alive) return
        setItems(data.items)
        setTotal(data.total)
        setCategories(data.categories)
        setOffset(0)
      } catch (e) {
        if (alive) setError(e.message)
      } finally {
        if (alive) setLoading(false)
      }
    }, 220)
    return () => {
      alive = false
      clearTimeout(timer)
    }
  }, [instance?.id, tab, query, kind, category])

  async function loadMore() {
    setLoading(true)
    try {
      const data = await window.rust.horizon.mods.catalog({
        query,
        kind,
        category,
        offset: offset + 40,
        limit: 40
      })
      setItems((prev) => [...prev, ...data.items])
      setOffset((prev) => prev + 40)
      setTotal(data.total)
    } catch (e) {
      notify(e.message, 'error')
    } finally {
      setLoading(false)
    }
  }

  async function install(project) {
    setInstalling(project.id)
    try {
      const result = await window.rust.horizon.mods.install(instance.id, project.id)
      const list = await window.rust.horizon.mods.list(instance.id)
      setInstalled(list)
      notify(
        `Установлено: ${result.project.name} ${result.project.version}. Перезапустите Horizon.`,
        'success'
      )
    } catch (e) {
      notify(e.message, 'error')
    } finally {
      setInstalling(null)
    }
  }

  async function openProject(project) {
    setDetail({
      ...project,
      description: project.summary || '',
      screenshots: [],
      versions: []
    })
    setDetailTab('description')
    setDetailLoading(true)
    document.querySelector('.content')?.scrollTo(0, 0)
    try {
      const full = await window.rust.horizon.mods.project(project.id)
      setDetail(full)
    } catch (e) {
      notify(e.message, 'error')
      setDetail(null)
    } finally {
      setDetailLoading(false)
    }
  }

  function onCardKey(event, project) {
    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault()
      openProject(project)
    }
  }

  async function toggle(mod) {
    try {
      const list = await window.rust.horizon.mods.toggle(instance.id, mod.filename, !mod.enabled)
      setInstalled(list)
    } catch (e) {
      notify(e.message, 'error')
    }
  }

  async function remove(mod) {
    if (!window.confirm(`Удалить мод «${mod.name}» из этой сборки?`)) return
    try {
      const list = await window.rust.horizon.mods.remove(instance.id, mod.filename)
      setInstalled(list)
      notify('Мод удалён. Перезапустите Horizon.', 'success')
    } catch (e) {
      notify(e.message, 'error')
    }
  }

  if (detail) {
    const isInstalled = installedIds.has(detail.id)
    const screenshots = detail.screenshots || []
    const versions = detail.versions || []
    return (
      <div className="page search-page">
        <button className="back-link" onClick={() => setDetail(null)}>
          <Icon name="chevron" size={15} /> Назад к модам
        </button>
        <header className="project-head">
          <div className="project-icon">
            {detail.icon ? <img src={detail.icon} alt="" /> : <Icon name="puzzle" size={28} />}
          </div>
          <div className="project-head-main">
            <div className="eyebrow">Мод Horizon · Minecraft 26.3</div>
            <h1>{detail.name}</h1>
            <p>{detail.summary}</p>
            <div className="project-tags">
              <span className={'badge ' + (detail.supported ? 'badge-rust' : 'badge-dim')}>
                {KIND_LABEL[detail.kind] || detail.kind}
              </span>
              {(detail.categories || []).slice(0, 6).map((tag) => (
                <span className="badge" key={tag}>
                  {tag}
                </span>
              ))}
              {detail.license && <span className="badge badge-dim">{detail.license}</span>}
            </div>
          </div>
          {detail.source && (
            <button
              className="btn btn-ghost"
              onClick={() => window.rust.shell.openExternal(detail.source)}
            >
              <Icon name="external" size={15} /> Открыть сайт
            </button>
          )}
        </header>

        <div className="project-layout">
          <div className="project-content">
            <div className="tabs project-tabs">
              {[
                ['description', 'Описание'],
                ['gallery', `Галерея (${screenshots.length})`],
                ['versions', `Версии (${versions.length})`]
              ].map(([id, label]) => (
                <button
                  key={id}
                  className={'tab' + (detailTab === id ? ' active' : '')}
                  onClick={() => setDetailTab(id)}
                >
                  {label}
                </button>
              ))}
            </div>

            {detailTab === 'description' && (
              <div className="markdown-body">
                {detailLoading ? (
                  <p className="muted">Загрузка описания…</p>
                ) : (
                  <ReactMarkdown
                    remarkPlugins={[remarkGfm]}
                    rehypePlugins={[rehypeRaw, [rehypeSanitize, MARKDOWN_SCHEMA]]}
                    components={{
                      a: ({ href, children }) => (
                        <button
                          className="md-link"
                          onClick={() => href && window.rust.shell.openExternal(href)}
                        >
                          {children}
                        </button>
                      ),
                      img: ({ src, alt }) => <img src={src} alt={alt || ''} loading="lazy" />
                    }}
                  >
                    {detail.description || detail.summary}
                  </ReactMarkdown>
                )}
              </div>
            )}

            {detailTab === 'gallery' && (
              <div className="project-gallery">
                {screenshots.map((url) => (
                  <button
                    key={url}
                    className="gallery-image"
                    onClick={() => window.rust.shell.openExternal(url)}
                  >
                    <img src={url} alt="" loading="lazy" />
                  </button>
                ))}
                {!screenshots.length && <div className="empty-inline">Галереи нет.</div>}
              </div>
            )}

            {detailTab === 'versions' && (
              <div className="version-list">
                {versions.map((version) => (
                  <div className="version-row" key={version.version + version.published}>
                    <div>
                      <strong>{version.version}</strong>
                      <small>
                        {formatDate(version.published)} · Minecraft {version.game || '26.3'}
                      </small>
                    </div>
                    <div className="version-tags">
                      <span className="badge badge-dim">{formatBytes(version.size)}</span>
                    </div>
                    {version.changelog && (
                      <small className="version-changelog">{version.changelog}</small>
                    )}
                  </div>
                ))}
                {!versions.length && <div className="empty-inline">Версий нет.</div>}
              </div>
            )}
          </div>

          <aside className="project-side">
            <section className="panel install-panel">
              <h2>Установка</h2>
              <dl className="info-list">
                <div>
                  <dt>Версия</dt>
                  <dd>{detail.version || '—'}</dd>
                </div>
                <div>
                  <dt>Игра</dt>
                  <dd>26.3</dd>
                </div>
                <div>
                  <dt>Тип</dt>
                  <dd>{KIND_LABEL[detail.kind] || detail.kind}</dd>
                </div>
              </dl>
              {!detail.supported ? (
                <div className="compat-warning">
                  Нативный мод требует компиляции в Horizon Launcher. Установка из CINDER LAUNCHER
                  пока недоступна.
                </div>
              ) : (
                <button
                  className="btn btn-primary"
                  disabled={installing === detail.id || detailLoading}
                  onClick={() => install(detail)}
                >
                  <Icon name={isInstalled ? 'check' : 'download'} size={15} />
                  {installing === detail.id
                    ? 'Установка…'
                    : isInstalled
                      ? 'Обновить'
                      : 'Установить'}
                </button>
              )}
              <small className="hint">После установки перезапустите Horizon.</small>
            </section>

            <section className="panel">
              <h2>Информация</h2>
              <dl className="info-list">
                <div>
                  <dt>Скачиваний</dt>
                  <dd>{formatNumber(detail.downloads)}</dd>
                </div>
                <div>
                  <dt>Размер</dt>
                  <dd>{formatBytes(detail.size)}</dd>
                </div>
                <div>
                  <dt>Каталог</dt>
                  <dd>Horizon</dd>
                </div>
              </dl>
            </section>

            <section className="panel">
              <h2>Авторы</h2>
              <div className="author-list">
                {(detail.authorLinks?.length
                  ? detail.authorLinks
                  : (detail.authors || []).map((author) => ({ name: author, url: '' }))
                ).map((author) =>
                  author.url ? (
                    <button
                      type="button"
                      className="author-row author-link"
                      key={author.name}
                      onClick={() => window.rust.shell.openExternal(author.url)}
                      title={author.url}
                    >
                      <span className="author-dot" />
                      <div>
                        <strong>{author.name}</strong>
                        <small>автор · открыть страницу</small>
                      </div>
                      <Icon name="external" size={13} />
                    </button>
                  ) : (
                    <div className="author-row" key={author.name}>
                      <span className="author-dot" />
                      <div>
                        <strong>{author.name}</strong>
                        <small>автор</small>
                      </div>
                    </div>
                  )
                )}
                {!detail.authors?.length && <span className="muted">Автор не указан</span>}
              </div>
            </section>
          </aside>
        </div>
      </div>
    )
  }

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <div className="eyebrow">Minecraft на Rust</div>
          <h1 className="page-title">Моды Horizon</h1>
          <p className="page-sub">
            Официальный каталог Horizon. Моды без компиляции ставятся сразу; нативные требуют
            компиляции в Horizon Launcher и пока недоступны. После установки перезапустите игру.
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
          <div className="horizon-filters">
            <form
              className="search"
              onSubmit={(e) => {
                e.preventDefault()
              }}
            >
              <Icon name="search" size={16} />
              <input
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Zoom, FPS, карта…"
              />
            </form>
            <select value={kind} onChange={(e) => setKind(e.target.value)}>
              <option value="supported">Без компиляции</option>
              <option value="all">Все моды</option>
              <option value="native">Нативные</option>
            </select>
            <select value={category} onChange={(e) => setCategory(e.target.value)}>
              <option value="">Все категории</option>
              {categories.map((c) => (
                <option key={c} value={c}>
                  {c}
                </option>
              ))}
            </select>
          </div>
        )}
      </div>

      {tab === 'catalog' && (
        <>
          {kind !== 'supported' && (
            <div className="banner banner-warn">
              <Icon name="shield" size={18} />
              <div>
                Нативные моды — Rust-код, который Horizon Launcher компилирует под свою сборку.
                CINDER LAUNCHER пока ставит только content- и WebAssembly-моды.
              </div>
            </div>
          )}
          {error && <div className="form-error">{error}</div>}
          <div className="mod-list">
            {items.map((project) => {
              const isInstalled = installedIds.has(project.id)
              return (
                <article
                  className="mod-row clickable"
                  key={project.id}
                  role="button"
                  tabIndex={0}
                  onClick={() => openProject(project)}
                  onKeyDown={(event) => onCardKey(event, project)}
                >
                  <div className="mod-icon">
                    {project.icon ? (
                      <img
                        src={project.icon}
                        alt=""
                        loading="lazy"
                        onError={(e) => {
                          e.currentTarget.style.display = 'none'
                        }}
                      />
                    ) : (
                      <Icon name="puzzle" size={22} />
                    )}
                  </div>
                  <div className="mod-main">
                    <div className="mod-title-line">
                      <h3>{project.name}</h3>
                      <span className="mod-author">by {(project.authors || []).join(', ') || '—'}</span>
                      <span className={'badge ' + (project.supported ? 'badge-rust' : 'badge-dim')}>
                        {KIND_LABEL[project.kind] || project.kind}
                      </span>
                    </div>
                    <p>{project.summary}</p>
                    <div className="mod-meta">
                      <span>v{project.version}</span>
                      <span>{formatNumber(project.downloads)} скачиваний</span>
                      <span>{formatBytes(project.size)}</span>
                      {(project.categories || []).slice(0, 2).map((c) => (
                        <span className="badge badge-dim" key={c}>
                          {c}
                        </span>
                      ))}
                    </div>
                  </div>
                  <button
                    className={'btn btn-sm ' + (isInstalled ? 'btn-ghost' : 'btn-primary')}
                    disabled={!project.supported || installing === project.id}
                    title={
                      project.supported
                        ? undefined
                        : 'Нативный мод требует компиляции в Horizon Launcher'
                    }
                    onClick={(event) => {
                      event.stopPropagation()
                      install(project)
                    }}
                  >
                    {installing === project.id ? (
                      'Установка…'
                    ) : !project.supported ? (
                      'Нужна компиляция'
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
            {!loading && !error && items.length === 0 && (
              <div className="empty-inline">Ничего не найдено.</div>
            )}
            {loading && items.length === 0 && <div className="empty-inline">Загрузка каталога…</div>}
          </div>
          {items.length > 0 && items.length < total && (
            <div className="load-more">
              <button className="btn btn-ghost" onClick={loadMore} disabled={loading}>
                {loading ? 'Загрузка…' : `Показать ещё (${total - items.length})`}
              </button>
            </div>
          )}
          {items.length > 0 && (
            <p className="hint horizon-count">Найдено: {total}</p>
          )}
        </>
      )}

      {tab === 'installed' && (
        <div className="mod-list">
          {installed.length === 0 && (
            <div className="empty-inline">В этой сборке пока нет модов Horizon.</div>
          )}
          {installed.map((mod) => (
            <article
              className="mod-row clickable"
              key={mod.filename}
              role="button"
              tabIndex={0}
              onClick={() =>
                openProject({
                  id: mod.id,
                  name: mod.name,
                  summary: '',
                  icon: '',
                  authors: [],
                  categories: [],
                  downloads: 0,
                  kind: mod.native ? 'native-mod' : 'mod',
                  supported: !mod.native,
                  version: mod.version,
                  size: mod.size
                })
              }
              onKeyDown={(event) =>
                onCardKey(event, {
                  id: mod.id,
                  name: mod.name,
                  summary: '',
                  icon: '',
                  authors: [],
                  categories: [],
                  downloads: 0,
                  kind: mod.native ? 'native-mod' : 'mod',
                  supported: !mod.native,
                  version: mod.version,
                  size: mod.size
                })
              }
            >
              <div className="mod-icon">
                <Icon name="puzzle" size={22} />
              </div>
              <div className="mod-main">
                <div className="mod-title-line">
                  <h3>{mod.name}</h3>
                  <span className="mod-author">v{mod.version}</span>
                  <span className={'badge ' + (mod.native ? 'badge-warn' : 'badge-rust')}>
                    {mod.native ? 'нативный' : mod.wasm ? 'WebAssembly' : 'контент'}
                  </span>
                </div>
                <div className="mod-meta">
                  <span className="mono small">{mod.filename}</span>
                  <span>{formatBytes(mod.size)}</span>
                  <span>{mod.enabled ? 'включён' : 'выключен'}</span>
                </div>
              </div>
              <label className="switch" title={mod.enabled ? 'Выключить' : 'Включить'} onClick={(event) => event.stopPropagation()}>
                <input type="checkbox" checked={mod.enabled} onChange={() => toggle(mod)} />
                <span />
              </label>
              <button
                className="icon-btn danger"
                title="Удалить"
                onClick={(event) => {
                  event.stopPropagation()
                  remove(mod)
                }}
              >
                <Icon name="trash" size={16} />
              </button>
            </article>
          ))}
        </div>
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

function formatDate(value) {
  if (!value) return '—'
  const date = new Date(value)
  return Number.isNaN(date.getTime()) ? value : date.toLocaleDateString('ru-RU')
}
