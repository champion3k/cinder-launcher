import { useEffect, useMemo, useRef, useState } from 'react'
import { Icon } from '../components/Icons.jsx'
import Modal from '../components/Modal.jsx'
import { ACCENTS, THEMES, themeById } from '../theme.js'

const SECTIONS = {
  appearance: { label: 'Тема и акцент', hint: 'Цвета интерфейса', icon: 'sparkles' },
  backgrounds: { label: 'Фоны', hint: 'Сцена или своя картинка', icon: 'image' },
  window: { label: 'Окно и трей', hint: 'Автозапуск, поверх окон', icon: 'maximize' },
  updates: { label: 'Обновления', hint: 'Фид лаунчера', icon: 'refresh' },
  data: { label: 'Данные', hint: 'Папки и версии', icon: 'folder' },
  java: { label: 'Java и память', hint: 'Поиск, лимиты ОЗУ', icon: 'java' },
  game: { label: 'Игра', hint: 'Окно, версии, папка', icon: 'play' },
  account: { label: 'Аккаунты', hint: 'Вход Microsoft', icon: 'user' },
  integrations: { label: 'Интеграции', hint: 'Discord Rich Presence', icon: 'external' }
}

const NAV_GROUPS = [
  { label: 'Лаунчер', ids: ['appearance', 'backgrounds', 'window', 'updates', 'data'] },
  { label: 'Игра', ids: ['java', 'game', 'account', 'integrations'] }
]

const NAV_ITEMS = [
  ['search', 'Поиск', 'search'],
  ['mods', 'Моды', 'puzzle'],
  ['bedrock', 'Bedrock', 'bed'],
  ['skins', 'Скины', 'user'],
  ['gallery', 'Скриншоты', 'image'],
  ['stats', 'Статистика', 'chart'],
  ['servers', 'Серверы', 'server']
]

const MEMORY_PRESETS = [2048, 4096, 6144, 8192, 12288]

const DEFAULTS = {
  clientId: '',
  memoryMb: 4096,
  javaPath: '',
  autoJava: true,
  renderDistance: 12,
  guiScale: 2,
  maxFps: 120,
  fullscreen: false,
  backupWorlds: true,
  backupKeep: 5,
  discordClientId: '',
  updateFeedUrl: '',
  githubRepo: '',
  gameWidth: 1280,
  gameHeight: 720,
  forceFullscreen: false,
  useCommonGameDir: false,
  commonGameDir: '',
  gpuPreference: 'auto',
  autoMemory: false,
  eventJournal: 'off',
  showFullCommand: false,
  onLaunchAction: 'none',
  crashAnalysis: true,
  launcherWidth: 0,
  launcherHeight: 0,
  versionFilters: { snapshots: true, old: false, experimental: false },
  notifyNew: { releases: true, snapshots: false },
  theme: 'cinder',
  accentColor: '#e2591f',
  bgDim: 45,
  bgBlur: 0,
  glassOpacity: 62,
  glassBlur: 22,
  uiScale: 100,
  density: 'normal',
  interfaceStyle: 'classic',
  reduceMotion: false,
  pauseInBackground: true,
  alwaysOnTop: false,
  windowOpacity: 100,
  closeToTray: false,
  launchAtStartup: false,
  navVisibility: {}
}

const FORM_KEYS = [
  'clientId',
  'memoryMb',
  'javaPath',
  'autoJava',
  'renderDistance',
  'guiScale',
  'maxFps',
  'fullscreen',
  'backupWorlds',
  'backupKeep',
  'discordClientId',
  'updateFeedUrl',
  'githubRepo',
  'gameWidth',
  'gameHeight',
  'forceFullscreen',
  'useCommonGameDir',
  'commonGameDir',
  'gpuPreference',
  'autoMemory',
  'eventJournal',
  'showFullCommand',
  'onLaunchAction',
  'crashAnalysis',
  'launcherWidth',
  'launcherHeight'
]

function clampNumber(value, min, max, fallback) {
  const num = Number(value)
  if (Number.isNaN(num)) return fallback
  return Math.max(min, Math.min(max, num))
}

function Switch({ checked, onChange, title }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      title={title}
      className={'st-switch' + (checked ? ' on' : '')}
      onClick={() => onChange(!checked)}
    >
      <span className="st-switch-track">
        <span className="st-switch-knob" />
      </span>
    </button>
  )
}

function ToggleRow({ title, desc, checked, onChange, titleExtra }) {
  return (
    <div className="st-togrow">
      <div className="st-togrow-text">
        <strong>
          {title}
          {titleExtra}
        </strong>
        {desc && <small>{desc}</small>}
      </div>
      <Switch checked={checked} onChange={onChange} />
    </div>
  )
}

function Slider({ label, min, max, step = 1, value, onChange, unit, hint, numberInput }) {
  const percent = ((Math.min(max, Math.max(min, value)) - min) / (max - min)) * 100
  return (
    <div className="st-slider">
      <div className="st-slider-head">
        <span>{label}</span>
        <div className="st-slider-value">
          {numberInput}
          <output>{value}{unit}</output>
        </div>
      </div>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        style={{ '--fill': `${percent}%` }}
        onChange={(e) => onChange(Number(e.target.value))}
      />
      {hint && <small className="hint">{hint}</small>}
    </div>
  )
}

function Segmented({ value, options, onChange, size = 'three' }) {
  return (
    <div className={'segmented ' + size}>
      {options.map(([id, label]) => (
        <button
          key={id}
          type="button"
          className={'segment' + (value === id ? ' active' : '')}
          onClick={() => onChange(id)}
        >
          {label}
        </button>
      ))}
    </div>
  )
}

function Section({ id, icon, title, desc, extra, active, children }) {
  return (
    <section
      className="st-section"
      id={'st-' + id}
      style={active ? undefined : { display: 'none' }}
    >
      <div className="st-sec-head">
        <div className="st-sec-icon">
          <Icon name={icon} size={17} />
        </div>
        <div className="st-sec-title">
          <h2>{title}</h2>
          {desc && <p>{desc}</p>}
        </div>
        {extra && <div className="st-sec-extra">{extra}</div>}
      </div>
      <div className="st-sec-body">{children}</div>
    </section>
  )
}

