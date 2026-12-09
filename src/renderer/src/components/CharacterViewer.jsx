import { useEffect, useRef } from 'react'
import { Raycaster, Vector2 } from 'three'
import {
  FunctionAnimation,
  IdleAnimation,
  RunningAnimation,
  SkinViewer,
  WalkingAnimation,
  WaveAnimation
} from 'skinview3d'

const ANIMATIONS = {
  idle: IdleAnimation,
  walk: WalkingAnimation,
  run: RunningAnimation,
  wave: WaveAnimation
}

export default function CharacterViewer({
  skin,
  cape,
  animation = 'idle',
  speed = 1,
  paused = false,
  model = 'auto',
  autoRotate = false,
  zoom = 0.78,
  className = ''
}) {
  const canvasRef = useRef(null)
  const boxRef = useRef(null)
  const viewerRef = useRef(null)
  const animationRef = useRef(animation)
  const speedRef = useRef(speed)
  const hitTimerRef = useRef(null)
  const headClicksRef = useRef(0)
  const headClickAtRef = useRef(0)
  const pointerDownRef = useRef(null)

  useEffect(() => {
    animationRef.current = animation
  }, [animation])

  useEffect(() => {
    speedRef.current = speed
  }, [speed])

  useEffect(() => {
    const canvas = canvasRef.current
    const box = boxRef.current
    if (!canvas || !box) return undefined
    const rect = box.getBoundingClientRect()
    let viewer
    try {
      viewer = new SkinViewer({
        canvas,
        width: Math.max(200, rect.width),
        height: Math.max(260, rect.height),
        skin: skin || undefined
      })
    } catch {
      return undefined
    }
    viewer.background = null
    viewer.fov = 42
    viewer.zoom = zoom
    viewer.autoRotate = false
    if (viewer.controls) {
      viewer.controls.enableZoom = false
      viewer.controls.enablePan = false
      viewer.controls.enableDamping = true
    }
    viewerRef.current = viewer

    const observer = new ResizeObserver(() => {
      const size = box.getBoundingClientRect()
      if (size.width > 0 && size.height > 0) viewer.setSize(size.width, size.height)
    })
    observer.observe(box)

    const raycaster = new Raycaster()
    const pointer = new Vector2()
    const ease = (value) => (1 - Math.cos(Math.PI * value)) / 2
    const restoreAnimation = () => {
      if (!viewerRef.current) return
      const Animation = ANIMATIONS[animationRef.current] || IdleAnimation
      const next = new Animation()
      next.speed = speedRef.current
      viewer.animation = next
    }
    const shakeHead = (strength) => {
      const duration = 1
      const basicArmZ = Math.PI * 0.02
      const shake = new FunctionAnimation((player, progress) => {
        const t = Math.min(progress, duration)
        const attack = Math.min(1, t / 0.05)
        const fade = Math.max(0, 1 - t / duration)
        const envelope = attack * fade * fade
        const wave = Math.sin(t * Math.PI * 2 * 5.6)
        const wave2 = Math.sin(t * Math.PI * 2 * 4.3 + 0.5)
        const settle = envelope
        player.skin.head.rotation.y = 0.3 * strength * wave * settle
        player.skin.head.rotation.x = -0.14 * strength * wave2 * settle
        player.skin.head.rotation.z = 0.13 * strength * Math.sin(t * Math.PI * 2 * 3.7) * settle
        player.skin.body.rotation.y = 0.07 * strength * wave2 * settle
        player.skin.leftArm.rotation.x = 0.1 * strength * wave2 * settle
        player.skin.rightArm.rotation.x = -0.1 * strength * wave2 * settle
        player.skin.leftArm.rotation.z = basicArmZ + 0.16 * strength * wave * settle
        player.skin.rightArm.rotation.z = -basicArmZ - 0.16 * strength * wave * settle
        if (t >= duration) {
          player.skin.head.rotation.set(0, 0, 0)
          player.skin.body.rotation.y = 0
          player.skin.leftArm.rotation.x = 0
          player.skin.rightArm.rotation.x = 0
          player.skin.leftArm.rotation.z = basicArmZ + 0.03
          player.skin.rightArm.rotation.z = -basicArmZ - 0.03
        }
      })
      shake.speed = 1
      viewer.animation = shake
      if (hitTimerRef.current) clearTimeout(hitTimerRef.current)
      hitTimerRef.current = setTimeout(restoreAnimation, duration * 1000 + 40)
    }
    const popHead = () => {
      const skin = viewer.playerObject.skin
      const head = skin.head
      const base = {
        position: head.position.clone(),
        rotation: head.rotation.clone(),
        scale: head.scale.clone()
      }
      const dir = Math.random() < 0.5 ? 1 : -1
      const duration = 3.5
      const easeOutBack = (t) => 1 + 2.70158 * (t - 1) ** 3 + 1.70158 * (t - 1) ** 2
      const pop = new FunctionAnimation((player, progress) => {
        const t = Math.min(progress, duration)
        const part = player.skin.head
        if (t < 1.45) {
          const k = t / 1.45
          part.position.set(base.position.x + dir * 90 * k * k, base.position.y + 42 * k - 33 * k * k, base.position.z)
          part.rotation.z = base.rotation.z + dir * 14 * (Math.PI / 180) * k
          part.rotation.x = base.rotation.x + 5 * (Math.PI / 180) * k
        } else if (t < 2.5) {
          part.visible = false
        } else {
          const k = Math.min((t - 2.5) / 0.7, 1)
          part.visible = true
          part.position.copy(base.position)
          part.rotation.copy(base.rotation)
          part.scale.copy(base.scale).multiplyScalar(Math.max(easeOutBack(k), 0.001))
        }
        const phase = Math.min(1, Math.max(0, (t - 0.3) / 2.1))
        const j = ease(Math.sin(Math.PI * phase))
        player.skin.leftArm.rotation.x = -1.8 * j + 0.5 * Math.sin(t * 22) * j
        player.skin.rightArm.rotation.x = -1.8 * j - 0.5 * Math.sin(t * 22 + 1) * j
        player.skin.leftArm.rotation.z += 0.4 * j
        player.skin.rightArm.rotation.z -= 0.4 * j
        player.skin.body.rotation.y = 0.15 * Math.sin(t * 16) * j
        if (t >= duration) {
          part.visible = true
          part.position.copy(base.position)
          part.rotation.copy(base.rotation)
          part.scale.copy(base.scale)
        }
      })
      pop.speed = 1
      viewer.animation = pop
      if (hitTimerRef.current) clearTimeout(hitTimerRef.current)
      hitTimerRef.current = setTimeout(restoreAnimation, duration * 1000 + 60)
    }
    const onClick = (event) => {
      if (!viewerRef.current) return
      if (pointerDownRef.current && pointerDownRef.current.moved > 6) return
      const rect = canvas.getBoundingClientRect()
      if (!rect.width || !rect.height) return
      const x = ((event.clientX - rect.left) / rect.width) * 2 - 1
      const y = -((event.clientY - rect.top) / rect.height) * 2 + 1
      pointer.set(x, y)
      raycaster.setFromCamera(pointer, viewer.camera)
      const hits = raycaster.intersectObject(viewer.playerObject.skin.head, true)
      const inHeadArea = (event.clientY - rect.top) / rect.height < 0.34
      if (!hits.length && !inHeadArea) return
      const now = performance.now()
      const clicks = now - headClickAtRef.current > 2500 ? 1 : headClicksRef.current + 1
      headClickAtRef.current = now
      if (clicks >= 10) {
        headClicksRef.current = 0
        popHead()
        return
      }
      headClicksRef.current = clicks
      shakeHead(0.7 + clicks * 0.12)
    }
    const onPointerDown = (event) => {
      pointerDownRef.current = { x: event.clientX, y: event.clientY, moved: 0 }
    }
    const onPointerMove = (event) => {
      if (!pointerDownRef.current || event.buttons === 0) return
      const dx = event.clientX - pointerDownRef.current.x
      const dy = event.clientY - pointerDownRef.current.y
      pointerDownRef.current.moved = Math.max(pointerDownRef.current.moved, Math.hypot(dx, dy))
    }
    const onPointerUp = () => {
      setTimeout(() => {
        pointerDownRef.current = null
      }, 0)
    }
    canvas.addEventListener('click', onClick)
    canvas.addEventListener('pointerdown', onPointerDown)
    canvas.addEventListener('pointermove', onPointerMove)
    canvas.addEventListener('pointerup', onPointerUp)
    canvas.addEventListener('pointercancel', onPointerUp)

    return () => {
      observer.disconnect()
      canvas.removeEventListener('click', onClick)
      canvas.removeEventListener('pointerdown', onPointerDown)
      canvas.removeEventListener('pointermove', onPointerMove)
      canvas.removeEventListener('pointerup', onPointerUp)
      canvas.removeEventListener('pointercancel', onPointerUp)
      if (hitTimerRef.current) clearTimeout(hitTimerRef.current)
      viewer.dispose()
      viewerRef.current = null
    }
  }, [])

  useEffect(() => {
    const viewer = viewerRef.current
    if (!viewer) return
    if (!skin) {
      viewer.loadSkin(null)
      return
    }
    const modelType = model === 'slim' ? 'slim' : model === 'classic' ? 'default' : 'auto-detect'
    viewer.loadSkin(skin, { model: modelType }).catch(() => {})
  }, [skin, model])

  useEffect(() => {
    const viewer = viewerRef.current
    if (!viewer) return
    if (cape) viewer.loadCape(cape).catch(() => {})
    else viewer.loadCape(null)
  }, [cape])

  useEffect(() => {
    const viewer = viewerRef.current
    if (!viewer) return
    const Animation = ANIMATIONS[animation] || IdleAnimation
    const next = new Animation()
    next.speed = speed
    viewer.animation = next
  }, [animation, speed])

  useEffect(() => {
    const viewer = viewerRef.current
    if (!viewer) return
    viewer.autoRotate = !!autoRotate
    viewer.autoRotateSpeed = 1.15
  }, [autoRotate])

  useEffect(() => {
    const viewer = viewerRef.current
    if (viewer) viewer.renderPaused = !!paused
  }, [paused])

  return (
    <div className={'character-viewer ' + className} ref={boxRef}>
      <canvas ref={canvasRef} />
    </div>
  )
}
