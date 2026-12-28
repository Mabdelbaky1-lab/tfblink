// The action for GitHub: fetches the program of the same version, finds the version of today in the base branch, asks once, and writes the answer
// beside the lines, into the summary of the run and, only when somebody has switched it on, into one comment. It sends no code anywhere.
// No packages. Tried without GitHub by action/try.mjs.
import { execFileSync, spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

const NAME = 'tfblink', HOME = 'https://github.com/Mabdelbaky1-lab/tfblink'
const env = process.env, input = name => (env['INPUT_' + name.toUpperCase()] ?? '').trim(), on = name => /^(true|yes|1)$/i.test(input(name))
const plain = text => String(text).replace(/%/g, '%25').replace(/\r/g, '%0D').replace(/\n/g, '%0A')
const say = (level, text) => console.log(`::${level} title=${NAME}::${plain(text)}`)
const root = path.resolve(env.GITHUB_WORKSPACE || '.'), temp = fs.mkdtempSync(path.join(env.RUNNER_TEMP || os.tmpdir(), NAME + '-'))

// ---- the program ----

const SYSTEMS = {
  'linux x64': 'x86_64-unknown-linux-musl.tar.gz', 'linux arm64': 'aarch64-unknown-linux-musl.tar.gz',
  'darwin x64': 'x86_64-apple-darwin.tar.gz', 'darwin arm64': 'aarch64-apple-darwin.tar.gz',
  'win32 x64': 'x86_64-pc-windows-msvc.zip', 'win32 arm64': 'aarch64-pc-windows-msvc.zip',
}
/** The program of the release that this action belongs to. Its checksum must stand in the list of the same release. */
async function program() {
  if (input('program')) return path.resolve(root, input('program'))
  const version = /^version = "(.+)"/m.exec(fs.readFileSync(new URL('../Cargo.toml', import.meta.url), 'utf8'))[1]
  const end = SYSTEMS[`${process.platform} ${process.arch}`]
  if (!end) throw new Error(`There is no ready program for ${process.platform} ${process.arch}.`)
  const file = `${NAME}-${end}`, from = `${env.RELEASES || HOME + '/releases/download'}/v${version}/`
  const get = async name => {
    for (let go = 1; ; go++) {
      const r = await fetch(from + name).catch(e => ({ status: e.cause?.code ?? e.message }))
      if (r.ok) return Buffer.from(await r.arrayBuffer())
      if (go === 3 || r.status === 404) throw new Error(`${from + name} cannot be loaded (${r.status}).`)
      await new Promise(next => setTimeout(next, go * 2000))
    }
  }
  const sums = (await get('SHA256SUMS')).toString(), packed = await get(file)
  const sum = createHash('sha256').update(packed).digest('hex')
  if (!sums.split('\n').some(l => l.trim().split(/\s+\*?/).join(' ') === `${sum} ${file}`)) throw new Error(`${file} does not have the checksum of the release. It was not started.`)
  const place = path.join(temp, 'program')
  fs.mkdirSync(place)
  fs.writeFileSync(path.join(place, file), packed)
  // The tar of Windows itself opens .zip files; the one of Git, which may come first in the PATH, does not.
  execFileSync(process.platform === 'win32' ? path.join(env.SystemRoot, 'System32', 'tar.exe') : 'tar', ['-xf', file], { cwd: place })
  const name = process.platform === 'win32' ? NAME + '.exe' : NAME
  const found = fs.readdirSync(place, { recursive: true }).find(f => path.basename(String(f)) === name && fs.statSync(path.join(place, String(f))).isFile())
  if (!found) throw new Error(`${file} holds no program.`)
  return path.join(place, String(found))
}
let command
function ask(folder, words) {
  const r = spawnSync(command, words, { cwd: folder, encoding: 'utf8', maxBuffer: 1 << 29, env: { ...env, NO_COLOR: '1' } })
  if (r.error) throw r.error
  return { exit: r.status, out: r.stdout, err: r.stderr }
}
function answer(folder, words) {
  const r = ask(folder, [...words, '--format', 'json'])
  try { return JSON.parse(r.out) } catch { throw new Error(`The program gave no answer (${r.exit}). ${r.err}`) }
}

// ---- the version of today, out of the base branch ----

const git = (words, more = {}) => execFileSync('git', ['-c', 'safe.directory=*', ...words], { cwd: root, maxBuffer: 1 << 29, stdio: ['pipe', 'pipe', 'pipe'], ...more })
/** The newest state of a branch, only this one. With the access that the checkout step has left; without it with the token of this run. */
function fetchBranch(name) {
  const words = ['fetch', '--quiet', '--no-tags', '--depth', '1', 'origin', 'refs/heads/' + name], quiet = { ...env, GIT_TERMINAL_PROMPT: '0' }
  try { git(words, { env: quiet }); return true } catch { /* the second way */ }
  if (!input('token')) return false
  const key = Buffer.from('x-access-token:' + input('token')).toString('base64')
  const own = { GIT_CONFIG_COUNT: '1', GIT_CONFIG_KEY_0: `http.${env.GITHUB_SERVER_URL || 'https://github.com'}/.extraheader`, GIT_CONFIG_VALUE_0: 'AUTHORIZATION: basic ' + key }
  try { git(words, { env: { ...quiet, ...own } }); return true } catch { return false }
}
const inside = (folder, file) => { const to = path.relative(folder, file); return !!to && !to.startsWith('..') && !path.isAbsolute(to) }
/** The files with code of the base branch, written into a folder of their own. */
function oldFiles() {
  const to = path.join(temp, 'base'), files = []
  fs.mkdirSync(to)
  for (const line of git(['ls-tree', '-r', '-z', 'FETCH_HEAD']).toString().split('\0')) {
    const [, mode, id, name] = /^(\d+) blob (\S+)\t(.+)$/s.exec(line) ?? []
    if (name && (mode === '120000' || /\.(tf|tofu)(\.json)?$|(^|\/)\.terraform\.lock\.hcl$/.test(name))) files.push({ mode, id, file: path.join(to, name) })
  }
  const all = files.length ? git(['cat-file', '--batch'], { input: files.map(f => f.id).join('\n') + '\n' }) : Buffer.alloc(0)
  let at = 0
  for (const { mode, file } of files) {
    const end = all.indexOf(10, at), size = Number(all.toString('latin1', at, end).split(' ')[2]), text = all.subarray(end + 1, end + 1 + size)
    at = end + size + 2
    if (!inside(to, file)) continue
    fs.mkdirSync(path.dirname(file), { recursive: true })
    if (mode !== '120000') fs.writeFileSync(file, text)
    else if (inside(to, path.resolve(path.dirname(file), text.toString()))) try { fs.symlinkSync(text.toString(), file) } catch { /* Windows without the right to do so */ }
  }
  return to
}
/**
 * The same project once more, made of links, but with the versions of today in the lock files. The robots change the lock file and the
 * rule in their own branch; without this nobody could tell where the project comes from. The real files are never touched.
 */
function withVersions(today) {
  const to = path.join(temp, 'project'), LOCK = '.terraform.lock.hcl'
  const copy = (from, into) => {
    fs.mkdirSync(into)
    for (const e of fs.readdirSync(from, { withFileTypes: true })) {
      const [a, b] = [path.join(from, e.name), path.join(into, e.name)]
      if (a === temp) continue
      if (e.isDirectory()) { if (!['.git', 'node_modules', '.terragrunt-cache'].includes(e.name) && !(e.name === 'providers' && path.basename(from) === '.terraform')) copy(a, b) }
      else if (e.isSymbolicLink()) { const goal = fs.readlinkSync(a); try { fs.symlinkSync(goal, b) } catch { if (fs.existsSync(a)) fs.cpSync(a, b, { recursive: true, dereference: true }) } }
      else if (e.isFile()) try { fs.symlinkSync(a, b) } catch { fs.copyFileSync(a, b) }
    }
  }
  copy(root, to)
  for (const [folder, version] of today) {
    const lock = path.join(to, folder, LOCK)
    if (path.dirname(lock) !== to && !inside(fs.realpathSync(to), fs.realpathSync(path.dirname(lock)))) continue // behind a link that leads out
    fs.rmSync(lock, { force: true })
    fs.writeFileSync(lock, `provider "registry.terraform.io/hashicorp/aws" {\n  version = "${version}"\n}\n`)
  }
  return to
}

// ---- the comment ----

const MARK = `<!-- ${NAME} -->`
async function comment(report) {
  const event = JSON.parse(fs.readFileSync(env.GITHUB_EVENT_PATH, 'utf8')), number = event.pull_request?.number
  if (!number) return say('notice', 'No pull request here, so no comment was written.')
  const api = `${env.GITHUB_API_URL}/repos/${env.GITHUB_REPOSITORY}/issues/`, headers = { authorization: 'Bearer ' + input('token'), accept: 'application/vnd.github+json', 'user-agent': NAME }
  const call = async (method, url, body) => {
    const r = await fetch(api + url, { method, headers, body: body && JSON.stringify(body) })
    if (!r.ok) throw new Error(`GitHub answers ${r.status}`)
    return r.json()
  }
  try {
    let mine
    for (let page = 1; !mine; page++) {
      const l = await call('GET', `${number}/comments?per_page=100&page=${page}`)
      mine = l.find(c => c.user?.type === 'Bot' && c.body?.startsWith(MARK))
      if (l.length < 100) break
    }
    // GitHub takes 65,536 signs. A longer report is cut before its first folded part.
    const body = `${MARK}\n${report.length < 60000 ? report : report.split('\n<details>')[0].slice(0, 59000) + '\n\nThe whole report stands in the summary of the run.'}`
    await (mine ? call('PATCH', 'comments/' + mine.id, { body }) : call('POST', number + '/comments', { body }))
    console.log(mine ? 'The comment in the pull request is renewed.' : 'The report stands in the pull request as a comment.')
  } catch (e) {
    say('warning', `The comment could not be written (${e.message}). It needs "pull-requests: write" under "permissions" of the workflow, and GitHub never gives this to a pull request from a fork. The report stands in the summary of the run.`)
  }
}

// ---- all together ----

async function main() {
  command = await program()
  const to = input('to'), folders = input('folders').split('\n').map(f => f.trim()).filter(Boolean), strict = on('strict') ? ['--strict'] : []
  if (!folders.length) folders.push('.')
  for (const word of [to, ...folders]) if (word.startsWith('-')) throw new Error(`"${word}" is neither a version nor a folder.`)
  const words = [...(to ? ['upgrade', to] : ['check']), ...folders]
  let place = root, now = answer(place, words), note = ''
  if (!now.error && to && input('base')) {
    if (!fetchBranch(input('base'))) note = `The branch ${input('base')} could not be read, so the version of today is the one in this branch.`
    else {
      const files = oldFiles(), there = folders.filter(f => fs.existsSync(path.join(files, f)))
      const old = there.length ? answer(files, ['upgrade', to, ...there]) : {}, before = new Map((old.roots ?? []).filter(r => r.version && r.how_code !== 'arrived').map(r => [r.folder, r.version]))
      const today = now.roots.filter(r => before.has(r.folder) && before.get(r.folder) !== r.version).map(r => [r.folder, before.get(r.folder)])
      if (today.length) {
        place = withVersions(today)
        now = answer(place, words)
        const versions = [...new Set(today.map(t => t[1]))]
        note = `This branch changes the version itself. The version of today (${versions.length > 3 ? versions.length + ' different ones' : versions.join(', ')}) comes from the branch ${input('base')}.`
      }
    }
  }
  if (now.error) {
    if (now.error.code !== 'no_files') throw new Error(now.error.text)
    say('warning', now.error.text + ' Nothing was checked. Does the step actions/checkout stand before this one, and is the folder right?')
    return 0
  }
  const arrived = now.roots.find(r => r.how_code === 'arrived')
  if (arrived) note += (note && ' ') + `${arrived.folder ? arrived.folder + ': ' : ''}${arrived.how[0].toUpperCase()}${arrived.how.slice(1)}.`
  const marks = ask(place, [...words, ...strict, '--format', 'github'])
  console.log(marks.out)
  const report = ask(place, [...words, '--format', 'markdown']).out.replace(/\n(?=\n)/, () => note ? `\n\n${note.replace(/[<@`]/g, '')}\n` : '\n') // below the headline
  const file = path.join(temp, 'report.md')
  fs.writeFileSync(file, report)
  if (env.GITHUB_STEP_SUMMARY) fs.appendFileSync(env.GITHUB_STEP_SUMMARY, report + '\n')
  if (env.GITHUB_OUTPUT) fs.appendFileSync(env.GITHUB_OUTPUT, `breaks=${now.counts.breaks}\nreport=${file}\n`)
  if (on('comment')) await comment(report)
  if (note) console.log(note)
  if (marks.exit === 2) say('warning', now.verdict.text)
  return marks.exit === 2 ? 0 : marks.exit
}
main().then(code => { process.exitCode = code }, e => { say('error', e.message); process.exitCode = 2 })
