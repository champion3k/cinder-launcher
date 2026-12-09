import { useEffect, useState } from 'react'
import { Icon } from '../components/Icons.jsx'
import CharacterViewer from '../components/CharacterViewer.jsx'

export default function Skins({ accounts, selectedAccount, onRefresh, onNavigate, notify }) {
  const [accountId, setAccountId] = useState(selectedAccount?.id || accounts[0]?.id || '')
  const [state, setState] = useState(null)
  const [loading, setLoading] = useState(false)
  const [busy, setBusy] = useState('')
  const [variant, setVariant] = useState('classic')
  const [texture, setTexture] = useState(null)
  const [autoRotate, setAutoRotate] = useState(false)
  const [viewKey, setViewKey] = useState(0)
  const [error, setError] = useState('')
  const [bust, setBust] = useState(Date.now())

  const account = accounts.find((a) => a.id === accountId) || selectedAccount || accounts[0] || null

  useEffect(() => {
    if (!account) {
      setState(null)
      return
    }
    let alive = true
    setLoading(true)
    setError('')
    window.rust.skins
      .state(account.id)
      .then((value) => {
        if (alive) setState(value)
      })
      .catch((e) => {
        if (alive) setError(e.message)
      })
      .finally(() => alive && setLoading(false))
    return () => {
      alive = false
    }
  }, [account?.id])

  useEffect(() => {
    if (!account) {
      setTexture(null)
      return undefined
    }
    let alive = true
    window.rust.skins
      .texture(account.id)
      .then((value) => {
        if (alive) setTexture(value?.url || null)
      })
      .catch(() => {
        if (alive) setTexture(null)
      })
    return () => {
      alive = false
    }
  }, [account?.id, bust])

  useEffect(() => {
    const active = state?.skins?.find((skin) => skin.state === 'ACTIVE')
    if (active?.variant) setVariant(active.variant === 'slim' ? 'slim' : 'classic')
  }, [state?.skins])

  async function upload() {
    if (!account) return
    setBusy('upload')
    try {
      const next = await window.rust.skins.upload(account.id, variant, account.type === 'offline')
      if (next) {
        setState(next)
        setBust(Date.now())
        await onRefresh()
        notify('Скин обновлён', 'success')
      }
    } catch (e) {
      notify(e.message, 'error')
    } finally {
      setBusy('')
    }
  }

  async function reset() {
    if (!account) return
    setBusy('reset')
    try {
      const next = await window.rust.skins.reset(account.id)
      setState(next)
      setBust(Date.now())
      notify('Скин сброшен', 'success')
    } catch (e) {
      notify(e.message, 'error')
    } finally {
      setBusy('')
    }
  }

  async function cape(capeId) {
    if (!account) return
    setBusy(capeId || 'cape-off')
    try {
      const next = await window.rust.skins.cape(account.id, capeId)
      setState(next)
      setBust(Date.now())
      notify(capeId ? 'Плащ выбран' : 'Плащ снят', 'success')
    } catch (e) {
      notify(e.message, 'error')
    } finally {
      setBusy('')
    }
  }

  if (!account) {
    return (
      <div className="page">
        <header className="page-head">
          <div>
            <div className="eyebrow">Внешний вид</div>
            <h1 className="page-title">Скины</h1>
          </div>
        </header>
        <div className="empty-panel">
          <h2>Сначала добавьте аккаунт</h2>
          <p>Скин меняется через Microsoft-аккаунт. Оффлайн-ник можно посмотреть локально.</p>
          <button className="btn btn-primary" onClick={() => onNavigate('accounts')}>
            Добавить аккаунт
          </button>
        </div>
      </div>
    )
  }

  const activeCape = state?.capes?.find((c) => c.state === 'ACTIVE')
  const previewSkin = texture || state?.preview || null

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <div className="eyebrow">Внешний вид</div>
          <h1 className="page-title">Скины и плащи</h1>
          <p className="page-sub">
            {account.type === 'msa'
              ? 'Скин и плащ применяются на аккаунте Microsoft и видны на серверах.'
              : 'Локальный скин виден только в лаунчере. В игре оффлайн-скин требует сервер с поддержкой скинов.'}
          </p>
        </div>
        <label className="select-inline">
          <span>Аккаунт</span>
          <select value={account.id} onChange={(e) => setAccountId(e.target.value)}>
            {accounts.map((a) => (
              <option key={a.id} value={a.id}>
                {a.name} · {a.type === 'msa' ? 'Microsoft' : 'оффлайн'}
              </option>
            ))}
          </select>
        </label>
      </header>

      {error && <div className="form-error">{error}</div>}

      <div className="skin-layout">
        <section className="skin-preview glass-panel">
          {previewSkin ? (
            <div className="skin-stage">
              <CharacterViewer
                key={`${variant}-${viewKey}`}
                skin={previewSkin}
                model={variant}
                animation="idle"
                speed={0.7}
                autoRotate={autoRotate}
                zoom={0.7}
                className="skin-character"
              />
              <span className="skin-viewer-hint">
                <Icon name="refresh" size={12} /> Потяните мышью, чтобы вращать
              </span>
            </div>
          ) : (
            <div className="skin-fallback visible">{account.name.slice(0, 1).toUpperCase()}</div>
          )}
          <div className="skin-name">
            {account.name}
            <span className={'badge ' + (account.type === 'msa' ? 'badge-ms' : 'badge-dim')}>
              {account.type === 'msa' ? 'Microsoft' : 'оффлайн'}
            </span>
          </div>
          {loading && <div className="skin-loading">Загрузка профиля…</div>}
        </section>

        <section className="skin-controls glass-panel">
          <h2>Скин</h2>
          <div className="skin-current">
            <span>Текущий вариант</span>
            <strong>
              {account.type === 'msa'
                ? state?.skins?.find((s) => s.state === 'ACTIVE')?.variant === 'slim'
                  ? 'Slim (Alex)'
                  : 'Classic (Steve)'
                : state?.preview
                  ? 'Локальный PNG'
                  : 'Стандартный'}
            </strong>
          </div>
          <label className="field">
            <span>Модель скина</span>
            <div className="segmented two">
              <button
                className={'segment' + (variant === 'classic' ? ' active' : '')}
                onClick={() => setVariant('classic')}
              >
                Classic
              </button>
              <button
                className={'segment' + (variant === 'slim' ? ' active' : '')}
                onClick={() => setVariant('slim')}
              >
                Slim
              </button>
            </div>
            <small className="hint">
              {variant === 'slim'
                ? 'Slim — узкие руки, как у Alex. Предпросмотр обновлён.'
                : 'Classic — широкие руки, как у Steve. Предпросмотр обновлён.'}
            </small>
          </label>
          <label className="check">
            <input
              type="checkbox"
              checked={autoRotate}
              onChange={(e) => setAutoRotate(e.target.checked)}
            />
            <span>Автоповорот модели</span>
          </label>
          <button
            className="btn btn-sm btn-ghost skin-reset-view"
            onClick={() => setViewKey((key) => key + 1)}
          >
            <Icon name="refresh" size={14} /> Вид спереди
          </button>
          <div className="row">
            <button className="btn btn-primary" onClick={upload} disabled={!!busy}>
              <Icon name="download" size={15} /> {busy === 'upload' ? 'Загрузка…' : 'Загрузить PNG'}
            </button>
            {account.type === 'msa' && (
              <button className="btn btn-ghost" onClick={reset} disabled={!!busy}>
                Сбросить
              </button>
            )}
          </div>
          <small className="hint">
            PNG 64×64 или 64×32. Файл не больше 1 МБ. Для Microsoft скин применяется сразу.
          </small>
          {account.type === 'offline' && state?.preview && (
            <div className="offline-skin">
              <img src={state.preview} alt="" />
              <div>
                <strong>Локальный скин</strong>
                <small>Сохранён в лаунчере. В игре применится только на сервере с поддержкой скинов.</small>
              </div>
            </div>
          )}

          {account.type === 'msa' && (
            <>
              <div className="skin-divider" />
              <div className="panel-head">
                <h2>Плащи</h2>
                {activeCape && <span className="badge badge-rust">активен</span>}
              </div>
              {loading ? (
                <div className="empty-inline small">Загрузка плащей…</div>
              ) : (
                <div className="cape-grid">
                  <button
                    className={'cape-card' + (!activeCape ? ' active' : '')}
                    onClick={() => cape(null)}
                    disabled={!!busy}
                  >
                    <div className="cape-placeholder">
                      <Icon name="x" size={18} />
                    </div>
                    <span>Без плаща</span>
                  </button>
                  {(state?.capes || []).map((item) => (
                    <button
                      key={item.id}
                      className={'cape-card' + (item.state === 'ACTIVE' ? ' active' : '')}
                      onClick={() => cape(item.id)}
                      disabled={!!busy}
                      title={item.alias}
                    >
                      <div className="cape-image">
                        {item.url ? (
                          <img
                            src={item.url}
                            alt={item.alias}
                            onError={(e) => {
                              e.currentTarget.style.display = 'none'
                            }}
                          />
                        ) : null}
                      </div>
                      <span>{item.alias || 'Плащ'}</span>
                    </button>
                  ))}
                  {!state?.capes?.length && (
                    <div className="empty-inline small span-2">
                      У аккаунта нет доступных плащей.
                    </div>
                  )}
                </div>
              )}
            </>
          )}
        </section>
      </div>
    </div>
  )
}
