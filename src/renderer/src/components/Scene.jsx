import { useEffect, useRef } from 'react'

const W = 480
const H = 270
const STEP = 8

const PALETTES = {
  cinder: {
    sky: ['#07060e', '#0c0a16', '#151021', '#241525', '#3b1f24'],
    glow: 'rgba(255, 118, 58, 0.16)',
    star: '#ffe7cf',
    starAlpha: 1,
    moon: '#ffe8b8',
    moonShade: '#d9bc8b',
    cloud: 'rgba(255, 232, 220, 0.42)',
    ridges: ['#271b27', '#181019', '#0c080d'],
    tops: ['#3b2938', '#281a25', '#171017'],
    grass: '#28321f',
    grassDark: '#1a2415',
    dirt: '#0b080a',
    tree: '#0a0f09',
    ember: '#ff8a4a',
    window: '#ffc06a',
    particles: 'leaves',
    leafColors: ['#ff9a4a', '#e2591f', '#ffd08a', '#c0492a']
  },
  midnight: {
    sky: ['#04060d', '#070c1a', '#0f1930', '#1b2b4d', '#2c3d61'],
    glow: 'rgba(92, 143, 255, 0.14)',
    star: '#e7eeff',
    starAlpha: 1,
    moon: '#e7edff',
    moonShade: '#b7c4e2',
    cloud: 'rgba(230, 240, 255, 0.38)',
    ridges: ['#1b243a', '#101828', '#080c14'],
    tops: ['#2d3a55', '#1d2942', '#101725'],
    grass: '#1c2b23',
    grassDark: '#121d18',
    dirt: '#070a0f',
    tree: '#080d12',
    ember: '#8db6ff',
    window: '#ffd08a',
    particles: 'ember'
  },
  forest: {
    sky: ['#040a07', '#07110c', '#0c1d13', '#153121', '#265232'],
    glow: 'rgba(95, 200, 130, 0.14)',
    star: '#eaffdf',
    starAlpha: 1,
    moon: '#efffe1',
    moonShade: '#c0dfae',
    cloud: 'rgba(236, 255, 236, 0.35)',
    ridges: ['#16271b', '#0d1911', '#070d09'],
    tops: ['#243c2a', '#182a1d', '#0e1610'],
    grass: '#203d24',
    grassDark: '#162a19',
    dirt: '#070c08',
    tree: '#080f0a',
    ember: '#9fe08a',
    window: '#ffd27a',
    particles: 'ember'
  },
  rose: {
    sky: ['#0b070a', '#130c12', '#1e111a', '#301a26', '#4d2733'],
    glow: 'rgba(255, 140, 180, 0.14)',
    star: '#fff0f4',
    starAlpha: 1,
    moon: '#fff0e6',
    moonShade: '#d8b4ae',
    cloud: 'rgba(255, 234, 243, 0.38)',
    ridges: ['#2b1a24', '#1a1018', '#0b070b'],
    tops: ['#3f2735', '#2b1a24', '#150e14'],
    grass: '#32212a',
    grassDark: '#24171e',
    dirt: '#0b080a',
    tree: '#0d090c',
    ember: '#ff9fc0',
    window: '#ffc08a',
    particles: 'ember'
  },
  winter: {
    sky: ['#081019', '#0d1826', '#16283c', '#27415c', '#3d5c78'],
    glow: 'rgba(143, 214, 242, 0.16)',
    star: '#eaf6ff',
    starAlpha: 1,
    moon: '#eef6ff',
    moonShade: '#c2d8ea',
    cloud: 'rgba(226, 240, 252, 0.46)',
    ridges: ['#22344a', '#152133', '#0a121d'],
    tops: ['#3a5570', '#26394f', '#141f2d'],
    grass: '#cfe0ec',
    grassDark: '#a8bfd2',
    dirt: '#6d8296',
    tree: '#12222f',
    ember: '#bfe6ff',
    window: '#ffd6a0',
    particles: 'snow',
    snowHeavy: true
  },
  noon: {
    sky: ['#59b7ff', '#7cc6ff', '#9cd6ff', '#c2e6ff', '#e2f2ff'],
    glow: 'rgba(255, 236, 180, 0.20)',
    star: '#ffffff',
    starAlpha: 0,
    moon: '#fff7d6',
    moonShade: '#ffe9a8',
    sun: true,
    cloud: 'rgba(255, 255, 255, 0.78)',
    ridges: ['#3f7d54', '#2f6242', '#204a30'],
    tops: ['#5da06d', '#4a8a59', '#356a44'],
    grass: '#4c9a55',
    grassDark: '#3a7a44',
    dirt: '#2a5230',
    tree: '#1d4227',
    ember: '#ffe27a',
    window: '#fff3c0',
    particles: 'none'
  }
}