export default function Settings({ settings, onSave, onSaveSilent, backgroundUrl, notify }) {
  const [form, setForm] = useState(() => ({
    clientId: settings?.clientId || '',
    memoryMb: settings?.memoryMb || 4096,
    javaPath: settings?.javaPath || '',
    autoJava: settings?.autoJava !== false,
    renderDistance: settings?.renderDistance ?? 12,
    guiScale: settings?.guiScale ?? 2,
    maxFps: settings?.maxFps ?? 120,
    fullscreen: !!settings?.fullscreen,
    backupWorlds: settings?.backupWorlds !== false,
    backupKeep: settings?.backupKeep ?? 5,
    discordClientId: settings?.discordClientId || '',
    updateFeedUrl: settings?.updateFeedUrl || '',
    githubRepo: settings?.githubRepo || '',
    gameWidth: settings?.gameWidth ?? 1280,
    gameHeight: settings?.gameHeight ?? 720,
    forceFullscreen: !!settings?.forceFullscreen,
    useCommonGameDir: !!settings?.useCommonGameDir,
    commonGameDir: settings?.commonGameDir || '',
    gpuPreference: settings?.gpuPreference || 'auto',
    autoMemory: !!settings?.autoMemory,
    eventJournal: settings?.eventJournal || 'off',
    showFullCommand: !!settings?.showFullCommand,
    onLaunchAction: settings?.onLaunchAction || 'none',
    crashAnalysis: settings?.crashAnalysis !== false,
    launcherWidth: settings?.launcherWidth ?? 0,
    launcherHeight: settings?.launcherHeight ?? 0
  }))
  const [theme, setTheme] = useState(settings?.theme || 'cinder')
  const [scene, setScene] = useState(settings?.scene || settings?.theme || 'cinder')
  const [accentColor, setAccentColor] = useState(settings?.accentColor || '#e2591f')
  const [bgDim, setBgDim] = useState(settings?.bgDim ?? 45)
  const [bgBlur, setBgBlur] = useState(settings?.bgBlur ?? 0)
  const [glassOpacity, setGlassOpacity] = useState(settings?.glassOpacity ?? 62)
  const [glassBlur, setGlassBlur] = useState(settings?.glassBlur ?? 22)
  const [uiScale, setUiScale] = useState(settings?.uiScale ?? 100)
  const [density, setDensity] = useState(settings?.density || 'normal')
  const [interfaceStyle, setInterfaceStyle] = useState(settings?.interfaceStyle || 'classic')
  const [reduceMotion, setReduceMotion] = useState(!!settings?.reduceMotion)
  const [pauseInBackground, setPauseInBackground] = useState(settings?.pauseInBackground !== false)
  const [alwaysOnTop, setAlwaysOnTop] = useState(!!settings?.alwaysOnTop)
  const [windowOpacity, setWindowOpacity] = useState(settings?.windowOpacity ?? 100)
  const [closeToTray, setCloseToTray] = useState(!!settings?.closeToTray)
  const [launchAtStartup, setLaunchAtStartup] = useState(!!settings?.launchAtStartup)
  const [navVisibility, setNavVisibility] = useState(settings?.navVisibility || {})

  const [javaList, setJavaList] = useState([])
  const [scanning, setScanning] = useState(false)
  const [saving, setSaving] = useState(false)
  const [info, setInfo] = useState(null)
  const [showGuide, setShowGuide] = useState(false)
  const [confirmReset, setConfirmReset] = useState(false)
  const [activeSection, setActiveSection] = useState('appearance')
  const [updateInfo, setUpdateInfo] = useState(null)
  const [checkingUpdate, setCheckingUpdate] = useState(false)
  const [downloadingUpdate, setDownloadingUpdate] = useState(false)
  const [versionFilters, setVersionFilters] = useState(settings?.versionFilters || {})
  const [notifyNew, setNotifyNew] = useState(settings?.notifyNew || {})
  const [ramInfo, setRamInfo] = useState(null)
  const contentRef = useRef(null)

  useEffect(() => {
    setForm({
      clientId: settings?.clientId || '',
      memoryMb: settings?.memoryMb || 4096,
      javaPath: settings?.javaPath || '',
      autoJava: settings?.autoJava !== false,
      renderDistance: settings?.renderDistance ?? 12,
      guiScale: settings?.guiScale ?? 2,
      maxFps: settings?.maxFps ?? 120,
      fullscreen: !!settings?.fullscreen,
      backupWorlds: settings?.backupWorlds !== false,
      backupKeep: settings?.backupKeep ?? 5,
      discordClientId: settings?.discordClientId || '',
      updateFeedUrl: settings?.updateFeedUrl || '',
      githubRepo: settings?.githubRepo || '',
      gameWidth: settings?.gameWidth ?? 1280,
      gameHeight: settings?.gameHeight ?? 720,
      forceFullscreen: !!settings?.forceFullscreen,
      useCommonGameDir: !!settings?.useCommonGameDir,
      commonGameDir: settings?.commonGameDir || '',
      gpuPreference: settings?.gpuPreference || 'auto',
      autoMemory: !!settings?.autoMemory,
      eventJournal: settings?.eventJournal || 'off',
      showFullCommand: !!settings?.showFullCommand,
      onLaunchAction: settings?.onLaunchAction || 'none',
      crashAnalysis: settings?.crashAnalysis !== false,
      launcherWidth: settings?.launcherWidth ?? 0,
      launcherHeight: settings?.launcherHeight ?? 0
    })
    setTheme(settings?.theme || 'cinder')
    setScene(settings?.scene || settings?.theme || 'cinder')
    setAccentColor(settings?.accentColor || '#e2591f')
    setBgDim(settings?.bgDim ?? 45)
    setBgBlur(settings?.bgBlur ?? 0)
    setGlassOpacity(settings?.glassOpacity ?? 62)
    setGlassBlur(settings?.glassBlur ?? 22)
    setUiScale(settings?.uiScale ?? 100)
    setDensity(settings?.density || 'normal')
    setInterfaceStyle(settings?.interfaceStyle || 'classic')
    setReduceMotion(!!settings?.reduceMotion)
    setPauseInBackground(settings?.pauseInBackground !== false)
    setAlwaysOnTop(!!settings?.alwaysOnTop)
    setWindowOpacity(settings?.windowOpacity ?? 100)
    setCloseToTray(!!settings?.closeToTray)
    setLaunchAtStartup(!!settings?.launchAtStartup)
    setNavVisibility(settings?.navVisibility || {})
  }, [settings])

  useEffect(() => {
    window.rust.app.info().then(setInfo).catch(() => {})
    window.rust.system.info().then(setRamInfo).catch(() => {})
    scanJava()
  }, [])

  useEffect(() => {
    setVersionFilters(settings?.versionFilters || {})
    setNotifyNew(settings?.notifyNew || {})
  }, [settings])

  function toggleFilter(key, value) {
    const next = { ...(settings?.versionFilters || {}), ...versionFilters, [key]: value }
    setVersionFilters(next)
    preview({ versionFilters: next })
  }

  function toggleNotify(key, value) {
    const next = { ...(settings?.notifyNew || {}), ...notifyNew, [key]: value }
    setNotifyNew(next)
    preview({ notifyNew: next })
  }

  async function pickCommonDir() {
    try {
      const path = await window.rust.system.pickFolder()
      if (path) setField('commonGameDir', path)
    } catch (e) {
      notify(typeof e === 'string' ? e : e?.message || 'Ошибка выбора папки', 'error')
    }
  }

  const dirty = useMemo(() => {
    const normalized = {
      clientId: (form.clientId || '').trim(),
      memoryMb: clampNumber(form.memoryMb, 1024, 32768, 4096),
      javaPath: form.autoJava ? '' : form.javaPath,
      autoJava: !!form.autoJava,
      renderDistance: clampNumber(form.renderDistance, 2, 32, 12),
      guiScale: clampNumber(form.guiScale, 0, 4, 2),
      maxFps: clampNumber(form.maxFps, 30, 260, 120),
      fullscreen: !!form.fullscreen,
      backupWorlds: !!form.backupWorlds,
      backupKeep: clampNumber(form.backupKeep, 1, 20, 5),
      discordClientId: (form.discordClientId || '').trim(),
      updateFeedUrl: (form.updateFeedUrl || '').trim(),
      githubRepo: (form.githubRepo || '').trim(),
      gameWidth: clampNumber(form.gameWidth, 0, 7680, 1280),
      gameHeight: clampNumber(form.gameHeight, 0, 4320, 720),
      forceFullscreen: !!form.forceFullscreen,
      useCommonGameDir: !!form.useCommonGameDir,
      commonGameDir: (form.commonGameDir || '').trim(),
      gpuPreference: form.gpuPreference || 'auto',
      autoMemory: !!form.autoMemory,
      eventJournal: form.eventJournal || 'off',
      showFullCommand: !!form.showFullCommand,
      onLaunchAction: form.onLaunchAction || 'none',
      crashAnalysis: !!form.crashAnalysis,
      launcherWidth: clampNumber(form.launcherWidth, 0, 7680, 0),
      launcherHeight: clampNumber(form.launcherHeight, 0, 4320, 0)
    }
    return FORM_KEYS.some((key) => {
      const current = normalized[key]
      const saved = settings?.[key]
      if (typeof current === 'boolean') return current !== !!saved
      if (typeof current === 'number') return current !== Number(saved ?? DEFAULTS[key])
      return current !== String(saved ?? DEFAULTS[key])
    })
  }, [form, settings])

  function setField(key, value) {
    setForm((prev) => ({ ...prev, [key]: value }))
  }

  async function scanJava() {
    setScanning(true)
    try {
      const list = await window.rust.java.scan()
      setJavaList(list)
    } catch (e) {
      notify('Не удалось просканировать Java: ' + e.message, 'error')
    } finally {
      setScanning(false)
    }
  }

  async function browseJava() {
    try {
      const path = await window.rust.java.browse()
      if (path) {
        setField('javaPath', path)
        setField('autoJava', false)
      }
    } catch (e) {
      notify(e.message, 'error')
    }
  }

  async function save() {
    setSaving(true)
    try {
      await onSave({
        clientId: form.clientId.trim(),
        memoryMb: clampNumber(form.memoryMb, 1024, 32768, 4096),
        javaPath: form.autoJava ? '' : form.javaPath,
        autoJava: !!form.autoJava,
        renderDistance: clampNumber(form.renderDistance, 2, 32, 12),
        guiScale: clampNumber(form.guiScale, 0, 4, 2),
        maxFps: clampNumber(form.maxFps, 30, 260, 120),
        fullscreen: !!form.fullscreen,
        backupWorlds: !!form.backupWorlds,
        backupKeep: clampNumber(form.backupKeep, 1, 20, 5),
        discordClientId: form.discordClientId.trim(),
        updateFeedUrl: form.updateFeedUrl.trim(),
        githubRepo: form.githubRepo.trim(),
        gameWidth: clampNumber(form.gameWidth, 0, 7680, 1280),
        gameHeight: clampNumber(form.gameHeight, 0, 4320, 720),
        forceFullscreen: !!form.forceFullscreen,
        useCommonGameDir: !!form.useCommonGameDir,
        commonGameDir: (form.commonGameDir || '').trim(),
        gpuPreference: form.gpuPreference || 'auto',
        autoMemory: !!form.autoMemory,
        eventJournal: form.eventJournal || 'off',
        showFullCommand: !!form.showFullCommand,
        onLaunchAction: form.onLaunchAction || 'none',
        crashAnalysis: !!form.crashAnalysis,
        launcherWidth: clampNumber(form.launcherWidth, 0, 7680, 0),
        launcherHeight: clampNumber(form.launcherHeight, 0, 4320, 0),
        theme,
        accentColor,
        bgDim: Number(bgDim),
        bgBlur: Number(bgBlur),
        glassOpacity: Number(glassOpacity),
        glassBlur: Number(glassBlur),
        uiScale: Number(uiScale),
        density,
        interfaceStyle,
        reduceMotion,
        pauseInBackground,
        alwaysOnTop,
        windowOpacity: Number(windowOpacity),
        closeToTray,
        launchAtStartup,
        navVisibility
      })
    } catch (e) {
      notify(e.message, 'error')
    } finally {
      setSaving(false)
    }
  }

  async function checkUpdate(silent = false) {
    setCheckingUpdate(true)
    try {
      const patch = {}
      if (form.updateFeedUrl.trim() !== (settings?.updateFeedUrl || '')) {
        patch.updateFeedUrl = form.updateFeedUrl.trim()
      }
      if (form.githubRepo.trim() !== (settings?.githubRepo || '')) {
        patch.githubRepo = form.githubRepo.trim()
      }
      if (Object.keys(patch).length) await onSaveSilent?.(patch)
      const result = await window.rust.updates.check()
      setUpdateInfo(result)
      if (silent) {
        if (result?.available) notify(`Доступна версия ${result.latest} — скачайте в «Обновлениях»`, 'warn')
      } else if (!result.configured) {
        notify('Укажите HTTPS-адрес фида или GitHub-репозиторий', 'warn')
      } else if (!result.available) {
        notify(`Обновлений нет. Версия ${result.current}`, 'success')
      } else {
        notify(`Доступна версия ${result.latest}`, 'success')
      }
    } catch (e) {
      const text = typeof e === 'string' ? e : e?.message || ''
      if (!silent) notify(text, 'error')
      else if (text) setUpdateInfo(null)
    } finally {
      setCheckingUpdate(false)
    }
  }

  useEffect(() => {
    if (settings?.updateFeedUrl || settings?.githubRepo) checkUpdate(true)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  async function applyUpdate() {
    setDownloadingUpdate(true)
    try {
      const result = await window.rust.updates.apply(updateInfo)
      notify('Установщик обновления скачан и открыт', 'success')
      setUpdateInfo((prev) => ({ ...prev, downloaded: result.path }))
    } catch (e) {
      notify(e.message, 'error')
    } finally {
      setDownloadingUpdate(false)
    }
  }

  async function preview(patch) {
    try {
      await onSaveSilent?.(patch)
    } catch (e) {
      notify(e.message, 'error')
    }
  }

  async function pickBackground() {
    try {
      const file = await window.rust.appearance.pickBackground()
      if (file) await preview({ bgImage: file })
    } catch (e) {
      notify(e.message, 'error')
    }
  }

  async function removeBackground() {
    try {
      await window.rust.appearance.clearBackground()
      await preview({ bgImage: '' })
    } catch (e) {
      notify(e.message, 'error')
    }
  }

  function toggleNav(id, value) {
    const next = { ...navVisibility, [id]: value }
    setNavVisibility(next)
    preview({ navVisibility: next })
  }

  function chooseTheme(next) {
    const picked = themeById(next)
    setTheme(next)
    setAccentColor(picked.accent)
    preview({ theme: next, accentColor: picked.accent })
  }

  function chooseScene(next) {
    setScene(next)
    preview({ scene: next, bgImage: '' })
    notify('Фон применён', 'success')
  }

  async function resetAll() {
    setConfirmReset(false)
    const instantPatch = {
      theme: DEFAULTS.theme,
      scene: DEFAULTS.theme,
      accentColor: DEFAULTS.accentColor,
      bgImage: '',
      bgDim: DEFAULTS.bgDim,
      bgBlur: DEFAULTS.bgBlur,
      glassOpacity: DEFAULTS.glassOpacity,
      glassBlur: DEFAULTS.glassBlur,
      windowOpacity: DEFAULTS.windowOpacity,
      uiScale: DEFAULTS.uiScale,
      density: DEFAULTS.density,
      interfaceStyle: DEFAULTS.interfaceStyle,
      reduceMotion: false,
      pauseInBackground: true,
      alwaysOnTop: false,
      closeToTray: false,
      launchAtStartup: false,
      navVisibility: {}
    }
    setTheme(DEFAULTS.theme)
    setScene(DEFAULTS.theme)
    setAccentColor(DEFAULTS.accentColor)
    setBgDim(DEFAULTS.bgDim)
    setBgBlur(DEFAULTS.bgBlur)
    setGlassOpacity(DEFAULTS.glassOpacity)
    setGlassBlur(DEFAULTS.glassBlur)
    setWindowOpacity(DEFAULTS.windowOpacity)
    setUiScale(DEFAULTS.uiScale)
    setDensity(DEFAULTS.density)
    setInterfaceStyle(DEFAULTS.interfaceStyle)
    setReduceMotion(false)
    setPauseInBackground(true)
    setAlwaysOnTop(false)
    setCloseToTray(false)
    setLaunchAtStartup(false)
    setNavVisibility({})
    setForm({
      clientId: '',
      memoryMb: 4096,
      javaPath: '',
      autoJava: true,
      renderDistance: 12,
      guiScale: 2,
      maxFps: 120,
      fullscreen: false,
      backupWorlds: true,
      backupKeep: 5,
      discordClientId: '',
      updateFeedUrl: ''
    })
    await preview(instantPatch)
    notify('Настройки сброшены к значениям по умолчанию', 'success')
  }

  function scrollToSection(id) {
    setActiveSection(id)
  }

  function copyPath(path) {
    if (!path) return
    navigator.clipboard
      ?.writeText(path)
      .then(() => notify('Путь скопирован', 'success'))
      .catch(() => notify('Не удалось скопировать', 'error'))
  }

  const glassPreviewStyle = {
    borderRadius: 16,
    border: '1px solid rgba(255,255,255,0.09)',
    background: `rgba(18, 13, 11, ${Math.max(0.15, glassOpacity / 100)})`,
    backdropFilter: `blur(${glassBlur}px)`,
    boxShadow: '0 14px 30px rgba(0,0,0,0.35)'
  }

  return (
    <div className="page settings-page">
      <header className="page-head st-page-head">
        <div>
          <div className="eyebrow">Лаунчер</div>
          <h1 className="page-title">Настройки</h1>
          <p className="page-sub">Оформление, поведение, Java, память и служебные параметры.</p>
        </div>
        <div className="st-head-actions">
          <span className="badge badge-dim">оформление применяется сразу</span>
          <button className="link" onClick={() => setConfirmReset(true)}>
            Сбросить всё
          </button>
          <button className="btn btn-primary" onClick={save} disabled={saving || !dirty}>
            {saving ? 'Сохранение…' : dirty ? 'Сохранить изменения' : 'Изменений нет'}
          </button>
        </div>
      </header>

      <div className="st-shell">
        <nav className="st-nav" aria-label="Разделы настроек">
          {NAV_GROUPS.map((group) => (
            <div className="st-nav-group" key={group.label}>
              <span className="st-nav-group-label">{group.label}</span>
              {group.ids.map((id) => {
                const section = SECTIONS[id]
                return (
                  <button
                    key={id}
                    className={'st-nav-item' + (activeSection === id ? ' active' : '')}
                    onClick={() => scrollToSection(id)}
                  >
                    <span className="st-nav-icon">
                      <Icon name={section.icon} size={16} />
                    </span>
                    <span className="st-nav-text">
                      <strong>{section.label}</strong>
                      <small>{section.hint}</small>
                    </span>
                  </button>
                )
              })}
            </div>
          ))}
        </nav>

        <div className="st-content" ref={contentRef}>
          <Section
            id="appearance"
            active={activeSection === 'appearance'}
            icon="image"
            title="Внешний вид"
            desc="Цвета интерфейса: тема, акцент, стекло и анимации. Меняется мгновенно."
            extra={
              <button
                className="link"
                onClick={async () => {
                  await window.rust.appearance.clearBackground()
                  const reset = {
                    theme: 'cinder',
                    scene: 'cinder',
                    accentColor: '#e2591f',
                    bgImage: '',
                    bgDim: 45,
                    bgBlur: 0,
                    glassOpacity: 62,
                    glassBlur: 22,
                    windowOpacity: 100,
                    uiScale: 100,
                    density: 'normal',
                    interfaceStyle: 'classic',
                    reduceMotion: false
                  }
                  setTheme('cinder')
                  setScene('cinder')
                  setAccentColor('#e2591f')
                  setBgDim(45)
                  setBgBlur(0)
                  setGlassOpacity(62)
                  setGlassBlur(22)
                  setWindowOpacity(100)
                  setUiScale(100)
                  setDensity('normal')
                  setInterfaceStyle('classic')
                  setReduceMotion(false)
                  await preview(reset)
                }}
              >
                Сбросить
              </button>
            }
          >
            <div className="st-appearance">
              <div className="st-appearance-controls">
                <div className="st-group">
                  <span className="st-label">Тема</span>
                  <div className="theme-grid">
                    {THEMES.map((item) => (
                      <button
                        key={item.id}
                        className={'theme-card' + (theme === item.id ? ' active' : '')}
                        onClick={() => chooseTheme(item.id)}
                      >
                        <span className="theme-swatch" style={{ background: item.swatch }} />
                        <span>
                          <strong>{item.name}</strong>
                          <small>{item.desc}</small>
                        </span>
                        {theme === item.id && (
                          <span className="st-check-mark">
                            <Icon name="check" size={13} />
                          </span>
                        )}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="st-group">
                  <span className="st-label">Акцент</span>
                  <div className="accent-grid">
                    {ACCENTS.map((item) => (
                      <button
                        key={item.id}
                        className={
                          'accent-swatch' + (accentColor.toLowerCase() === item.value.toLowerCase() ? ' active' : '')
                        }
                        title={item.name}
                        onClick={() => {
                          setAccentColor(item.value)
                          preview({ accentColor: item.value })
                        }}
                      >
                        <span style={{ background: item.value }} />
                        {item.name}
                      </button>
                    ))}
                    <label className="accent-custom">
                      <input
                        type="color"
                        value={/^#[0-9a-fA-F]{6}$/.test(accentColor) ? accentColor : '#e2591f'}
                        onChange={(e) => {
                          setAccentColor(e.target.value)
                          preview({ accentColor: e.target.value })
                        }}
                      />
                      Свой
                    </label>
                  </div>
                </div>

                <div className="st-group-cols">
                  <Slider
                    label="Прозрачность стекла"
                    min={15}
                    max={95}
                    value={glassOpacity}
                    unit="%"
                    onChange={(value) => {
                      setGlassOpacity(value)
                      preview({ glassOpacity: value })
                    }}
                  />
                  <Slider
                    label="Размытие стекла"
                    min={0}
                    max={40}
                    value={glassBlur}
                    unit=" px"
                    onChange={(value) => {
                      setGlassBlur(value)
                      preview({ glassBlur: value })
                    }}
                  />
                </div>

                <div className="st-group-cols">
                  <Slider
                    label="Масштаб интерфейса"
                    min={80}
                    max={130}
                    step={5}
                    value={uiScale}
                    unit="%"
                    onChange={(value) => {
                      setUiScale(value)
                      preview({ uiScale: value })
                    }}
                  />
                  <div className="st-group-inline">
                    <span className="st-label">Плотность</span>
                    <Segmented
                      value={density}
                      options={[
                        ['compact', 'Компактно'],
                        ['normal', 'Обычно'],
                        ['roomy', 'Просторно']
                      ]}
                      onChange={(value) => {
                        setDensity(value)
                        preview({ density: value })
                      }}
                    />
                  </div>
                </div>

                <div className="st-group-inline">
                  <span className="st-label">Стиль интерфейса</span>
                  <Segmented
                    value={interfaceStyle}
                    options={[
                      ['classic', 'Классический'],
                      ['liquid', 'Жидкое стекло']
                    ]}
                    onChange={(value) => {
                      setInterfaceStyle(value)
                      preview({ interfaceStyle: value })
                    }}
                  />
                </div>

                <div className="st-toggles">
                  <ToggleRow
                    title="Меньше анимаций"
                    desc="Отключить искры, мерцание и плавные переходы."
                    checked={reduceMotion}
                    onChange={(value) => {
                      setReduceMotion(value)
                      preview({ reduceMotion: value })
                    }}
                  />
                  <ToggleRow
                    title="Пауза в фоне"
                    desc="Останавливать 3D-персонажа, когда окно скрыто."
                    checked={pauseInBackground}
                    onChange={(value) => {
                      setPauseInBackground(value)
                      preview({ pauseInBackground: value })
                    }}
                  />
                </div>
              </div>

              <aside className="st-preview" aria-label="Предпросмотр стекла">
                <div className="st-preview-title">
                  <Icon name="sparkles" size={14} /> живой предпросмотр
                </div>
                <div className="st-preview-card" style={glassPreviewStyle}>
                  <div className="st-preview-row">
                    <span className="st-preview-dot" style={{ background: 'var(--rust)' }} />
                    <div>
                      <strong>Жидкое стекло</strong>
                      <small>панель · {glassBlur}px · {glassOpacity}%</small>
                    </div>
                  </div>
                  <div className="st-preview-line" />
                  <div className="st-preview-row">
                    <span className="st-preview-chip" />
                    <span className="st-preview-chip" />
                    <span className="st-preview-btn" style={{ background: 'var(--rust)' }} />
                  </div>
                  <small className="st-preview-note">Прокрутка и элементы — как в приложении</small>
                </div>
              </aside>
            </div>
          </Section>

          <Section
            id="backgrounds"
            active={activeSection === 'backgrounds'}
            icon="image"
            title="Фоны"
            desc="Анимированная сцена или своя картинка. Меняется мгновенно."
            extra={
              backgroundUrl ? (
                <span className="badge badge-rust">активна своя картинка</span>
              ) : (
                <span className="badge badge-dim">сцена: {(THEMES.find((item) => item.id === scene) || THEMES[0]).name}</span>
              )
            }
          >
            <div className="st-group">
              <span className="st-label">Анимированные сцены</span>
              <div className="theme-grid">
                {THEMES.map((item) => (
                  <button
                    key={item.id}
                    className={'theme-card' + (!backgroundUrl && scene === item.id ? ' active' : '')}
                    onClick={() => chooseScene(item.id)}
                  >
                    <span className="theme-swatch" style={{ background: item.swatch }} />
                    <span>
                      <strong>{item.name}</strong>
                      <small>{item.desc}</small>
                    </span>
                    {!backgroundUrl && scene === item.id && (
                      <span className="st-check-mark">
                        <Icon name="check" size={13} />
                      </span>
                    )}
                  </button>
                ))}
              </div>
              <small className="hint">Сцена — живой пиксельный фон из главного меню.</small>
            </div>
            <div className="st-group">
              <span className="st-label">Своя картинка</span>
              <div className="background-row">
                <div
                  className="background-preview"
                  style={
                    backgroundUrl
                      ? {
                          backgroundImage: `url("${backgroundUrl}")`,
                          filter: `brightness(${1 - (bgDim / 100) * 0.75}) blur(${bgBlur}px)`
                        }
                      : undefined
                  }
                >
                  {!backgroundUrl && 'Не выбрана — используется сцена'}
                </div>
                <div className="row">
                  <button className="btn btn-ghost" onClick={pickBackground}>
                    <Icon name="image" size={15} /> {backgroundUrl ? 'Заменить' : 'Загрузить'}
                  </button>
                  {backgroundUrl && (
                    <button className="btn btn-ghost" onClick={removeBackground}>
                      Убрать
                    </button>
                  )}
                </div>
              </div>
              {backgroundUrl && (
                <div className="st-group-cols">
                  <Slider
                    label="Затемнение"
                    min={0}
                    max={100}
                    value={bgDim}
                    unit="%"
                    onChange={(value) => {
                      setBgDim(value)
                      preview({ bgDim: value })
                    }}
                  />
                  <Slider
                    label="Размытие фона"
                    min={0}
                    max={30}
                    value={bgBlur}
                    unit=" px"
                    onChange={(value) => {
                      setBgBlur(value)
                      preview({ bgBlur: value })
                    }}
                  />
                </div>
              )}
              <small className="hint">Своя картинка перекрывает анимированную сцену. Форматы: PNG, JPG, WebP, GIF, BMP до 25 МБ.</small>
            </div>
          </Section>

          <Section
            id="window"
            active={activeSection === 'window'}
            icon="maximize"
            title="Окно и трей"
            desc="Поведение окна, запуск вместе с Windows и пункты меню."
          >
            <div className="st-toggles">
              <ToggleRow
                title="Поверх всех окон"
                desc="Окно лаунчера не будет уходить под другие приложения."
                checked={alwaysOnTop}
                onChange={(value) => {
                  setAlwaysOnTop(value)
                  preview({ alwaysOnTop: value })
                }}
              />
              <ToggleRow
                title="Сворачивать в трей"
                desc="Кнопка закрытия прячет окно в трей, а не завершает лаунчер."
                checked={closeToTray}
                onChange={(value) => {
                  setCloseToTray(value)
                  preview({ closeToTray: value })
                }}
              />
              <ToggleRow
                title="Запуск с Windows"
                desc="Добавить лаунчер в автозагрузку системы."
                checked={launchAtStartup}
                onChange={(value) => {
                  setLaunchAtStartup(value)
                  preview({ launchAtStartup: value })
                }}
              />
            </div>
            <Slider
              label="Прозрачность окна"
              min={70}
              max={100}
              value={windowOpacity}
              unit="%"
              onChange={(value) => {
                setWindowOpacity(value)
                preview({ windowOpacity: value })
              }}
            />
            <div className="st-group-cols">
              <div className="st-group-inline">
                <span className="st-label">Размер окна лаунчера</span>
                <div className="st-dims">
                  <input
                    type="number"
                    min={0}
                    max={7680}
                    value={form.launcherWidth}
                    onChange={(e) => setField('launcherWidth', e.target.value)}
                  />
                  <span className="st-x">×</span>
                  <input
                    type="number"
                    min={0}
                    max={4320}
                    value={form.launcherHeight}
                    onChange={(e) => setField('launcherHeight', e.target.value)}
                  />
                </div>
                <small className="hint">0 — размер по умолчанию. Меняется и при растягивании окна.</small>
              </div>
              <div className="st-group-inline">
                <span className="st-label">При запуске игры</span>
                <Segmented
                  value={form.onLaunchAction}
                  options={[
                    ['none', 'Ничего'],
                    ['minimize', 'Свернуть'],
                    ['hide', 'Скрыть']
                  ]}
                  onChange={(value) => setField('onLaunchAction', value)}
                />
              </div>
            </div>
            <div className="st-group-cols">
              <div className="st-group-inline">
                <span className="st-label">Журнал событий</span>
                <Segmented
                  value={form.eventJournal}
                  options={[
                    ['off', 'Выключен'],
                    ['file', 'Файл logs/events.log']
                  ]}
                  onChange={(value) => setField('eventJournal', value)}
                />
              </div>
              <div className="st-group-inline">
                <span className="st-label">Уведомлять о новых</span>
                <div className="st-chips">
                  {[
                    ['releases', 'Релизах'],
                    ['snapshots', 'Снапшотах']
                  ].map(([key, label]) => {
                    const enabled = key === 'releases' ? notifyNew.releases !== false : notifyNew.snapshots === true
                    return (
                      <button
                        key={key}
                        className={'st-chip' + (enabled ? ' on' : '')}
                        onClick={() => toggleNotify(key, !enabled)}
                      >
                        <span>{label}</span>
                        <span className="st-chip-state">{enabled ? 'да' : 'нет'}</span>
                      </button>
                    )
                  })}
                </div>
              </div>
            </div>
            <ToggleRow
              title="Показывать полную команду запуска"
              desc="Каждый запуск пишет всю java-команду в консоль сборки."
              checked={form.showFullCommand}
              onChange={(value) => setField('showFullCommand', value)}
            />
            <ToggleRow
              title="Анализ ошибок игры"
              desc="При падении лаунчер находит crash-report и даёт ссылку в консоли."
              checked={form.crashAnalysis}
              onChange={(value) => setField('crashAnalysis', value)}
            />
            <div className="st-group">
              <span className="st-label">Пункты меню</span>
              <div className="st-chips">
                {NAV_ITEMS.map(([id, label, icon]) => {
                  const enabled = navVisibility?.[id] !== false
                  return (
                    <button
                      key={id}
                      className={'st-chip' + (enabled ? ' on' : '')}
                      onClick={() => toggleNav(id, !enabled)}
                      title={enabled ? 'Скрыть из меню' : 'Показать в меню'}
                    >
                      <Icon name={icon} size={14} />
                      <span>{label}</span>
                      <span className="st-chip-state">{enabled ? 'в меню' : 'скрыто'}</span>
                    </button>
                  )
                })}
              </div>
              <small className="hint">Скрытые разделы не исчезают из настроек — их можно вернуть в один клик.</small>
            </div>
          </Section>

          <Section
            id="java"
            active={activeSection === 'java'}
            icon="java"
            title="Java и память"
            desc="Поиск установленных Java и память для новых сборок."
            extra={
              <button className="btn btn-sm btn-ghost" onClick={scanJava} disabled={scanning}>
                <Icon name="refresh" size={14} /> {scanning ? 'Поиск…' : 'Найти Java'}
              </button>
            }
          >
            <ToggleRow
              title="Подбирать Java автоматически"
              desc="Лаунчер найдёт подходящую версию или скачает её сам."
              checked={form.autoJava}
              onChange={(value) => {
                setField('autoJava', value)
                if (value) setField('javaPath', '')
              }}
            />
            <ToggleRow
              title="Автоматическая память"
              desc={
                ramInfo
                  ? `Новые сборки получают ¼ ОЗУ (сейчас ${Math.max(
                      1,
                      Math.round(ramInfo.totalRamMb / 1024 / 4)
                    )} ГБ).`
                  : 'Новые сборки получают ¼ ОЗУ компьютера.'
              }
              checked={form.autoMemory}
              onChange={(value) => setField('autoMemory', value)}
            />
            {!form.autoJava && (
              <div className="path-row">
                <input
                  value={form.javaPath}
                  onChange={(e) => setField('javaPath', e.target.value)}
                  placeholder="C:\\Program Files\\Eclipse Adoptium\\jdk-21\\bin\\java.exe"
                  spellCheck={false}
                />
                <button className="btn btn-sm btn-ghost" onClick={browseJava}>
                  <Icon name="folder" size={14} /> Обзор
                </button>
              </div>
            )}
            <div className="java-list">
              {javaList.length === 0 && !scanning && (
                <div className="empty-inline small">
                  Java не найдена. Лаунчер скачает Temurin при первом запуске.
                </div>
              )}
              {javaList.map((item) => (
                <button
                  className="java-row"
                  key={item.path}
                  onClick={() => {
                    if (form.autoJava) return
                    setField('javaPath', item.path)
                  }}
                  title={form.autoJava ? 'Включите ручной режим, чтобы выбрать' : 'Использовать эту Java'}
                >
                  <span className={'java-dot' + (item.majorVersion >= 17 ? ' good' : '')} />
                  <div>
                    <strong>Java {item.majorVersion}</strong>
                    <div className="mono small">{item.path}</div>
                  </div>
                  {!form.autoJava && form.javaPath.toLowerCase() === item.path.toLowerCase() && (
                    <span className="badge badge-rust">выбрана</span>
                  )}
                </button>
              ))}
            </div>
            <Slider
              label="Память для новых сборок"
              min={1024}
              max={16384}
              step={512}
              value={form.memoryMb}
              unit=" МБ"
              numberInput={
                <input
                  className="num"
                  type="number"
                  min={1024}
                  max={32768}
                  step={512}
                  value={form.memoryMb}
                  onChange={(e) => setField('memoryMb', e.target.value)}
                />
              }
              onChange={(value) => setField('memoryMb', value)}
              hint="Для 1.20+ обычно хватает 4096–6144 МБ. Не ставьте больше 70% ОЗУ компьютера."
            />
            <div className="st-chips st-memory-presets">
              {MEMORY_PRESETS.map((preset) => (
                <button
                  key={preset}
                  className={'st-chip' + (Number(form.memoryMb) === preset ? ' on' : '')}
                  onClick={() => setField('memoryMb', preset)}
                >
                  <span>{preset / 1024} ГБ</span>
                </button>
              ))}
            </div>
          </Section>

          <Section
            id="game"
            active={activeSection === 'game'}
            icon="play"
            title="Игра"
            desc="Значения для новых сборок и резервные копии миров."
          >
            <div className="st-group-cols">
              <Slider
                label="Дальность прорисовки"
                min={2}
                max={32}
                value={form.renderDistance}
                onChange={(value) => setField('renderDistance', value)}
              />
              <Slider
                label="Лимит FPS"
                min={30}
                max={260}
                step={10}
                value={form.maxFps}
                onChange={(value) => setField('maxFps', value)}
              />
            </div>
            <div className="st-group-cols">
              <div className="st-group-inline">
                <span className="st-label">Масштаб интерфейса Minecraft</span>
                <div className="st-select">
                  <select value={form.guiScale} onChange={(e) => setField('guiScale', e.target.value)}>
                    <option value={0}>Авто</option>
                    <option value={1}>1</option>
                    <option value={2}>2</option>
                    <option value={3}>3</option>
                    <option value={4}>4</option>
                  </select>
                </div>
              </div>
              <ToggleRow
                title="Полноэкранный режим"
                desc="Новые сборки будут запускаться в полный экран."
                checked={form.fullscreen}
                onChange={(value) => setField('fullscreen', value)}
              />
            </div>
            <div className="st-group-cols">
              <div className="st-group-inline">
                <span className="st-label">Размер окна игры</span>
                <div className="st-dims">
                  <input
                    type="number"
                    min={0}
                    max={7680}
                    value={form.gameWidth}
                    onChange={(e) => setField('gameWidth', e.target.value)}
                  />
                  <span className="st-x">×</span>
                  <input
                    type="number"
                    min={0}
                    max={4320}
                    value={form.gameHeight}
                    onChange={(e) => setField('gameHeight', e.target.value)}
                  />
                </div>
                <small className="hint">Стандартное окно — 1280×720.</small>
              </div>
              <div className="st-group-inline">
                <span className="st-label">Видеокарта</span>
                <Segmented
                  value={form.gpuPreference}
                  options={[
                    ['auto', 'Авто'],
                    ['dedicated', 'Дискретная'],
                    ['integrated', 'Встроенная']
                  ]}
                  onChange={(value) => setField('gpuPreference', value)}
                />
                <small className="hint">Применяется к Java игры при следующем запуске.</small>
              </div>
            </div>
            <ToggleRow
              title="Принудительный полный экран"
              desc="Игра всегда стартует на весь экран, поверх настроек окна."
              checked={form.forceFullscreen}
              onChange={(value) => setField('forceFullscreen', value)}
            />
            <div className="st-divider" />
            <div className="st-group">
              <span className="st-label">Список версий в создании сборки</span>
              <div className="st-chips">
                {[
                  ['snapshots', 'Снапшоты'],
                  ['old', 'Бета и Альфа (2010–2011)'],
                  ['experimental', 'Экспериментальные']
                ].map(([key, label]) => {
                  const enabled = versionFilters[key] === true || (key === 'snapshots' && versionFilters.snapshots !== false)
                  return (
                    <button
                      key={key}
                      className={'st-chip' + (enabled ? ' on' : '')}
                      onClick={() => toggleFilter(key, !enabled)}
                    >
                      <span>{label}</span>
                      <span className="st-chip-state">{enabled ? 'показаны' : 'скрыты'}</span>
                    </button>
                  )
                })}
              </div>
            </div>
            <ToggleRow
              title="Общая папка игры"
              desc="Все сборки играют из одной папки (как в классических лаунчерах), а не из отдельных."
              checked={form.useCommonGameDir}
              onChange={(value) => setField('useCommonGameDir', value)}
            />
            {form.useCommonGameDir && (
              <div className="path-row">
                <input
                  value={form.commonGameDir}
                  onChange={(e) => setField('commonGameDir', e.target.value)}
                  placeholder="C:\Games\.minecraft"
                  spellCheck={false}
                />
                <button className="btn btn-sm btn-ghost" onClick={pickCommonDir}>
                  <Icon name="folder" size={14} /> Обзор
                </button>
              </div>
            )}
            <div className="st-divider" />
            <ToggleRow
              title="Бэкап миров перед запуском"
              desc="Создавать ZIP-копию папки saves при каждом запуске."
              checked={form.backupWorlds}
              onChange={(value) => setField('backupWorlds', value)}
            />
            <Slider
              label="Хранить копий"
              min={1}
              max={20}
              value={form.backupKeep}
              onChange={(value) => setField('backupKeep', value)}
              hint="Копия создаётся не чаще раза в 30 минут. Старые удаляются автоматически."
            />
            <small className="hint">Всё применяется к новым сборкам Java Edition.</small>
          </Section>

          <Section
            id="account"
            active={activeSection === 'account'}
            icon="user"
            title="Аккаунты Microsoft"
            desc="Вход по коду устройства через ваше приложение Azure."
            extra={
              <button className="link" onClick={() => setShowGuide((v) => !v)}>
                {showGuide ? 'Скрыть инструкцию' : 'Как получить Client ID'}
              </button>
            }
          >
            <label className="field">
              <span>Azure Application (client) ID</span>
              <input
                value={form.clientId}
                onChange={(e) => setField('clientId', e.target.value)}
                placeholder="00000000-0000-0000-0000-000000000000"
                spellCheck={false}
              />
              <small className="hint">
                Вход Microsoft работает только со своим приложением Azure. Без него доступны
                оффлайн-аккаунты.
              </small>
            </label>
            {showGuide && (
              <ol className="guide">
                <li>
                  Откройте{' '}
                  <button
                    className="link"
                    onClick={() =>
                      window.rust.shell.openExternal(
                        'https://portal.azure.com/#view/Microsoft_AAD_IAM/ActiveDirectoryMenuBlade/~/RegisteredApps'
                      )
                    }
                  >
                    App registrations
                  </button>{' '}
                  в Azure Portal.
                </li>
                <li>New registration → имя любое → Supported account types: «Personal Microsoft accounts».</li>
                <li>Redirect URI можно не добавлять. Нажмите Register.</li>
                <li>Слева Authentication → Allow public client flows → Enable → Save.</li>
                <li>Скопируйте Application (client) ID с главной страницы приложения.</li>
              </ol>
            )}
          </Section>

          <Section
            id="integrations"
            active={activeSection === 'integrations'}
            icon="external"
            title="Интеграции"
            desc="Discord Rich Presence: статус «играет в сборку»."
          >
            <label className="field">
              <span>Discord Application ID</span>
              <input
                value={form.discordClientId}
                onChange={(e) => setField('discordClientId', e.target.value)}
                placeholder="123456789012345678"
                spellCheck={false}
              />
              <small className="hint">
                Создайте приложение на discord.com/developers и скопируйте Application ID. Пусто —
                выключено.
              </small>
            </label>
            <button
              className="link"
              onClick={() => window.rust.shell.openExternal('https://discord.com/developers/applications')}
            >
              Открыть Discord Developer Portal <Icon name="external" size={13} />
            </button>
          </Section>

          <Section
            id="updates"
            active={activeSection === 'updates'}
            icon="refresh"
            title="Обновления лаунчера"
            desc="Проверка и скачивание обновлений по HTTPS-фиду."
            extra={info && <span className="badge badge-dim">сейчас v{info.version}</span>}
          >
            <label className="field">
              <span>GitHub репозиторий (owner/repo)</span>
              <input
                value={form.githubRepo}
                onChange={(e) => setField('githubRepo', e.target.value)}
                placeholder="username/cinder-launcher"
                spellCheck={false}
              />
              <small className="hint">
                Лаунчер читает последний Release: берёт latest.json (version, url, sha256, notes),
                а без него — любой .exe-установщик релиза.
              </small>
            </label>
            <label className="field">
              <span>HTTPS-адрес файла обновлений</span>
              <input
                value={form.updateFeedUrl}
                onChange={(e) => setField('updateFeedUrl', e.target.value)}
                placeholder="https://example.com/cinder-launcher/latest.json"
                spellCheck={false}
              />
              <small className="hint">
                JSON:{' '}
                {'{"version":"1.4.0","url":"https://…/Setup.exe","sha256":"…","notes":"…"}'}. Скачивание
                проверяет SHA-256. Без адреса автообновление выключено.
              </small>
            </label>
            <div className="row">
              <button className="btn btn-ghost" onClick={() => checkUpdate(false)} disabled={checkingUpdate}>
                <Icon name="refresh" size={15} /> {checkingUpdate ? 'Проверка…' : 'Проверить обновления'}
              </button>
              {updateInfo?.available && (
                <button className="btn btn-primary" onClick={applyUpdate} disabled={downloadingUpdate}>
                  <Icon name="download" size={15} />{' '}
                  {downloadingUpdate ? 'Скачивание…' : `Скачать ${updateInfo.latest}`}
                </button>
              )}
            </div>
            {updateInfo && (
              <div className="update-info">
                {updateInfo.configured ? (
                  updateInfo.available ? (
                    <>
                      <strong>Доступна версия {updateInfo.latest}</strong>
                      {updateInfo.notes && <p>{updateInfo.notes}</p>}
                    </>
                  ) : (
                    <span>Установлена последняя версия ({updateInfo.current}).</span>
                  )
                ) : (
                  <span>Адрес обновлений не задан.</span>
                )}
              </div>
            )}
          </Section>

          <Section
            id="data"
            active={activeSection === 'data'}
            icon="folder"
            title="Данные"
            desc="Папки лаунчера и служебная информация."
          >
            <div className="paths">
              {[
                ['folder', 'Данные лаунчера', info?.paths?.root],
                ['layers', 'Minecraft', info?.paths?.minecraft],
                ['terminal', 'Логи игр', info?.paths?.logs]
              ].map(([icon, title, path]) => (
                <div className="path-card" key={title}>
                  <button className="path-card-open" onClick={() => window.rust.shell.openPath(path)}>
                    <Icon name={icon} size={18} />
                    <div>
                      <strong>{title}</strong>
                      <small className="mono">{path}</small>
                    </div>
                  </button>
                  <button
                    className="icon-btn"
                    title="Скопировать путь"
                    onClick={() => copyPath(path)}
                  >
                    <Icon name="check" size={13} />
                  </button>
                </div>
              ))}
            </div>
            <div className="about">
              <div>
                <strong>CINDER LAUNCHER</strong> — личная сборка лаунчера. Не связан с Mojang Studios и
                Microsoft. Minecraft является товарным знаком Mojang Studios.
              </div>
              <div className="mono small">Собрано на Rust, Tauri и React.</div>
            </div>
          </Section>
        </div>
      </div>

      {confirmReset && (
        <Modal
          title="Сбросить все настройки?"
          subtitle="Оформление, поведение, Java, память и параметры игры вернутся к значениям по умолчанию. Аккаунты и сборки не тронутся."
          onClose={() => setConfirmReset(false)}
          footer={
            <>
              <button className="btn btn-ghost" onClick={() => setConfirmReset(false)}>
                Отмена
              </button>
              <button className="btn btn-primary" onClick={resetAll}>
                <Icon name="refresh" size={15} /> Сбросить
              </button>
            </>
          }
        >
          <div className="st-reset-list">
            <div><strong>Оформление:</strong> тема Осень, стандартный фон, стекло 62%/22px</div>
            <div><strong>Окно:</strong> обычная прозрачность, без поверх окон, без трея и автозапуска</div>
            <div><strong>Игра:</strong> 4096 МБ, дальность 12, FPS 120, авто Java</div>
          </div>
        </Modal>
      )}
    </div>
  )
}
