import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

function isTauri() {
  return typeof window !== 'undefined' && !!window.__TAURI_INTERNALS__
}

function unsupported(label) {
  return () => Promise.reject(new Error(`${label}: ещё не перенесено в Rust`))
}

function namespace(label, methods) {
  return new Proxy(methods, {
    get(target, prop) {
      if (prop in target) return target[prop]
      if (typeof prop !== 'string') return undefined
      return unsupported(`${label}.${prop}`)
    }
  })
}

export function installTauriApi() {
  if (!isTauri() || window.rust) return

  let maxTimer = null

  const api = {
    settings: namespace('settings', {
      get: () => invoke('settings_get'),
      save: (patch) => invoke('settings_save', { patch })
    }),
    app: namespace('app', {
      info: () => invoke('app_info')
    }),
    system: namespace('system', {
      info: () => invoke('system_info'),
      pickFolder: () => invoke('pick_folder')
    }),
    win: namespace('win', {
      minimize: () => invoke('window_minimize'),
      toggleMaximize: () => invoke('window_toggle_maximize'),
      isMaximized: () => invoke('window_is_maximized'),
      close: () => invoke('window_close'),
      onMaximized: (callback) => {
        let active = true
        const tick = async () => {
          if (!active) return
          try {
            callback(await invoke('window_is_maximized'))
          } catch {
            // window is closing
          }
          if (active) maxTimer = setTimeout(tick, 400)
        }
        tick()
        return () => {
          active = false
          if (maxTimer) clearTimeout(maxTimer)
        }
      }
    }),
    accounts: namespace('accounts', {
      list: () => invoke('accounts_list'),
      addOffline: (name) => invoke('accounts_add_offline', { name }),
      remove: (id) => invoke('accounts_remove', { id }),
      select: (id) => invoke('accounts_select', { id }),
      msStart: () => invoke('auth_ms_start'),
      msPoll: (flowId) => invoke('auth_ms_poll', { flowId }),
      elyAuthenticate: (username, password) =>
        invoke('accounts_ely_authenticate', { username, password })
    }),
    versions: namespace('versions', {
      list: () => invoke('versions_list')
    }),
    loaders: namespace('loaders', {
      list: (mcVersion, loader) => invoke('loaders_list', { mcVersion, loader })
    }),
    java: namespace('java', {
      scan: () => invoke('java_scan'),
      browse: () => invoke('java_browse')
    }),
    instances: namespace('instances', {
      list: () => invoke('instances_list'),
      create: (input) => invoke('instances_create', { input }),
      remove: (id) => invoke('instances_delete', { id }),
      update: (id, patch) => invoke('instances_update', { id, patch }),
      openFolder: (id) => invoke('instances_open_folder', { id }),
      status: (id) => invoke('instances_status', { id })
    }),
    game: namespace('game', {
      install: (id) => invoke('game_install', { id }),
      launch: (id, options) => invoke('game_launch', { id, options: options || {} }),
      kill: (id) => invoke('game_kill', { id })
    }),
    stats: namespace('stats', {
      get: (instanceId) => invoke('stats_get', { instanceId: instanceId || null }),
      daily: (instanceId, days) =>
        invoke('stats_daily', { instanceId: instanceId || null, days: days || 30 })
    }),
    servers: namespace('servers', {
      list: () => invoke('servers_list'),
      add: (input) => invoke('servers_add', { input }),
      remove: (id) => invoke('servers_remove', { id }),
      ping: (host, port) => invoke('servers_ping', { host, port: port || 25565 })
    }),
    shots: namespace('shots', {
      list: (instanceId) => invoke('shots_list', { instanceId: instanceId || null }),
      thumb: (file) => invoke('shots_thumb', { file }),
      remove: (file) => invoke('shots_delete', { file }),
      open: (file) => invoke('shots_open', { file })
    }),
    backups: namespace('backups', {
      list: (instanceId) => invoke('backups_list', { instanceId }),
      create: (instanceId) => invoke('backups_create', { instanceId }),
      remove: (instanceId, name) => invoke('backups_delete', { instanceId, name }),
      restore: (instanceId, name) => invoke('backups_restore', { instanceId, name }),
      openFolder: (instanceId) => invoke('backups_open_folder', { instanceId })
    }),
    updates: namespace('updates', {
      check: () => invoke('updates_check'),
      apply: (info) => invoke('updates_apply', { info })
    }),
    shell: namespace('shell', {
      openExternal: (url) => invoke('shell_open_external', { url }),
      openPath: (path) => invoke('shell_open_path', { path })
    }),
    appearance: namespace('appearance', {
      pickBackground: () => invoke('appearance_pick_background'),
      readBackground: (file) => invoke('appearance_read_background', { file }),
      clearBackground: () => invoke('appearance_clear_background'),
      saveBackground: (source) => invoke('appearance_save_background', { source })
    }),
    content: namespace('content', {
      categories: (type) => invoke('content_categories', { kind: type || 'mod' }),
      search: (params) => invoke('content_search', { params: params || {} }),
      project: (projectId, options) =>
        invoke('content_project', { projectId, options: options || {} }),
      install: (instanceId, projectId, versionId) =>
        invoke('content_install', { instanceId, projectId, versionId: versionId || null }),
      installModpack: (projectId, versionId) =>
        invoke('content_install_modpack', { projectId, versionId: versionId || null })
    }),
    mods: namespace('mods', {
      search: (params) => invoke('mods_search', { params: params || {} }),
      install: (instanceId, projectId) => invoke('mods_install', { instanceId, projectId }),
      list: (instanceId) => invoke('mods_list', { instanceId: instanceId || null }),
      remove: (instanceId, filename) => invoke('mods_remove', { instanceId, filename }),
      checkUpdates: (instanceId) => invoke('mods_check_updates', { instanceId }),
      updateAll: (instanceId, updates) => invoke('mods_update_all', { instanceId, updates })
    }),
    horizon: namespace('horizon', {
      mods: namespace('horizon.mods', {
        catalog: (params) => invoke('horizon_mods_catalog', { params: params || {} }),
        project: (projectId) => invoke('horizon_mods_project', { projectId }),
        install: (instanceId, projectId) => invoke('horizon_mods_install', { instanceId, projectId }),
        list: (instanceId) => invoke('horizon_mods_list', { instanceId: instanceId || null }),
        remove: (instanceId, filename) => invoke('horizon_mods_remove', { instanceId, filename }),
        toggle: (instanceId, filename, enabled) =>
          invoke('horizon_mods_toggle', { instanceId, filename, enabled: !!enabled })
      })
    }),
    skins: namespace('skins', {
      state: (accountId) => invoke('skins_state', { accountId: accountId || null }),
      texture: (accountId) => invoke('skins_texture', { accountId: accountId || null }),
      upload: (accountId, variant, offline) =>
        invoke('skins_upload', { accountId, variant: variant || 'classic', offline: !!offline }),
      reset: (accountId) => invoke('skins_reset', { accountId }),
      cape: (accountId, capeId) =>
        invoke('skins_cape', { accountId, capeId: capeId || null })
    }),
    bedrock: namespace('bedrock', {
      status: () => invoke('bedrock_status'),
      launch: (server) => invoke('bedrock_launch', { server: server || null }),
      openStore: () => invoke('bedrock_open_store'),
      installAppx: () => invoke('bedrock_install_appx')
    }),
    onLauncherEvent: (callback) => {
      let unlisten = null
      listen('launcher-event', (event) => callback(event.payload)).then((off) => {
        unlisten = off
      })
      return () => {
        if (unlisten) unlisten()
      }
    }
  }

  window.rust = api
}

installTauriApi()
