import { spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdirSync, realpathSync } from 'node:fs'
import { createConnection, createServer } from 'node:net'
import { resolve } from 'node:path'
import { once } from 'node:events'

const host = '127.0.0.1'
const ports = { backend: 8080, ui: 5173 }
if (process.platform !== 'win32') throw new Error('This development launcher is supported on Windows only.')
const root = realpathSync('.')
const worktree = createHash('sha256').update(root.toLowerCase()).digest('hex')
const runtimeDir = '.make-dev'
const control = component => `\\\\.\\pipe\\sipibrain-${worktree}-${component}`

async function listen(server, ...address) {
  server.listen(...address)
  await once(server, 'listening')
}

async function portFree(port) {
  const probe = createServer()
  try {
    await listen(probe, { host, port, exclusive: true })
    await new Promise(resolve => probe.close(resolve))
    return true
  } catch (error) {
    if (error.code === 'EADDRINUSE' || error.code === 'EACCES') return false
    throw error
  }
}

async function checkPorts(components) {
  for (const component of components) {
    if (!await portFree(ports[component])) {
      throw new Error(`Port ${ports[component]} is unavailable. Stop its owner before switching worktrees.`)
    }
  }
}

function stop(component) {
  return new Promise((resolve, reject) => {
    const socket = createConnection(control(component))
    socket.resume()
    socket.once('end', resolve)
    socket.once('error', error => {
      if (error.code === 'ENOENT' || error.code === 'ECONNREFUSED') resolve()
      else reject(error)
    })
  })
}

async function run(mode, components) {
  await checkPorts(components)
  mkdirSync(runtimeDir, { recursive: true, mode: 0o700 })
  const servers = []
  const children = []
  let building = false
  let shuttingDown = false
  let stopRequested = false
  let requestStop
  const stopped = new Promise(resolve => { requestStop = resolve })
  const clients = new Set()
  const signal = () => {
    if (building && !stopRequested) console.log('Stop requested; waiting for the build to finish.')
    stopRequested = true
    requestStop()
  }
  process.on('SIGINT', signal)
  process.on('SIGTERM', signal)

  function start(binary, args, options) {
    const child = spawn(binary, args, { stdio: 'inherit', ...options })
    children.push({ child, closed: new Promise(resolve => child.once('close', resolve)) })
    child.once('error', error => {
      if (!shuttingDown) requestStop(error)
    })
    child.once('exit', (code, reason) => {
      if (!shuttingDown) requestStop(new Error(`${binary} exited (${reason ?? code}).`))
    })
  }

  try {
    for (const component of components) {
      const server = createServer(socket => {
        clients.add(socket)
        socket.on('error', () => {})
        socket.once('close', () => clients.delete(socket))
        signal()
      })
      try {
        await listen(server, control(component))
      } catch (error) {
        if (error.code === 'EADDRINUSE') {
          throw new Error(`Cannot acquire the ${component} control socket for this worktree: ${control(component)}`)
        }
        throw error
      }
      servers.push(server)
    }

    if (stopRequested) return
    if (components.includes('backend')) {
      // Let build tools finish their writes, but do not launch services after a stop.
      building = true
      const build = spawn(process.env.SIPIBRAIN_MAKE || 'make', ['build'], { stdio: 'inherit' })
      const [code] = await once(build, 'close')
      building = false
      if (stopRequested) return
      if (code !== 0) throw new Error('Development build failed.')
      await checkPorts(components)
      if (stopRequested) return
      const dbUrl = (process.env.SIPIBRAIN_DATABASE_URL || '').trim()
      if (!dbUrl) {
        throw new Error('Set SIPIBRAIN_DATABASE_URL to a PostgreSQL 18 connection string before starting the backend.')
      }
      const env = { ...process.env }
      if (mode === 'dev' || mode === 'dev-backend') env.SIPIBRAIN_DEV_ORIGIN = `http://${host}:${ports.ui}`
      start(resolve('backend/target/debug', 'sipibrain.exe'),
        ['serve', '--bind', `${host}:${ports.backend}`, '--static-dir', 'frontend/dist'], { env })
    }
    if (components.includes('ui')) {
      start(process.execPath, ['node_modules/vite/bin/vite.js', '--strictPort'], { cwd: 'frontend' })
    }
    const error = await stopped
    if (error) throw error
  } finally {
    shuttingDown = true
    for (const { child } of children) child.kill()
    await Promise.all(children.map(({ closed }) => closed))
    for (const socket of clients) socket.end()
    await Promise.all(servers.map(server => new Promise(resolve => server.close(resolve))))
    process.off('SIGINT', signal)
    process.off('SIGTERM', signal)
  }
}

function componentsFor(mode) {
  if (mode === 'dev') return ['backend', 'ui']
  if (mode === 'start' || mode === 'dev-backend') return ['backend']
  if (mode === 'dev-ui') return ['ui']
  throw new Error(`Unknown development mode: ${mode}`)
}

try {
  const [mode] = process.argv.slice(2)
  if (mode === 'stop') await Promise.all(Object.keys(ports).map(stop))
  else if (mode === 'status') {
    for (const [component, port] of Object.entries(ports)) {
      console.log(`${component} ${host}:${port}: ${await portFree(port) ? 'available' : 'in use'}`)
    }
  } else await run(mode, componentsFor(mode))
} catch (error) {
  console.error(error.message)
  process.exitCode = 1
}
