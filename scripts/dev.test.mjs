import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { setTimeout as delay } from 'node:timers/promises'
import { test } from 'node:test'

test('stop is scoped to the worktree and shared ports are not silently changed', { timeout: 15000 }, async () => {
  const scratch = mkdtempSync(join(tmpdir(), 'sipibrain-make-'))
  const a = join(scratch, 'a')
  const b = join(scratch, 'b')
  const make = (cwd, target) => spawnSync('make', [target], { cwd, encoding: 'utf8', timeout: 5000 })
  let dev
  let exited
  try {
    for (const root of [a, b]) {
      const fixture = join(root, 'frontend/node_modules/vite/bin')
      mkdirSync(fixture, { recursive: true })
      cpSync(new URL('../Makefile', import.meta.url), join(root, 'Makefile'))
      mkdirSync(join(root, 'scripts'))
      cpSync(new URL('./dev.mjs', import.meta.url), join(root, 'scripts/dev.mjs'))
      writeFileSync(join(fixture, 'vite.js'), "require('node:http').createServer((_, res) => res.end('fixture A')).listen(5173, '127.0.0.1')")
    }

    const status = make(a, 'status')
    assert.equal(status.status, 0, status.stderr)
    assert.match(status.stdout, /5173: available/, 'Stop the active development server before running this smoke test.')
    dev = spawn('make', ['dev-ui'], { cwd: a, stdio: ['ignore', 'ignore', 'pipe'] })
    exited = once(dev, 'close')
    let errors = ''
    dev.stderr.on('data', data => { errors += data })
    const ready = await Promise.race([
      exited.then(() => false),
      (async () => {
        for (let i = 0; i < 50; i++) {
          const body = await fetch('http://127.0.0.1:5173', { signal: AbortSignal.timeout(250) })
            .then(response => response.text()).catch(() => '')
          if (body === 'fixture A') return true
          await delay(50)
        }
        return false
      })()
    ])
    assert.ok(ready, errors)
    const conflict = make(b, 'dev-ui')
    assert.equal(conflict.status, 2, conflict.stdout)
    assert.match(conflict.stderr, /Port 5173 is unavailable/)
    assert.equal(make(b, 'stop').status, 0)
    assert.equal(await (await fetch('http://127.0.0.1:5173')).text(), 'fixture A')
    assert.equal(make(a, 'stop').status, 0)
    assert.deepEqual(await exited, [0, null])
    assert.match(make(a, 'status').stdout, /5173: available/)
  } finally {
    if (dev && dev.exitCode === null) make(a, 'stop')
    rmSync(scratch, { recursive: true, force: true })
  }
})

test('stop while building prevents a late startup', { timeout: 15000 }, async () => {
  const cwd = mkdtempSync(join(tmpdir(), 'sipibrain-building-'))
  let dev
  let stop
  const waitFor = async predicate => {
    for (let i = 0; i < 120 && !predicate(); i++) await delay(25)
    assert.ok(predicate(), 'Expected lifecycle event was not observed')
  }
  try {
    mkdirSync(join(cwd, 'scripts'))
    cpSync(new URL('./dev.mjs', import.meta.url), join(cwd, 'scripts/dev.mjs'))
    const makefile = readFileSync(new URL('../Makefile', import.meta.url), 'utf8')
    writeFileSync(join(cwd, 'Makefile'), makefile.replace(/\r?\nbuild:[\s\S]*?\r?\n\r?\n/, '\nbuild:\n\tnode slow.cjs\n\n'))
    writeFileSync(join(cwd, 'slow.cjs'), `
      const fs = require('node:fs')
      fs.writeFileSync('building', '')
      const wait = setInterval(() => {
        if (fs.existsSync('release')) clearInterval(wait)
      }, 25)
    `)
    const status = spawnSync('make', ['status'], { cwd, encoding: 'utf8', timeout: 5000 })
    assert.match(status.stdout, /8080: available/)
    assert.match(status.stdout, /5173: available/)
    dev = spawn('make', ['dev'], { cwd, stdio: ['ignore', 'pipe', 'inherit'] })
    const devClosed = once(dev, 'close')
    let output = ''
    dev.stdout.on('data', data => { output += data })
    await waitFor(() => existsSync(join(cwd, 'building')))
    stop = spawn('make', ['stop'], { cwd, stdio: 'ignore' })
    const stopClosed = once(stop, 'close')
    await waitFor(() => output.includes('Stop requested; waiting for the build to finish.'))
    assert.equal(stop.exitCode, null)
    writeFileSync(join(cwd, 'release'), '')
    assert.deepEqual(await devClosed, [0, null])
    assert.deepEqual(await stopClosed, [0, null])
    assert.equal(existsSync(join(cwd, '.make-dev', 'data')), false)
  } finally {
    writeFileSync(join(cwd, 'release'), '')
    if (dev && dev.exitCode === null) {
      spawnSync('make', ['stop'], { cwd, timeout: 5000 })
      await once(dev, 'close')
    }
    rmSync(cwd, { recursive: true, force: true })
  }
})

test('dev-backend fails without SIPIBRAIN_DATABASE_URL and creates no SQLite files', { timeout: 15000 }, async () => {
  const cwd = mkdtempSync(join(tmpdir(), 'sipibrain-no-dsn-'))
  try {
    mkdirSync(join(cwd, 'scripts'))
    cpSync(new URL('./dev.mjs', import.meta.url), join(cwd, 'scripts/dev.mjs'))
    const makefile = readFileSync(new URL('../Makefile', import.meta.url), 'utf8')
    writeFileSync(join(cwd, 'Makefile'), makefile.replace(/\r?\nbuild:[\s\S]*?\r?\n\r?\n/, '\nbuild:\n\tnode -e "process.exit(0)"\n\n'))
    const env = { ...process.env }
    delete env.SIPIBRAIN_DATABASE_URL
    const result = spawnSync(process.execPath, ['scripts/dev.mjs', 'dev-backend'], {
      cwd,
      env,
      encoding: 'utf8',
      timeout: 10000
    })
    assert.notEqual(result.status, 0)
    assert.match(result.stderr, /SIPIBRAIN_DATABASE_URL/)
    assert.equal(existsSync(join(cwd, '.make-dev', 'data')), false)
  } finally {
    rmSync(cwd, { recursive: true, force: true })
  }
})