function mulberry32(seed) {
  return function random() {
    let t = (seed += 0x6d2b79f5)
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

function hexToRgb(hex) {
  const clean = hex.replace('#', '')
  const full = clean.length === 3 ? clean.split('').map((c) => c + c).join('') : clean
  return {
    r: Number.parseInt(full.slice(0, 2), 16),
    g: Number.parseInt(full.slice(2, 4), 16),
    b: Number.parseInt(full.slice(4, 6), 16)
  }
}

function mix(a, b, t) {
  const ca = hexToRgb(a)
  const cb = hexToRgb(b)
  return `rgb(${Math.round(ca.r + (cb.r - ca.r) * t)}, ${Math.round(
    ca.g + (cb.g - ca.g) * t
  )}, ${Math.round(ca.b + (cb.b - ca.b) * t)})`
}

function skyColor(stops, t) {
  const pos = Math.max(0, Math.min(1, t)) * (stops.length - 1)
  const i = Math.min(stops.length - 2, Math.floor(pos))
  return mix(stops[i], stops[i + 1], pos - i)
}

function makeRidge(seed, base, amp) {
  const random = mulberry32(seed)
  const cols = Math.ceil(W / STEP) + 2
  const heights = []
  let drift = 0
  for (let i = 0; i < cols; i += 1) {
    drift += (random() - 0.5) * 3
    drift = Math.max(-amp * 0.7, Math.min(amp * 0.7, drift))
    const wave =
      Math.sin(i * 0.3 + seed * 0.7) * amp * 0.55 +
      Math.sin(i * 0.11 + seed * 1.9) * amp * 0.45
    const height = base + wave + drift + (random() - 0.5) * 2
    heights.push(Math.round(height / 4) * 4)
  }
  return heights
}

const RIDGES = [
  { heights: makeRidge(3, 148, 24), depth: 0, snow: true },
  { heights: makeRidge(11, 181, 18), depth: 1, snow: false },
  { heights: makeRidge(23, 211, 11), depth: 2, snow: false }
]

const STARS = (() => {
  const random = mulberry32(77)
  return Array.from({ length: 92 }, () => ({
    x: Math.floor(random() * W),
    y: Math.floor(random() * H * 0.55),
    size: random() > 0.88 ? 3 : random() > 0.55 ? 2 : 1,
    phase: random() * Math.PI * 2,
    speed: 0.5 + random() * 0.9
  }))
})()

const CLOUDS = [
  { x: 30, y: 84, scale: 1, speed: 2.2 },
  { x: 175, y: 104, scale: 0.72, speed: 1.4 },
  { x: 318, y: 78, scale: 1.15, speed: 3.1 },
  { x: 408, y: 112, scale: 0.62, speed: 1.8 }
]

const FIREFLIES = (() => {
  const random = mulberry32(19)
  return Array.from({ length: 18 }, () => ({
    x: 16 + random() * (W - 32),
    y: H * 0.55 + random() * H * 0.34,
    phase: random() * Math.PI * 2,
    speed: 0.5 + random() * 0.8,
    drift: 1 + random() * 3
  }))
})()

const GROUND_SPECKLES = (() => {
  const random = mulberry32(41)
  return Array.from({ length: 90 }, () => ({
    x: Math.floor(random() * W),
    y: H - 28 + Math.floor(random() * 25),
    size: random() > 0.7 ? 2 : 1,
    light: random() > 0.72
  }))
})()

const SNOWFLAKES = (() => {
  const random = mulberry32(131)
  return Array.from({ length: 76 }, () => ({
    x: Math.floor(random() * W),
    y: Math.floor(random() * H),
    size: random() > 0.82 ? 3 : random() > 0.45 ? 2 : 1,
    speed: 9 + random() * 20,
    phase: random() * Math.PI * 2,
    drift: 4 + random() * 12
  }))
})()

const LEAVES = (() => {
  const random = mulberry32(137)
  return Array.from({ length: 24 }, () => ({
    x: Math.floor(random() * W),
    y: Math.floor(random() * H),
    size: 2 + Math.floor(random() * 3),
    speed: 7 + random() * 13,
    phase: random() * Math.PI * 2,
    sway: 8 + random() * 18,
    color: Math.floor(random() * 4)
  }))
})()

function drawSky(ctx, palette, time) {
  for (let y = 0; y < H; y += 3) {
    ctx.fillStyle = skyColor(palette.sky, y / H)
    ctx.fillRect(0, y, W, 3)
  }
  const glow = ctx.createLinearGradient(0, H * 0.42, 0, H)
  glow.addColorStop(0, 'rgba(0,0,0,0)')
  glow.addColorStop(0.62, palette.glow)
  glow.addColorStop(1, 'rgba(0,0,0,0)')
  ctx.fillStyle = glow
  ctx.fillRect(0, H * 0.42, W, H * 0.58)

  if ((palette.starAlpha ?? 1) > 0) {
    for (const star of STARS) {
      const twinkle = 0.45 + 0.5 * (0.5 + 0.5 * Math.sin(time * star.speed + star.phase))
      ctx.globalAlpha = twinkle * (palette.starAlpha ?? 1)
      ctx.fillStyle = palette.star
      ctx.fillRect(Math.round(star.x), Math.round(star.y), star.size, star.size)
      if (star.size === 3) {
        ctx.globalAlpha = twinkle * 0.5 * (palette.starAlpha ?? 1)
        ctx.fillRect(Math.round(star.x) - 2, Math.round(star.y) + 1, 7, 1)
        ctx.fillRect(Math.round(star.x) + 1, Math.round(star.y) - 2, 1, 7)
      }
    }
    ctx.globalAlpha = 1
  }
}

function drawSun(ctx, palette) {
  const size = 26
  const x = Math.round(W * 0.79)
  const y = 38

  ctx.globalAlpha = 0.16
  ctx.fillStyle = '#ffe27a'
  ctx.fillRect(x - 14, y - 8, size + 28, size + 16)
  ctx.globalAlpha = 0.24
  ctx.fillRect(x - 6, y - 16, size + 12, size + 32)
  ctx.globalAlpha = 1

  ctx.fillStyle = palette.moon
  ctx.fillRect(x + 3, y, size - 6, size)
  ctx.fillRect(x, y + 3, size, size - 6)

  ctx.fillStyle = palette.moonShade
  ctx.fillRect(x + 4, y + 14, size - 8, 4)
  ctx.fillRect(x + 16, y + 6, 4, size - 12)
  ctx.fillStyle = 'rgba(255, 255, 255, 0.5)'
  ctx.fillRect(x + 4, y + 4, 5, 3)
}

function drawMoon(ctx, palette) {
  if (palette.sun) {
    drawSun(ctx, palette)
    return
  }
  const size = 26
  const x = Math.round(W * 0.79)
  const y = 40

  ctx.fillStyle = palette.moon
  ctx.fillRect(x + 3, y, size - 6, size)
  ctx.fillRect(x, y + 3, size, size - 6)

  ctx.fillStyle = palette.moonShade
  ctx.fillRect(x + 5, y + 6, 5, 4)
  ctx.fillRect(x + 15, y + 12, 7, 6)
  ctx.fillRect(x + 7, y + 17, 4, 3)
  ctx.fillStyle = 'rgba(255, 255, 255, 0.35)'
  ctx.fillRect(x + 4, y + 4, 4, 3)
}

function drawClouds(ctx, palette, time) {
  const rows = [
    [2, 8],
    [0, 12],
    [0, 14],
    [3, 9]
  ]
  ctx.fillStyle = palette.cloud
  for (const cloud of CLOUDS) {
    const travel = W + 100
    const x = Math.round(((cloud.x + time * cloud.speed) % travel) - 50)
    const y = cloud.y
    const s = cloud.scale
    for (let i = 0; i < rows.length; i += 1) {
      const [offset, width] = rows[i]
      ctx.fillRect(x + Math.round(offset * 4 * s), y + Math.round(i * 4 * s), Math.round(width * 4 * s), Math.ceil(4 * s))
    }
    ctx.fillStyle = 'rgba(255, 255, 255, 0.12)'
    ctx.fillRect(x + Math.round(2 * 4 * s), y, Math.round(8 * 4 * s), Math.ceil(2 * s))
    ctx.fillStyle = 'rgba(8, 6, 12, 0.2)'
    ctx.fillRect(x + Math.round(3 * 4 * s), y + Math.round(15 * s), Math.round(9 * 4 * s), Math.ceil(1 * s))
    ctx.fillStyle = palette.cloud
  }
}

function drawRidge(ctx, palette, ridge) {
  const { heights, depth } = ridge
  const snow = ridge.snow || (palette.snowHeavy && depth <= 1)
  const color = palette.ridges[depth]
  const top = palette.tops[depth]
  for (let i = 0; i < heights.length; i += 1) {
    const x = i * STEP
    const y = heights[i]
    ctx.fillStyle = color
    ctx.fillRect(x, y, STEP + 1, H - y)
    if (depth === 2) {
      ctx.fillStyle = palette.grass
      ctx.fillRect(x, y, STEP + 1, 3)
      if ((i * 3) % 5 === 0) {
        ctx.fillStyle = palette.grassDark
        ctx.fillRect(x + 2, y + 3, 3, 3)
      }
    } else if (depth === 0 && (i * 5 + 3) % 9 < 3) {
      ctx.fillStyle = top
      ctx.fillRect(x, y, STEP + 1, 2)
    }
    if (snow && (i * 7 + 3) % (palette.snowHeavy ? 9 : 19) < 3) {
      const cap = palette.moon
      ctx.fillStyle = cap
      ctx.globalAlpha = palette.snowHeavy ? 0.66 : 0.5
      ctx.fillRect(x, y, STEP + 1, 2)
      if (palette.snowHeavy) {
        ctx.globalAlpha = 0.4
        ctx.fillRect(x, y - 2, STEP + 1, 2)
      }
      ctx.globalAlpha = 1
    }
  }
}

function drawTree(ctx, palette, x, baseY, height) {
  const trunkW = 4
  const trunkH = Math.round(height * 0.26)
  ctx.fillStyle = palette.tree
  ctx.fillRect(x - trunkW / 2, baseY - trunkH, trunkW, trunkH)

  let width = Math.round(height * 0.62)
  let y = baseY - trunkH
  const layerH = Math.max(4, Math.round(height * 0.12))
  while (width > 5) {
    const left = Math.round(x - width / 2)
    ctx.fillRect(left, y - layerH, width, layerH)
    y -= layerH - 1
    width -= Math.max(3, Math.round(height * 0.1))
  }
}

function drawCabin(ctx, palette, x, baseY) {
  ctx.fillStyle = palette.tree
  ctx.fillRect(x, baseY - 11, 18, 11)
  ctx.fillRect(x - 2, baseY - 13, 22, 3)
  ctx.fillRect(x + 2, baseY - 16, 14, 3)
  ctx.fillRect(x + 5, baseY - 18, 8, 2)
  ctx.fillStyle = palette.window
  ctx.globalAlpha = 0.16
  ctx.fillRect(x + 3, baseY - 9, 5, 6)
  ctx.fillRect(x + 10, baseY - 9, 5, 6)
  ctx.globalAlpha = 0.78
  ctx.fillRect(x + 4, baseY - 8, 3, 4)
  ctx.fillRect(x + 11, baseY - 8, 3, 4)
  ctx.globalAlpha = 1
}

function drawGround(ctx, palette) {
  const groundY = H - 24
  ctx.fillStyle = palette.dirt
  ctx.fillRect(0, groundY, W, H - groundY)
  ctx.fillStyle = palette.grass
  ctx.fillRect(0, groundY, W, 3)
  ctx.fillStyle = palette.grassDark
  ctx.fillRect(0, groundY + 3, W, 3)

  for (const speckle of GROUND_SPECKLES) {
    ctx.fillStyle = speckle.light ? palette.grass : palette.grassDark
    ctx.globalAlpha = speckle.light ? 0.45 : 0.7
    ctx.fillRect(speckle.x, speckle.y, speckle.size, speckle.size)
  }
  ctx.globalAlpha = 1
}

function drawFireflies(ctx, palette, time) {
  for (const fly of FIREFLIES) {
    const x = Math.round(fly.x + Math.sin(time * fly.speed + fly.phase) * fly.drift)
    const y = Math.round(fly.y + Math.cos(time * fly.speed * 0.7 + fly.phase) * fly.drift * 0.6)
    const pulse = 0.25 + 0.75 * (0.5 + 0.5 * Math.sin(time * 1.8 + fly.phase * 2))
    ctx.globalAlpha = pulse * 0.28
    ctx.fillStyle = palette.ember
    ctx.fillRect(x - 2, y - 2, 5, 5)
    ctx.globalAlpha = pulse
    ctx.fillRect(x, y, 2, 2)
  }
  ctx.globalAlpha = 1
}

function drawSnow(ctx, palette, time) {
  for (const flake of SNOWFLAKES) {
    const y = Math.round((flake.y + time * flake.speed) % (H + 10) - 5)
    const x = Math.round(flake.x + Math.sin(time * 0.9 + flake.phase) * flake.drift)
    ctx.globalAlpha = flake.size === 1 ? 0.55 : 0.8
    ctx.fillStyle = '#ffffff'
    ctx.fillRect(x, y, flake.size, flake.size)
  }
  ctx.globalAlpha = 1
}

function drawLeaves(ctx, palette, time) {
  for (const leaf of LEAVES) {
    const y = Math.round((leaf.y + time * leaf.speed) % (H + 12) - 6)
    const x = Math.round(leaf.x + Math.sin(time * 1.1 + leaf.phase) * leaf.sway)
    ctx.globalAlpha = 0.85
    ctx.fillStyle = palette.leafColors[leaf.color]
    ctx.fillRect(x, y, leaf.size + 1, leaf.size)
    ctx.globalAlpha = 0.35
    ctx.fillRect(x - 1, y + 1, leaf.size + 3, 1)
  }
  ctx.globalAlpha = 1
}

function drawParticles(ctx, palette, time) {
  switch (palette.particles) {
    case 'snow':
      drawSnow(ctx, palette, time)
      break
    case 'leaves':
      drawLeaves(ctx, palette, time)
      break
    case 'ember':
      drawFireflies(ctx, palette, time)
      break
    default:
      break
  }
}

export default function Scene({ theme = 'cinder', reduceMotion = false, paused = false }) {
  const canvasRef = useRef(null)

  useEffect(() => {
    const canvas = canvasRef.current
    if (!canvas) return undefined
    const ctx = canvas.getContext('2d')
    if (!ctx) return undefined
    const palette = PALETTES[theme] || PALETTES.cinder

    let raf = 0
    let last = 0
    const started = performance.now()

    function draw(time) {
      ctx.clearRect(0, 0, W, H)
      drawSky(ctx, palette, time)
      drawClouds(ctx, palette, time)
      drawMoon(ctx, palette)
      for (const ridge of RIDGES) drawRidge(ctx, palette, ridge)
      const front = RIDGES[2].heights
      for (const [x, height] of [
        [96, 26],
        [296, 22],
        [388, 30]
      ]) {
        drawTree(ctx, palette, x, front[Math.floor(x / STEP)] + 2, height)
      }
      drawCabin(ctx, palette, 356, front[Math.floor(356 / STEP)] + 3)
      drawTree(ctx, palette, 22, H - 22, 58)
      drawTree(ctx, palette, 456, H - 22, 48)
      drawTree(ctx, palette, 418, H - 24, 30)
      drawGround(ctx, palette)
      drawParticles(ctx, palette, time)
    }

    if (reduceMotion || paused) {
      draw(0)
      return undefined
    }

    function loop(now) {
      raf = requestAnimationFrame(loop)
      if (now - last < 33) return
      last = now
      draw((now - started) / 1000)
    }
    raf = requestAnimationFrame(loop)
    return () => cancelAnimationFrame(raf)
  }, [theme, reduceMotion, paused])

  return (
    <div className="world-bg" aria-hidden="true">
      <canvas className="pixel-scene" ref={canvasRef} width={W} height={H} />
      <div className="world-fog" />
    </div>
  )
}
