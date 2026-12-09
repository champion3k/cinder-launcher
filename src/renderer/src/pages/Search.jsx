import { useEffect, useMemo, useState } from 'react'
import ReactMarkdown from 'react-markdown'
import remarkGfm from 'remark-gfm'
import rehypeRaw from 'rehype-raw'
import rehypeSanitize, { defaultSchema } from 'rehype-sanitize'
import { Icon } from '../components/Icons.jsx'

const TYPES = [
  { id: 'modpack', label: 'Сборки' },
  { id: 'mod', label: 'Моды' },
  { id: 'resourcepack', label: 'Текстурапаки' },
  { id: 'shader', label: 'Шейдеры' }
]
const LOADERS = ['Fabric', 'Forge', 'NeoForge', 'Quilt']
const LOADER_IDS = { Fabric: 'fabric', Forge: 'forge', NeoForge: 'neoforge', Quilt: 'quilt' }
const JAVA_LOADERS = new Set(['fabric', 'forge', 'neoforge', 'quilt'])
const SORTS = [
  ['downloads', 'Загрузки'],
  ['follows', 'Подписки'],
  ['newest', 'Новые'],
  ['updated', 'Обновлённые'],
  ['relevance', 'Релевантность']
]

const MARKDOWN_SCHEMA = {
  ...defaultSchema,
  tagNames: [...(defaultSchema.tagNames || []), 'center'],
  attributes: {
    ...defaultSchema.attributes,
    img: ['src', 'alt', 'title', 'width', 'height'],
    a: ['href', 'title', 'target', 'rel']
  }
}

