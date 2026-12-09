import { useEffect, useRef, useState } from 'react'
import { Icon } from '../components/Icons.jsx'
import Modal from '../components/Modal.jsx'

export default function Accounts({ data, onRefresh, notify, settings, onNavigate }) {
  const [offlineName, setOfflineName] = useState('')
  const [adding, setAdding] = useState(false)
  const [elyLogin, setElyLogin] = useState('')
  const [elyPassword, setElyPassword] = useState('')
  const [addingEly, setAddingEly] = useState(false)
  const [msFlow, setMsFlow] = useState(null)
  const [msStatus, setMsStatus] = useState('starting')
  const [msError, setMsError] = useState('')
  const pollRef = useRef(null)

  const clientId = (settings?.clientId || '').trim()

  useEffect(() => {
    return () => {
      if (pollRef.current) clearTimeout(pollRef.current)
    }
  }, [])

  useEffect(() => {
    if (!msFlow || !msFlow.userCode) return
    let cancelled = false
    let delay = Math.max(3, msFlow.interval || 5) * 1000

    async function tick() {
      if (cancelled) return
      try {
        const result = await window.rust.accounts.msPoll(msFlow.flowId)
        if (cancelled) return
        if (result.status === 'pending') {
          delay = Math.max(3, result.interval || 5) * 1000
          pollRef.current = setTimeout(tick, delay)
        } else if (result.status === 'done') {
          setMsStatus('done')
          await onRefresh()
          notify(`Вошли как ${result.account.name}`, 'success')
          setTimeout(() => {
            if (!cancelled) closeFlow()
          }, 900)
        } else {
          setMsStatus('error')
          setMsError(result.message || 'Не удалось войти')
        }
      } catch (e) {
        if (!cancelled) {
          setMsStatus('error')
          setMsError(e.message)
        }
      }
    }

    pollRef.current = setTimeout(tick, delay)
    return () => {
      cancelled = true
      if (pollRef.current) clearTimeout(pollRef.current)
    }
  }, [msFlow?.flowId])

  function closeFlow() {
    if (pollRef.current) clearTimeout(pollRef.current)
    setMsFlow(null)
    setMsStatus('starting')
    setMsError('')
  }

  async function addOffline() {
    setAdding(true)
    try {
      await window.rust.accounts.addOffline(offlineName)
      setOfflineName('')
      await onRefresh()
      notify('Оффлайн-аккаунт добавлен', 'success')
    } catch (e) {
      notify(e.message, 'error')
    } finally {
      setAdding(false)
    }
  }

  async function addEly() {
    setAddingEly(true)
    try {
      const account = await window.rust.accounts.elyAuthenticate(elyLogin, elyPassword)
      setElyLogin('')
      setElyPassword('')
      await onRefresh()
      notify(`Вошли как ${account.name} (Ely.by)`, 'success')
    } catch (e) {
      notify(typeof e === 'string' ? e : e?.message || 'Ошибка входа', 'error')
    } finally {
      setAddingEly(false)
    }
  }

  async function startMicrosoft() {
    setMsStatus('starting')
    setMsError('')
    try {
      const flow = await window.rust.accounts.msStart()
      setMsFlow(flow)
      setMsStatus('waiting')
    } catch (e) {
      setMsStatus('error')
      setMsError(e.message)
      setMsFlow({ flowId: 'local', userCode: '', verificationUri: '', interval: 5 })
    }
  }

  async function selectAccount(id) {
    try {
      await window.rust.accounts.select(id)
      await onRefresh()
    } catch (e) {
      notify(e.message, 'error')
    }
  }

  async function removeAccount(id, name) {
    if (!window.confirm(`Удалить аккаунт «${name}»?`)) return
    try {
      await window.rust.accounts.remove(id)
      await onRefresh()
      notify('Аккаунт удалён', 'success')
    } catch (e) {
      notify(e.message, 'error')
    }
  }

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <div className="eyebrow">Игровые профили</div>
          <h1 className="page-title">Аккаунты</h1>
          <p className="page-sub">
            Microsoft — для лицензионных серверов и скинов. Ely.by — бесплатные скины и ник. Оффлайн
            — для одиночной игры и серверов без проверки лицензии.
          </p>
        </div>
      </header>

      <div className="accounts-grid">
        <section className="panel">
          <div className="panel-head">
            <h2>Сохранённые</h2>
            <span className="panel-count">{data.accounts.length}</span>
          </div>
          <div className="account-list">
            {data.accounts.length === 0 && (
              <div className="empty-inline">Пока пусто. Добавьте оффлайн-ник ниже.</div>
            )}
            {data.accounts.map((account) => (
              <div
                className={'account-row' + (data.selected === account.id ? ' selected' : '')}
                key={account.id}
              >
                {account.type !== 'ely' ? (
                  <img
                    className="avatar"
                    src={`https://minotar.net/helm/${account.uuid}/64.png`}
                    alt=""
                    onError={(e) => {
                      e.currentTarget.src =
                        'data:image/svg+xml;utf8,<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><rect width="64" height="64" fill="%23231c18"/><text x="32" y="41" font-size="28" text-anchor="middle" fill="%23d9531e" font-family="sans-serif">' +
                        encodeURIComponent(account.name.slice(0, 1).toUpperCase()) +
                        '</text></svg>'
                    }}
                  />
                ) : (
                  <span className="avatar avatar-letter">
                    {account.name.slice(0, 1).toUpperCase()}
                  </span>
                )}
                <div className="account-main">
                  <strong>{account.name}</strong>
                  <div className="account-sub">
                    <span
                      className={
                        'badge ' +
                        (account.type === 'msa'
                          ? 'badge-ms'
                          : account.type === 'ely'
                            ? 'badge-ely'
                            : 'badge-dim')
                      }
                    >
                      {account.type === 'msa'
                        ? 'Microsoft'
                        : account.type === 'ely'
                          ? 'Ely.by'
                          : 'Оффлайн'}
                    </span>
                    {data.selected === account.id && (
                      <span className="badge badge-rust">основной</span>
                    )}
                  </div>
                </div>
                {data.selected !== account.id && (
                  <button className="btn btn-sm btn-ghost" onClick={() => selectAccount(account.id)}>
                    Выбрать
                  </button>
                )}
                <button
                  className="icon-btn danger"
                  title="Удалить"
                  onClick={() => removeAccount(account.id, account.name)}
                >
                  <Icon name="trash" size={16} />
                </button>
              </div>
            ))}
          </div>
        </section>

        <section className="panel">
          <div className="panel-head">
            <h2>Добавить оффлайн</h2>
          </div>
          <form
            className="stack"
            onSubmit={(e) => {
              e.preventDefault()
              addOffline()
            }}
          >
            <label className="field">
              <span>Ник</span>
              <input
                value={offlineName}
                onChange={(e) => setOfflineName(e.target.value)}
                placeholder="Steve"
                maxLength={16}
              />
              <small className="hint">3–16 символов: латиница, цифры, подчёркивание.</small>
            </label>
            <button className="btn btn-primary" type="submit" disabled={adding || !offlineName.trim()}>
              {adding ? 'Добавление…' : 'Добавить аккаунт'}
            </button>
          </form>
        </section>
      </div>

      <section className="panel">
        <div className="panel-head">
          <h2>
            <Icon name="user" size={18} /> Вход Ely.by
          </h2>
          <span className="badge badge-ely">бесплатные скины и ник</span>
        </div>
        <form
          className="stack"
          onSubmit={(e) => {
            e.preventDefault()
            if (elyLogin.trim() && elyPassword) addEly()
          }}
        >
          <label className="field">
            <span>Логин</span>
            <input
              value={elyLogin}
              onChange={(e) => setElyLogin(e.target.value)}
              placeholder="ник на ely.by"
              spellCheck={false}
              autoComplete="off"
            />
          </label>
          <label className="field">
            <span>Пароль</span>
            <input
              type="password"
              value={elyPassword}
              onChange={(e) => setElyPassword(e.target.value)}
              placeholder="пароль от ely.by"
              autoComplete="new-password"
            />
          </label>
          <button
            className="btn btn-primary"
            type="submit"
            disabled={addingEly || !elyLogin.trim() || !elyPassword}
          >
            {addingEly ? 'Вход…' : 'Войти через Ely.by'}
          </button>
          <small className="hint">
            Запускает Minecraft с authlib-injector на серверы сессий Ely.by — скины и плащи Ely.by
            работают на любых серверах. Пароль не сохраняется: хранится только сессионный токен
            (DPAPI). Нет аккаунта?{' '}
            <button
              className="link"
              type="button"
              onClick={() => window.rust.shell.openExternal('https://ely.by')}
            >
              ely.by
            </button>
          </small>
        </form>
      </section>

      <section className="panel ms-panel">
        <div className="panel-head">
          <h2>
            <Icon name="microsoft" size={18} /> Вход Microsoft
          </h2>
          {clientId ? <span className="badge badge-live">Client ID задан</span> : null}
        </div>
        {!clientId ? (
          <div className="stack">
            <p className="muted">
              Для входа нужен свой Azure Client ID. Это бесплатно: создайте приложение в Azure,
              включите «Allow public client flows» и вставьте ID в настройки.
            </p>
            <div className="row">
              <button className="btn btn-primary" onClick={() => onNavigate('settings')}>
                Перейти в настройки
              </button>
              <button
                className="btn btn-ghost"
                onClick={() =>
                  window.rust.shell.openExternal(
                    'https://portal.azure.com/#view/Microsoft_AAD_IAM/ActiveDirectoryMenuBlade/~/RegisteredApps'
                  )
                }
              >
                <Icon name="external" size={15} /> Azure Portal
              </button>
            </div>
          </div>
        ) : (
          <div className="row">
            <button className="btn btn-primary" onClick={startMicrosoft}>
              <Icon name="microsoft" size={16} /> Войти через Microsoft
            </button>
            <small className="hint">
              Пароль вводится на сайте Microsoft. Лаунчер хранит только refresh-токен, зашифрованный
              Windows DPAPI.
            </small>
          </div>
        )}
      </section>

      {msFlow && (
        <Modal
          title="Вход Microsoft"
          subtitle="Код действует несколько минут. Не закрывайте окно до завершения."
          onClose={closeFlow}
          width={540}
          footer={
            <>
              <span className="spacer" />
              <button className="btn btn-ghost" onClick={closeFlow}>
                Отмена
              </button>
            </>
          }
        >
          {msStatus === 'error' ? (
            <div className="form-error">{msError}</div>
          ) : msStatus === 'done' ? (
            <div className="ms-done">
              <Icon name="check" size={30} />
              <h3>Готово</h3>
              <p>Аккаунт добавлен.</p>
            </div>
          ) : (
            <div className="device-flow">
              <div className="ms-code">{msFlow.userCode || '…'}</div>
              <p>
                1. Откройте{' '}
                <button
                  className="link"
                  onClick={() => window.rust.shell.openExternal(msFlow.verificationUri)}
                >
                  {msFlow.verificationUri}
                </button>
              </p>
              <p>2. Введите код и подтвердите вход.</p>
              <div className="ms-wait">
                <span className="spinner" /> Ждём подтверждения…
              </div>
            </div>
          )}
        </Modal>
      )}
    </div>
  )
}
