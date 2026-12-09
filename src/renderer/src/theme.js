export const THEMES = [
  {
    id: 'cinder',
    name: 'Осень',
    desc: 'Тёплый уголь и листопад',
    accent: '#e2591f',
    swatch: 'linear-gradient(135deg, #ff9259, #7a2708)'
  },
  {
    id: 'midnight',
    name: 'Ночь',
    desc: 'Синий сумрак и звёзды',
    accent: '#6f8cff',
    swatch: 'linear-gradient(135deg, #9db3ff, #293c8f)'
  },
  {
    id: 'forest',
    name: 'Лето',
    desc: 'Тёплая зелень и светлячки',
    accent: '#5fb87a',
    swatch: 'linear-gradient(135deg, #96e0a8, #1e5533)'
  },
  {
    id: 'rose',
    name: 'Вечер',
    desc: 'Пыльная роза и закат',
    accent: '#d7779a',
    swatch: 'linear-gradient(135deg, #ffb3c9, #7b3049)'
  },
  {
    id: 'winter',
    name: 'Зима',
    desc: 'Снег и ледяной свет',
    accent: '#8fd6f2',
    swatch: 'linear-gradient(135deg, #d6f2ff, #2b5570)'
  },
  {
    id: 'noon',
    name: 'Полдень',
    desc: 'Ясный день и высокое солнце',
    accent: '#4da3ff',
    swatch: 'linear-gradient(135deg, #bfe8ff, #2e7fd0)'
  }
]

export const ACCENTS = [
  { id: 'cinder', name: 'Cinder', value: '#e2591f' },
  { id: 'amber', name: 'Amber', value: '#e2a63a' },
  { id: 'ember', name: 'Ember', value: '#d94a4a' },
  { id: 'violet', name: 'Violet', value: '#a47bff' },
  { id: 'azure', name: 'Azure', value: '#58a6ff' },
  { id: 'mint', name: 'Mint', value: '#51c9a4' }
]

function clamp(value) {
  return Math.max(0, Math.min(255, Math.round(value)))
}

export function hexToRgb(hex) {
  const clean = String(hex || '').replace('#', '')
  const full = clean.length === 3 ? clean.split('').map((c) => c + c).join('') : clean.padEnd(6, '0')
  return {
    r: Number.parseInt(full.slice(0, 2), 16) || 0,
    g: Number.parseInt(full.slice(2, 4), 16) || 0,
    b: Number.parseInt(full.slice(4, 6), 16) || 0
  }
}

function toHex({ r, g, b }) {
  return '#' + [r, g, b].map((v) => clamp(v).toString(16).padStart(2, '0')).join('')
}

export function mix(hex, target, amount) {
  const a = hexToRgb(hex)
  const b = hexToRgb(target)
  return toHex({
    r: a.r + (b.r - a.r) * amount,
    g: a.g + (b.g - a.g) * amount,
    b: a.b + (b.b - a.b) * amount
  })
}

export function accentVars(hex) {
  const color = /^#[0-9a-fA-F]{6}$/.test(String(hex)) ? hex : '#e2591f'
  return {
    '--rust': color,
    '--rust-2': mix(color, '#ffffff', 0.28),
    '--rust-deep': mix(color, '#000000', 0.46)
  }
}

export function appearanceStyle(settings) {
  const opacity = Math.max(15, Math.min(95, Number(settings?.glassOpacity ?? 62)))
  const blur = Math.max(0, Math.min(40, Number(settings?.glassBlur ?? 22)))
  return {
    ...accentVars(settings?.accentColor || '#e2591f'),
    '--glass-alpha': (opacity / 100).toFixed(2),
    '--glass-blur': `${blur}px`
  }
}

export function themeById(id) {
  return THEMES.find((theme) => theme.id === id) || THEMES[0]
}