export default function Search({ instances, selectedId, onSelect, onInstanceCreated, notify }) {
  const instance = instances.find((i) => i.id === selectedId) || instances[0] || null
  const [type, setType] = useState('modpack')
  const [query, setQuery] = useState('')
  const [sort, setSort] = useState('downloads')
  const [gameVersion, setGameVersion] = useState(instance?.mcVersion || '')
  const [loader, setLoader] = useState(JAVA_LOADERS.has(instance?.loader) ? instance.loader : '')
  const [environment, setEnvironment] = useState('client')
  const [category, setCategory] = useState('')
  const [versions, setVersions] = useState([])
  const [categories, setCategories] = useState([])
  const [items, setItems] = useState([])
  const [total, setTotal] = useState(0)
  const [offset, setOffset] = useState(0)
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState('')
  const [detail, setDetail] = useState(null)
  const [detailLoading, setDetailLoading] = useState(false)
  const [detailTab, setDetailTab] = useState('description')
  const [versionId, setVersionId] = useState('')
  const [installInstance, setInstallInstance] = useState(instance?.id || '')
  const [installing, setInstalling] = useState(false)
  const [installedKey, setInstalledKey] = useState('')

  useEffect(() => {
    window.rust.versions
      .list()
      .then((data) => setVersions(data.versions.filter((v) => v.type === 'release')))
      .catch(() => {})
  }, [])

  useEffect(() => {
    let alive = true
    window.rust.content
      .categories(type)
      .then((list) => {
        if (alive) setCategories(list)
      })
      .catch(() => {})
    return () => {
      alive = false
    }
  }, [type])

  useEffect(() => {
    setDetail(null)
    setVersionId('')
    setInstalledKey('')
  }, [type])

  useEffect(() => {
    const timer = setTimeout(() => runSearch(false), 250)
    return () => clearTimeout(timer)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [type, query, sort, gameVersion, loader, environment, category])

  async function runSearch(more) {
    setLoading(true)
    setError('')
    try {
      const nextOffset = more ? offset + 24 : 0
      const data = await window.rust.content.search({
        type,
        query,
        sort,
        gameVersion,
        loader,
        environment,
        category,
        offset: nextOffset,
        limit: 24
      })
      setItems((prev) => (more ? [...prev, ...data.items] : data.items))
      setTotal(data.total)
      setOffset(nextOffset)
    } catch (e) {
      setError(e.message)
    } finally {
      setLoading(false)
    }
  }

  async function openProject(item) {
    setDetailLoading(true)
    setDetailTab('description')
    try {
      const project = await window.rust.content.project(item.id)
      setDetail(project)
      const target = pickVersion(project, currentInstance)
      setVersionId(target?.id || '')
      setInstallInstance(currentInstance?.id || '')
      document.querySelector('.content')?.scrollTo(0, 0)
    } catch (e) {
      notify(e.message, 'error')
    } finally {
      setDetailLoading(false)
    }
  }

  const currentInstance =
    instances.find((i) => i.id === (installInstance || selectedId)) || instance || null

  const selectedVersion = detail?.versions.find((v) => v.id === versionId) || null
  const targetInstance = instances.find((i) => i.id === installInstance) || currentInstance
  const compatible = detail ? checkCompatibility(detail, selectedVersion, targetInstance) : null

  async function install() {
    if (!detail || !selectedVersion) return
    setInstalling(true)
    try {
      if (detail.projectType === 'modpack') {
        const imported = await window.rust.content.installModpack(detail.id, selectedVersion.id)
        setInstalledKey(`${detail.id}:${selectedVersion.id}`)
        notify(`Сборка «${imported.name}» установлена`, 'success')
        await onInstanceCreated?.(imported)
      } else {
        if (!targetInstance) return
        await window.rust.content.install(targetInstance.id, detail.id, selectedVersion.id)
        setInstalledKey(`${detail.id}:${selectedVersion.id}`)
        notify(`${detail.title} ${selectedVersion.number} установлен`, 'success')
      }
    } catch (e) {
      notify(e.message, 'error')
    } finally {
      setInstalling(false)
    }
  }

  if (detail) {
    const icon = detail.icon || detail.gallery?.[0]?.url || ''
    return (
      <div className="page search-page">
        <button className="back-link" onClick={() => setDetail(null)}>
          <Icon name="chevron" size={15} /> Назад к поиску
        </button>
        <header className="project-head">
          <div className="project-icon">
            {icon ? <img src={icon} alt="" /> : <Icon name="puzzle" size={28} />}
          </div>
          <div className="project-head-main">
            <div className="eyebrow">
              {TYPES.find((t) => t.id === detail.projectType)?.label || 'Проект'} · Modrinth
            </div>
            <h1>{detail.title}</h1>
            <p>{detail.description}</p>
            <div className="project-tags">
              {(detail.categories || []).slice(0, 6).map((tag) => (
                <span className="badge" key={tag}>
                  {tag}
                </span>
              ))}
              <span className="badge badge-dim">
                {detail.clientSide === 'required' ? 'клиент' : detail.clientSide}
                {detail.serverSide === 'required' ? ' · сервер' : ''}
              </span>
            </div>
          </div>
          {detail.sourceUrl && (
            <button className="btn btn-ghost" onClick={() => window.rust.shell.openExternal(detail.sourceUrl)}>
              <Icon name="external" size={15} /> Открыть сайт
            </button>
          )}
        </header>

        <div className="project-layout">
          <div className="project-content">
            <div className="tabs project-tabs">
              {[
                ['description', 'Описание'],
                ['gallery', `Галерея`],
                ['versions', `Версии (${detail.versions.length})`]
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
                  {detail.body || detail.description}
                </ReactMarkdown>
              </div>
            )}

            {detailTab === 'gallery' && (
              <div className="project-gallery">
                {(detail.gallery || []).map((image) => (
                  <button
                    key={image.url}
                    className="gallery-image"
                    onClick={() => window.rust.shell.openExternal(image.url)}
                  >
                    <img src={image.url} alt={image.title || ''} loading="lazy" />
                  </button>
                ))}
                {!detail.gallery?.length && <div className="empty-inline">Галереи нет.</div>}
              </div>
            )}

            {detailTab === 'versions' && (
              <div className="version-list">
                {detail.versions.map((version) => (
                  <button
                    key={version.id}
                    className={'version-row' + (version.id === versionId ? ' active' : '')}
                    onClick={() => setVersionId(version.id)}
                  >
                    <div>
                      <strong>{version.number}</strong>
                      <small>{new Date(version.published).toLocaleDateString('ru-RU')}</small>
                    </div>
                    <div className="version-tags">
                      {version.loaders.slice(0, 3).map((l) => (
                        <span className="badge badge-dim" key={l}>
                          {l}
                        </span>
                      ))}
                      <span className="badge badge-dim">{version.gameVersions.slice(0, 4).join(', ')}</span>
                    </div>
                    <span className={'badge ' + (version.type === 'release' ? 'badge-rust' : 'badge-dim')}>
                      {version.type}
                    </span>
                  </button>
                ))}
              </div>
            )}
          </div>

          <aside className="project-side">
            <section className="panel install-panel">
              <h2>Установка</h2>
              {detail.projectType === 'modpack' ? (
                <div className="hint">
                  Модпак создаст новую сборку с нужной версией Minecraft и загрузчиком.
                </div>
              ) : (
                <label className="field">
                  <span>В сборку</span>
                  <select value={installInstance} onChange={(e) => setInstallInstance(e.target.value)}>
                    {instances.map((i) => (
                      <option key={i.id} value={i.id}>
                        {i.name} · {i.mcVersion}
                      </option>
                    ))}
                  </select>
                </label>
              )}
              <label className="field">
                <span>Версия</span>
                <select value={versionId} onChange={(e) => setVersionId(e.target.value)}>
                  {detail.versions.map((version) => (
                    <option key={version.id} value={version.id}>
                      {version.number} · {version.type}
                    </option>
                  ))}
                </select>
              </label>
              {compatible?.reason && <div className="compat-warning">{compatible.reason}</div>}
              <button
                className="btn btn-primary"
                disabled={installing || !compatible?.ok || installedKey === `${detail.id}:${versionId}`}
                onClick={install}
              >
                <Icon name="download" size={15} />
                {installedKey === `${detail.id}:${versionId}`
                  ? 'Установлено'
                  : installing
                    ? 'Установка…'
                    : detail.projectType === 'modpack'
                      ? 'Создать сборку'
                      : 'Установить'}
              </button>
              {!instances.length && detail.projectType !== 'modpack' && (
                <small className="hint">Сначала создайте сборку на вкладке «Библиотека».</small>
              )}
              {detail.projectType === 'modpack' && (
                <small className="hint">
                  Установка модпака может занять несколько минут: лаунчер скачает загрузчик,
                  моды и конфиги.
                </small>
              )}
            </section>

            <section className="panel">
              <h2>Совместимость</h2>
              <div className="compat-block">
                <small>Загрузчики</small>
                <div className="compat-chips">
                  {(detail.loaders || []).slice(0, 8).map((l) => (
                    <span className="badge badge-dim" key={l}>
                      {l}
                    </span>
                  ))}
                  {!detail.loaders?.length && <span className="muted">—</span>}
                </div>
              </div>
              <div className="compat-block">
                <small>Версии игры</small>
                <div className="compat-chips">
                  {(detail.gameVersions || []).slice(0, 12).map((version) => (
                    <span className="badge badge-dim" key={version}>
                      {version}
                    </span>
                  ))}
                  {(detail.gameVersions?.length || 0) > 12 && (
                    <span className="badge badge-dim">ещё {detail.gameVersions.length - 12}</span>
                  )}
                </div>
              </div>
              <div className="compat-block">
                <small>Стороны</small>
                <div className="compat-chips">
                  <span className="badge badge-dim">клиент: {detail.clientSide}</span>
                  <span className="badge badge-dim">сервер: {detail.serverSide}</span>
                </div>
              </div>
            </section>

            <section className="panel">
              <h2>Создатели</h2>
              <div className="author-list">
                {(detail.team || []).slice(0, 8).map((member) =>
                  member.url ? (
                    <button
                      type="button"
                      className="author-row author-link"
                      key={member.name + member.role}
                      onClick={() => window.rust.shell.openExternal(member.url)}
                      title={member.url}
                    >
                      {member.avatar ? <img src={member.avatar} alt="" /> : <span className="author-dot" />}
                      <div>
                        <strong>{member.name || 'Автор'}</strong>
                        <small>{member.role}</small>
                      </div>
                      <Icon name="external" size={13} />
                    </button>
                  ) : (
                    <div className="author-row" key={member.name + member.role}>
                      {member.avatar ? <img src={member.avatar} alt="" /> : <span className="author-dot" />}
                      <div>
                        <strong>{member.name || 'Автор'}</strong>
                        <small>{member.role}</small>
                      </div>
                    </div>
                  )
                )}
                {!detail.team?.length && <span className="muted">Автор не указан</span>}
              </div>
            </section>

            <section className="panel">
              <h2>Информация</h2>
              <dl className="info-list">
                <div>
                  <dt>Скачиваний</dt>
                  <dd>{formatNumber(detail.downloads)}</dd>
                </div>
                <div>
                  <dt>Подписчиков</dt>
                  <dd>{formatNumber(detail.followers)}</dd>
                </div>
                <div>
                  <dt>Опубликовано</dt>
                  <dd>{formatDate(detail.published)}</dd>
                </div>
                <div>
                  <dt>Обновлено</dt>
                  <dd>{formatDate(detail.updated)}</dd>
                </div>
                <div>
                  <dt>Лицензия</dt>
                  <dd>{detail.license?.name || detail.license?.id || '—'}</dd>
                </div>
              </dl>
              <div className="project-links">
                {detail.sourceUrl && <LinkButton label="Исходный код" url={detail.sourceUrl} />}
                {detail.issuesUrl && <LinkButton label="Сообщить о проблеме" url={detail.issuesUrl} />}
                {detail.wikiUrl && <LinkButton label="Wiki" url={detail.wikiUrl} />}
                {detail.discordUrl && <LinkButton label="Discord" url={detail.discordUrl} />}
              </div>
            </section>
          </aside>
        </div>
      </div>
    )
  }

  return (
    <div className="page search-page">
      <header className="page-head">
        <div>
          <div className="eyebrow">Каталог контента</div>
          <h1 className="page-title">Поиск</h1>
          <p className="page-sub">Сборки, моды, текстурапаки и шейдеры с описанием и совместимостью.</p>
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

      <div className="search-types">
        {TYPES.map((item) => (
          <button
            key={item.id}
            className={type === item.id ? 'active' : ''}
            onClick={() => {
              setType(item.id)
              setCategory('')
              if (item.id === 'resourcepack' || item.id === 'shader') setLoader('')
            }}
          >
            {item.label}
          </button>
        ))}
      </div>

      <form
        className="catalog-search"
        onSubmit={(e) => {
          e.preventDefault()
          runSearch(false)
        }}
      >
        <Icon name="search" size={18} />
        <input
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={`Поиск: ${TYPES.find((t) => t.id === type)?.label.toLowerCase()}…`}
        />
      </form>

      <div className="catalog-layout">
        <aside className="catalog-filters">
          <h3>Фильтры</h3>
          <label className="field">
            <span>Версия игры</span>
            <select value={gameVersion} onChange={(e) => setGameVersion(e.target.value)}>
              <option value="">Любая</option>
              {versions.slice(0, 80).map((v) => (
                <option key={v.id} value={v.id}>
                  {v.id}
                </option>
              ))}
            </select>
          </label>

          {(type === 'mod' || type === 'modpack') && (
            <div className="filter-group">
              <span>Загрузчик</span>
              {LOADERS.map((label) => (
                <label className="check" key={label}>
                  <input
                    type="checkbox"
                    checked={loader === LOADER_IDS[label]}
                    onChange={(e) => setLoader(e.target.checked ? LOADER_IDS[label] : '')}
                  />
                  <span>{label}</span>
                </label>
              ))}
            </div>
          )}

          <div className="filter-group">
            <span>Среда</span>
            {[
              ['client', 'Клиент'],
              ['server', 'Сервер']
            ].map(([id, label]) => (
              <label className="check" key={id}>
                <input
                  type="checkbox"
                  checked={environment === id}
                  onChange={(e) => setEnvironment(e.target.checked ? id : '')}
                />
                <span>{label}</span>
              </label>
            ))}
          </div>

          <div className="filter-group categories">
            <span>Категории</span>
            {categories.slice(0, 18).map((cat) => (
              <label className="check" key={cat.name}>
                <input
                  type="checkbox"
                  checked={category === cat.name}
                  onChange={(e) => setCategory(e.target.checked ? cat.name : '')}
                />
                <span>{cat.name}</span>
              </label>
            ))}
          </div>
        </aside>

        <section className="catalog-results">
          <div className="catalog-toolbar">
            <span>Найдено: {total}</span>
            <label>
              Сортировка
              <select value={sort} onChange={(e) => setSort(e.target.value)}>
                {SORTS.map(([id, label]) => (
                  <option key={id} value={id}>
                    {label}
                  </option>
                ))}
              </select>
            </label>
          </div>

          {error && <div className="form-error">{error}</div>}
          <div className="catalog-grid">
            {items.map((item) => (
              <div
                className="catalog-card"
                key={item.id}
                role="button"
                tabIndex={0}
                onClick={() => openProject(item)}
                onKeyDown={(event) => {
                  if (event.target !== event.currentTarget) return
                  if (event.key === 'Enter' || event.key === ' ') {
                    event.preventDefault()
                    openProject(item)
                  }
                }}
              >
                <div className="catalog-cover">
                  {item.cover ? (
                    <img src={item.cover} alt="" loading="lazy" />
                  ) : (
                    <span className="catalog-cover-empty">{item.title.slice(0, 1)}</span>
                  )}
                  <span className="badge badge-rust catalog-badge">MR</span>
                </div>
                <div className="catalog-card-body">
                  <div className="catalog-title">{item.title}</div>
                  <div className="catalog-author">
                    {item.authorUrl ? (
                      <button
                        type="button"
                        className="catalog-author-link"
                        onClick={(event) => {
                          event.stopPropagation()
                          window.rust.shell.openExternal(item.authorUrl)
                        }}
                        title={`Профиль ${item.author} на Modrinth`}
                      >
                        {item.author}
                        <Icon name="external" size={10} />
                      </button>
                    ) : (
                      item.author
                    )}
                  </div>
                  <div className="catalog-stats">
                    <span>↓ {formatNumber(item.downloads)}</span>
                    <span>♥ {formatNumber(item.follows)}</span>
                  </div>
                  <p>{item.description}</p>
                </div>
              </div>
            ))}
          </div>
          {loading && <div className="empty-inline">Загрузка каталога…</div>}
          {!loading && items.length === 0 && !error && (
            <div className="empty-inline">Ничего не найдено.</div>
          )}
          {items.length > 0 && items.length < total && (
            <div className="load-more">
              <button className="btn btn-ghost" onClick={() => runSearch(true)} disabled={loading}>
                Показать ещё ({total - items.length})
              </button>
            </div>
          )}
        </section>
      </div>
    </div>
  )
}

function pickVersion(project, instance) {
  const versions = project.versions || []
  if (!instance) return versions[0] || null
  const loader = instance.loader !== 'vanilla' ? instance.loader : ''
  return (
    versions.find(
      (v) =>
        v.type === 'release' &&
        v.gameVersions.includes(instance.mcVersion) &&
        (!loader || v.loaders.includes(loader))
    ) ||
    versions.find((v) => v.gameVersions.includes(instance.mcVersion)) ||
    versions[0] ||
    null
  )
}

function checkCompatibility(project, version, instance) {
  if (project.projectType === 'modpack') {
    return version ? { ok: true } : { ok: false, reason: 'Выберите версию' }
  }
  if (!instance) return { ok: false, reason: 'Нет сборки для установки' }
  if (!version) return { ok: false, reason: 'Выберите версию' }
  if ((project.projectType === 'mod' || project.projectType === 'modpack') && instance.loader === 'vanilla') {
    return { ok: false, reason: 'Для мода нужна сборка с Fabric, Forge, NeoForge или Quilt' }
  }
  if (
    (project.projectType === 'mod' || project.projectType === 'modpack') &&
    instance.loader !== 'vanilla' &&
    !version.loaders.includes(instance.loader)
  ) {
    return { ok: false, reason: `Версия не поддерживает ${instance.loader}` }
  }
  if (!version.gameVersions.includes(instance.mcVersion)) {
    return { ok: false, reason: `Версия не поддерживает Minecraft ${instance.mcVersion}` }
  }
  return { ok: true }
}

function LinkButton({ label, url }) {
  return (
    <button className="link" onClick={() => window.rust.shell.openExternal(url)}>
      <Icon name="external" size={13} /> {label}
    </button>
  )
}

function formatNumber(n) {
  if (!n) return '0'
  if (n >= 1_000_000) return (n / 1_000_000).toFixed(1).replace('.0', '') + ' млн'
  if (n >= 1_000) return (n / 1_000).toFixed(1).replace('.0', '') + ' тыс.'
  return String(n)
}

function formatDate(value) {
  if (!value) return '—'
  return new Date(value).toLocaleDateString('ru-RU')
}
