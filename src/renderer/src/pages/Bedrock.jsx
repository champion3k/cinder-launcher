import { useEffect, useState } from 'react'
import { Icon } from '../components/Icons.jsx'

function errorText(error) {
  const raw = String(typeof error === 'string' ? error : error?.message || error || '')
  return raw.replace(/^Error invoking remote method '[^']+': (Error: )?/, '') || 'Неизвестная ошибка'
}

export default function Bedrock({ notify }) {
  const [state, setState] = useState(null)
  const [loading, setLoading] = useState(true)
  const [launching, setLaunching] = useState(false)
  const [installing, setInstalling] = useState(false)
  const [name, setName] = useState('')
  const [host, setHost] = useState('')
  const [port, setPort] = useState('19132')

  useEffect(() => {
    let alive = true
    window.rust.bedrock
      .status()
      .then((value) => {
        if (alive) setState(value)
      })
      .catch((e) => {
        if (alive) notify(errorText(e), 'error')
      })
      .finally(() => {
        if (alive) setLoading(false)
      })
    return () => {
      alive = false
    }
  }, [notify])

  async function refresh() {
    setLoading(true)
    try {
      setState(await window.rust.bedrock.status())
    } catch (e) {
      notify(errorText(e), 'error')
    } finally {
      setLoading(false)
    }
  }

  async function launch(withServer) {
    if (launching) return
    setLaunching(true)
    try {
      const server = withServer
        ? { name: name.trim() || 'Сервер', host: host.trim(), port: Number(port) || 19132 }
        : null
      await window.rust.bedrock.launch(server)
      notify(withServer ? 'Bedrock запускается с добавлением сервера' : 'Bedrock запускается', 'success')
    } catch (e) {
      notify(errorText(e), 'error')
    } finally {
      setLaunching(false)
    }
  }

  async function installFromFile() {
    if (installing) return
    setInstalling(true)
    try {
      const result = await window.rust.bedrock.installAppx()
      if (result?.canceled) return
      notify('Пакет Bedrock установлен', 'success')
      await refresh()
    } catch (e) {
      notify(errorText(e), 'error')
    } finally {
      setInstalling(false)
    }
  }

  function openStore() {
    try {
      window.rust.bedrock.openStore()
    } catch (e) {
      notify(errorText(e), 'error')
    }
  }

  const installed = state?.packages?.length > 0

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <div className="eyebrow">Bedrock Edition</div>
          <h1 className="page-title">Bedrock</h1>
          <p className="page-sub">
            Официальная Windows-версия: запуск установленной игры, серверы и установка из пакета.
          </p>
        </div>
        <button className="btn btn-ghost" onClick={refresh} disabled={loading}>
          <Icon name="refresh" size={15} /> Обновить
        </button>
      </header>

      <section className="panel span-2 bedrock-status">
        <div className="panel-head">
          <h2>
            <Icon name="bed" size={18} /> Статус игры
          </h2>
          {state && (
            <span className={'badge ' + (installed ? 'badge-good' : 'badge-dim')}>
              {loading ? 'проверяю…' : installed ? 'установлена' : 'не установлена'}
            </span>
          )}
        </div>

        {loading && !state && <div className="empty-inline">Проверяю установку…</div>}

        {state && installed && (
          <>
            <div className="bedrock-packages">
              {state.packages.map((packageItem) => (
                <div className="java-row" key={packageItem.identity}>
                  <span className="java-dot good" />
                  <div>
                    <strong>
                      {packageItem.identity === 'Microsoft.MinecraftWindowsBeta'
                        ? 'Bedrock Preview'
                        : 'Minecraft Bedrock'}{' '}
                      {packageItem.version}
                    </strong>
                    <div className="mono small">{packageItem.identity}</div>
                  </div>
                </div>
              ))}
            </div>
            <div className="row">
              <button className="btn btn-primary" onClick={() => launch(false)} disabled={launching}>
                <Icon name="play" size={16} /> {launching ? 'Запуск…' : 'Играть'}
              </button>
            </div>
          </>
        )}

        {state && !installed && (
          <div className="bedrock-guide">
            <div className="horizon-note">
              <strong>Как установить Bedrock</strong>
              <span>
                1. Купите и установите игру из Microsoft Store (кнопка ниже), либо выберите уже
                скачанный пакет .appx/.msix — лаунчер установит его без Store.
              </span>
              <span>
                2. Аккаунт Microsoft для Bedrock вводится внутри самой игры или в приложении Xbox —
                лаунчер в аккаунт не входит.
              </span>
              <span>
                3. Нужны Windows 10/11 и включённая UWP-поддержка. Без покупки игра запустится в
                демо-режиме.
              </span>
            </div>
            <div className="row">
              <button className="btn btn-primary" onClick={openStore}>
                <Icon name="external" size={15} /> Открыть Microsoft Store
              </button>
              <button className="btn btn-ghost" onClick={installFromFile} disabled={installing}>
                <Icon name="download" size={15} />
                {installing ? 'Установка…' : 'Установить из файла'}
              </button>
            </div>
          </div>
        )}
      </section>

      {state && installed && (
        <section className="panel span-2">
          <div className="panel-head">
            <h2>Присоединиться к серверу</h2>
            <span className="badge badge-dim">сервер добавится в список игры</span>
          </div>
          <form
            className="server-add glass-panel"
            onSubmit={(e) => {
              e.preventDefault()
              if (host.trim()) launch(true)
            }}
          >
            <label className="field">
              <span>Название</span>
              <input value={name} onChange={(e) => setName(e.target.value)} placeholder="Мой сервер" />
            </label>
            <label className="field grow">
              <span>Адрес</span>
              <input
                value={host}
                onChange={(e) => setHost(e.target.value)}
                placeholder="play.example.net"
                spellCheck={false}
              />
            </label>
            <label className="field port">
              <span>Порт</span>
              <input value={port} onChange={(e) => setPort(e.target.value)} inputMode="numeric" />
            </label>
            <button className="btn btn-primary" type="submit" disabled={launching || !host.trim()}>
              <Icon name="play" size={14} /> Играть
            </button>
            <button
              className="btn btn-ghost"
              type="button"
              disabled={launching || !host.trim()}
              onClick={async () => {
                try {
                  await window.rust.bedrock.launch({
                    name: name.trim() || 'Сервер',
                    host: host.trim(),
                    port: Number(port) || 19132
                  })
                  notify('Сервер добавлен в список Bedrock', 'success')
                } catch (e) {
                  notify(errorText(e), 'error')
                }
              }}
            >
              <Icon name="plus" size={14} /> Добавить
            </button>
          </form>
          <small className="hint">
            Формат адреса: имя|адрес:порт добавляется через протокол minecraft://. Сервер появится в
            списке «Друзья → Серверы» внутри игры.
          </small>
        </section>
      )}

      <section className="panel span-2 about">
        <div>
          <strong>Minecraft Bedrock Edition</strong> — отдельная игра от Java Edition. Лаунчер
          запускает её через протокол Windows и не управляет её аккаунтами и лицензиями.
        </div>
        <div className="mono small">identity: Microsoft.MinecraftUWP · порт по умолчанию 19132 (UDP)</div>
      </section>
    </div>
  )
}
