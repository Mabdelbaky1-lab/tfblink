// Tries the action without GitHub: small Git projects made here, the program of dist/, and a stand-in for the releases and for the comments.
//   node action/try.mjs          after build.sh
import { execFileSync, spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import { createServer } from 'node:http'
import path from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const here = fileURLToPath(new URL('..', import.meta.url)), work = path.join(here, 'target/work/action'), exe = process.platform === 'win32' ? '.exe' : ''
const program = process.env.PROGRAM || path.join(here, 'dist/tfblink' + exe)
let bad = 0
const check = (ok, what, more = '') => { console.log(ok ? 'ok  ' : 'BAD ', what, ok ? '' : more); if (!ok) bad++ }
const git = (cwd, ...words) => execFileSync('git', ['-c', 'user.name=Try', '-c', 'user.email=try@example.org', '-c', 'init.defaultBranch=main', '-c', 'core.autocrlf=false', ...words], { cwd, stdio: ['ignore', 'pipe', 'pipe'] }).toString()
fs.rmSync(work, { recursive: true, force: true })
fs.mkdirSync(work, { recursive: true })

/** A project in Git whose branch "main" is `old`, then changed by `change`, as the checkout step of GitHub leaves it: one commit, no history. */
let count = 0
function project(old, change) {
  const dir = path.join(work, String(++count)), first = dir + '/first', bare = dir + '/origin.git', now = dir + '/now'
  fs.mkdirSync(first, { recursive: true })
  old(first)
  git(first, 'init', '-q')
  git(first, 'add', '-A')
  git(first, 'commit', '-qm', 'before')
  git(first, 'checkout', '-qb', 'robot')
  change(first)
  git(first, 'add', '-A')
  git(first, 'commit', '-qm', 'after')
  git(dir, 'clone', '-q', '--bare', first, bare)
  git(dir, 'clone', '-q', '--depth', '1', '--branch', 'robot', pathToFileURL(bare).href, now)
  return now
}
/** Runs the action as GitHub does. */
function action(folder, inputs, more = {}) {
  const temp = fs.mkdtempSync(path.join(work, 'temp-')), env = {
    ...process.env, GITHUB_WORKSPACE: folder, RUNNER_TEMP: temp, GITHUB_STEP_SUMMARY: temp + '/summary', GITHUB_OUTPUT: temp + '/output', GITHUB_API_URL: '', GITHUB_REPOSITORY: 'invented/harbour-map', GITHUB_EVENT_PATH: temp + '/event', ...more,
  }
  fs.writeFileSync(temp + '/event', JSON.stringify({ pull_request: { number: 7 } }))
  for (const [k, v] of Object.entries({ to: '', folders: '.', base: '', program, ...inputs })) env['INPUT_' + k.toUpperCase()] = v
  return new Promise(done => {
    const c = spawn(process.execPath, [path.join(here, 'action/main.mjs')], { env, cwd: folder }), read = f => fs.existsSync(temp + '/' + f) ? fs.readFileSync(temp + '/' + f, 'utf8') : ''
    let out = ''
    for (const s of [c.stdout, c.stderr]) s.on('data', d => { out += d })
    c.on('close', code => done({ code, out, summary: read('summary'), breaks: /^breaks=(.*)$/m.exec(read('output'))?.[1] }))
  })
}
const harbour = to => fs.cpSync(path.join(here, 'harbour-map'), to, { recursive: true })
const change = (file, from, to) => { const t = fs.readFileSync(file, 'utf8'); if (!t.includes(from)) throw new Error(`${file}: no ${from}`); fs.writeFileSync(file, t.replace(from, to)) }
/** What Renovate and Dependabot do: the lock file and the rule. */
const robot = dir => { change(dir + '/.terraform.lock.hcl', '"5.100.0"', '"6.75.0"'); change(dir + '/versions.tf', '~> 5.80', '~> 6.0') }
const lock = version => `provider "registry.terraform.io/hashicorp/aws" {\n  version = "${version}"\n}\n`
const small = (dir, files) => { for (const [f, t] of Object.entries(files)) { fs.mkdirSync(path.dirname(path.join(dir, f)), { recursive: true }); fs.writeFileSync(path.join(dir, f), t) } }
const EIP = 'resource "aws_eip" "a" {\n  vpc = true\n}\n', rule = r => `terraform {\n  required_providers {\n    aws = {\n      source  = "hashicorp/aws"\n      version = "${r}"\n    }\n  }\n}\n`

// 1. A robot has changed the lock file and the rule
{
  const p = project(harbour, robot), a = await action(p, { to: '6', base: 'main' })
  check(a.code === 1 && a.breaks === '4', 'a robot changed lock file and rule: 4 places break, the run is red', JSON.stringify(a))
  check(/AWS provider 5\.100\.0 to 6\.75\.0/.test(a.summary) && /comes from the branch main/.test(a.summary), 'the version of today comes from the base branch', a.summary.slice(0, 600))
  check((a.out.match(/^::error file=/gm) ?? []).length === 4 && /::error file=network\/nat\.tf,line=4,/.test(a.out), 'four marks, with the paths of the project', a.out.slice(0, 900))
  check(git(p, 'status', '--porcelain') === '' && /"6\.75\.0"/.test(fs.readFileSync(p + '/.terraform.lock.hcl', 'utf8')), 'no file of the project was changed', git(p, 'status', '--porcelain'))

  // 4. No base branch, or no pull request
  for (const [base, what] of [['gone', 'the base branch cannot be read'], ['', 'no pull request']]) {
    const b = await action(p, { to: '6', base })
    check(b.code === 1 && b.breaks === '4' && !/wrong before/i.test(b.summary), what + ': still 4 places, nothing is called wrong already', JSON.stringify(b))
    check(/asks for version 6 already/.test(b.summary) && /branch gone could not be read/.test(b.summary) === !!base, what + ': and the report says so', b.summary.slice(0, 500))
  }
  const c = await action(p, {})
  check(c.code === 1 && c.breaks === '4', 'without "to" the version in use is checked', JSON.stringify(c))
}
// 2. Folders with different versions
{
  const p = project(d => small(d, { 'a/main.tf': EIP, 'a/.terraform.lock.hcl': lock('5.100.0'), 'b/main.tf': EIP, 'b/.terraform.lock.hcl': lock('5.3.0'), 'c/main.tf': EIP, 'c/.terraform.lock.hcl': lock('5.3.0') }),
    d => small(d, { 'a/.terraform.lock.hcl': lock('6.75.0'), 'b/.terraform.lock.hcl': lock('6.75.0') }))
  const a = await action(p, { to: '6', base: 'main' })
  check(a.code === 1 && a.breaks === '3' && /5\.3\.0, 5\.100\.0 to 6\.75\.0/.test(a.summary) && /\(5\.100\.0, 5\.3\.0\)/.test(a.summary), 'folders with different versions: each one has its own', JSON.stringify(a))
  const b = await action(p, { to: '6', base: 'main', folders: 'a\nc' })
  check(b.breaks === '2' && !/b\/main\.tf/.test(b.summary), 'only the folders that were asked for', JSON.stringify(b))
}
// 3. No lock file: the old rule decides
{
  const p = project(d => small(d, { 'main.tf': EIP, 'versions.tf': rule('~> 5.80') }), d => small(d, { 'versions.tf': rule('~> 6.0') })), a = await action(p, { to: '6', base: 'main' })
  check(a.code === 1 && a.breaks === '1' && /AWS provider 5\.100\.0 to 6\.75\.0/.test(a.summary), 'no lock file: the version comes from the old rule', JSON.stringify(a))
}
// an ordinary change: nothing about versions
{
  const p = project(harbour, d => change(d + '/network/nat.tf', 'vpc = true', 'domain = "vpc"')), a = await action(p, { to: '6', base: 'main' })
  check(a.breaks === '3' && !/comes from the branch/.test(a.summary), 'an ordinary change: 3 places are left, no word about the base branch', JSON.stringify(a))
}
// a small step inside version 6
{
  const p = project(d => small(d, { 'main.tf': 'resource "aws_eip" "a" {\n  domain = "vpc"\n}\n', '.terraform.lock.hcl': lock('6.20.0') }), d => small(d, { '.terraform.lock.hcl': lock('6.75.0') })), a = await action(p, { to: 'latest', base: 'main' })
  check(a.code === 0 && a.breaks === '0' && /Nothing we could check breaks in 6\.75\.0/.test(a.summary) && /6\.20\.0 to 6\.75\.0/.test(a.summary), 'a small step: green, and it says "we could check"', JSON.stringify(a))
}
// links, and code that wants to steer the run
{
  const evil = 'resource "aws_eip" "a" {\n  "x\\n::set-output name=a::b" = 1\n  vpc = "@somebody <img src=x>"\n}\n'
  const p = project(d => { small(d, { 'shared/versions.tf': rule('~> 5.80'), 'live/main.tf': evil }); if (!exe) fs.symlinkSync('../shared/versions.tf', d + '/live/versions.tf') }, d => small(d, { 'shared/versions.tf': rule('~> 6.0') }))
  const a = await action(p, { to: '6', base: 'main', folders: 'live' })
  check(a.code === 1 && !/^::set-output/m.test(a.out) && !/<img|@somebody/.test(a.summary.replace(/`[^`]*`/g, '')), 'code from a stranger stays text', JSON.stringify(a))
  if (!exe) check(/AWS provider 5\.100\.0 to 6\.75\.0/.test(a.summary), 'a rule behind a link is found in the base branch too', a.summary.slice(0, 400))
}
// nothing to check, and faults
{
  const p = project(d => small(d, { 'readme.txt': 'x' }), d => small(d, { 'readme.txt': 'y' })), a = await action(p, { to: '6', base: 'main' })
  check(a.code === 0 && /^::warning.*Nothing was checked/m.test(a.out), 'no code: a warning, not red', JSON.stringify(a))
  const b = await action(path.join(here, 'harbour-map'), { to: '9.9.9' })
  check(b.code === 2 && /^::error/m.test(b.out), 'a version that does not exist: red', JSON.stringify(b))
  const c = await action(path.join(here, 'harbour-map'), { to: '--write' })
  check(c.code === 2 && /neither a version nor a folder/.test(c.out), 'an option in the place of a version is refused', JSON.stringify(c))
}
// the release and the comment, with a stand-in for GitHub
{
  const end = { 'linux x64': 'x86_64-unknown-linux-musl', 'linux arm64': 'aarch64-unknown-linux-musl', 'darwin x64': 'x86_64-apple-darwin', 'darwin arm64': 'aarch64-apple-darwin' }[`${process.platform} ${process.arch}`]
  const version = /^version = "(.+)"/m.exec(fs.readFileSync(path.join(here, 'Cargo.toml'), 'utf8'))[1], name = path.basename(program), sent = [], comments = [{ id: 1, user: { type: 'User' }, body: 'hello' }]
  let sum, packed
  if (end) { packed = work + `/${name}-${end}.tar.gz`; fs.mkdirSync(work + '/pack/' + name, { recursive: true }); fs.copyFileSync(program, `${work}/pack/${name}/${name}`); fs.chmodSync(`${work}/pack/${name}/${name}`, 0o755); execFileSync('tar', ['-czf', packed, '-C', work + '/pack', name]); sum = createHash('sha256').update(fs.readFileSync(packed)).digest('hex') }
  const srv = createServer((q, r) => {
    let body = ''
    q.on('data', d => { body += d }); q.on('end', () => {
      if (q.url === `/v${version}/SHA256SUMS`) return r.end(`${'0'.repeat(64)}  other.zip\n${sum}  ${path.basename(packed)}\n`)
      if (q.url === `/v${version}/${path.basename(packed ?? '')}`) return r.end(fs.readFileSync(packed))
      if (!q.url.startsWith('/repos/invented/harbour-map/issues/') || q.headers.authorization !== 'Bearer t0ken') { r.statusCode = q.headers.authorization === 'Bearer weak' ? 403 : 404; return r.end('{}') }
      if (q.method === 'GET') return r.end(JSON.stringify(comments))
      sent.push(q.method + ' ' + q.url.split('/issues/')[1]); const text = JSON.parse(body).body
      if (q.method === 'POST') comments.push({ id: 2, user: { type: 'Bot' }, body: text }); else comments[1].body = text
      r.end('{}')
    })
  })
  await new Promise(r => srv.listen(0, '127.0.0.1', r))
  const at = `http://127.0.0.1:${srv.address().port}`, map = path.join(here, 'harbour-map')
  if (end) {
    const a = await action(map, { to: '6', program: '' }, { RELEASES: at })
    check(a.code === 1 && a.breaks === '4', 'the program of the release is loaded, its checksum compared, and started', JSON.stringify(a))
    sum = '1'.repeat(64)
    const b = await action(map, { to: '6', program: '' }, { RELEASES: at })
    check(b.code === 2 && /does not have the checksum/.test(b.out) && b.breaks === undefined, 'a wrong checksum: it is not started, the run is red', JSON.stringify(b))
  }
  const c = await action(map, { to: '6', comment: 'true', token: 't0ken' }, { GITHUB_API_URL: at }), d = await action(map, { to: '6', comment: 'true', token: 't0ken' }, { GITHUB_API_URL: at })
  check(sent.join() === 'POST 7/comments,PATCH comments/2' && /4 places break/.test(comments[1].body) && comments[0].body === 'hello', 'one comment, renewed the second time', JSON.stringify([sent, c.out.slice(-300), d.out.slice(-300)]))
  check(!/t0ken/.test(c.out + c.summary), 'the token is never written')
  const e = await action(map, { to: '6', comment: 'true', token: 'weak' }, { GITHUB_API_URL: at })
  check(e.code === 1 && /^::warning.*pull-requests: write/m.test(e.out), 'without the right to comment: a warning that says what to do', JSON.stringify(e))
  const f = await action(map, { to: '6' }, { GITHUB_API_URL: at })
  check(f.code === 1 && sent.length === 2, 'no comment unless somebody switched it on')
  srv.close()
}
process.exit(bad ? 1 : 0)
