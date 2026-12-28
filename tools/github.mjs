// Answers the page's questions to GitHub: the real content, fetched through a script that can only read (GHREAD=path of it). Without GHREAD every project is "not there".
// What is NOT tried this way: GitHub's own headers for other pages (CORS), its limits, and its speed.
import { execFile } from 'node:child_process'
// An invented project with links (mode 120000) of every kind: to a file, to a folder, out of the project, to nothing, in a circle.
const LINKS = { 'live/main.tf': 'module "n" { source = "../lib" }\n', 'live/shared.tf': ['../common/eip.tf'], 'live/net': ['../common'], 'live/out.tf': ['../../secret.tf'], 'live/gone': ['../nowhere'], 'live/loop': ['../live'], 'live/README': ['../README.md'], 'README.md': 'x', 'common/eip.tf': 'resource "aws_eip" "a" { vpc = true }\n', 'lib/main.tf': 'resource "aws_eip" "b" { vpc = true }\n' }
// Projects with one trouble each: the state of the page for it is hard to meet by chance.
const TROUBLE = { limit: [403, '{}', { 'x-ratelimit-remaining': '0', 'x-ratelimit-reset': String(Math.floor(Date.UTC(2027, 0, 1, 11, 5) / 1000)) }], pause: [403, '{}'], wait: [502, ''], huge: [200, '{"truncated":true,"tree":[]}'], big: [200, JSON.stringify({ truncated: false, tree: Array.from({ length: 1234 }, (_, i) => ({ path: `m${i}/main.tf`, type: 'blob', mode: '100644' })) })], private: [404, '{}'] }
const invented = u => { const l = u.pathname.split('/').map(decodeURIComponent); if (!l.includes('invented')) return null; if (u.host === 'api.github.com') return JSON.stringify({ truncated: false, tree: Object.entries(LINKS).map(([path, t]) => ({ path, type: 'blob', mode: typeof t === 'string' ? '100644' : '120000' })) }); return [LINKS[l.slice(l[3] === 'pull' ? 6 : 4).join('/')]].flat()[0] }
export async function github(cdp, c) {
  await cdp('Fetch.enable', { patterns: [{ urlPattern: 'https://api.github.com/*' }, { urlPattern: 'https://raw.githubusercontent.com/*' }] })
  c.on('Fetch.requestPaused', async ({ requestId, request }) => {
    const u = new URL(request.url), l = u.pathname.split('/').map(decodeURIComponent), args = u.host === 'api.github.com' ? [l.slice(1).join('/'), '-f', 'recursive=1'] : [`repos/${l[1]}/${l[2]}/contents/${l.slice(4).join('/')}`, '--raw', ...(l[3] === 'HEAD' ? [] : ['-f', 'ref=' + l[3]])]
    if (l.includes('trouble') && l.includes('offline')) return cdp('Fetch.failRequest', { requestId, errorReason: 'InternetDisconnected' }).catch(() => { })
    if (l.includes('slow')) { await new Promise(r => setTimeout(r, 700)); if (u.host === 'api.github.com') l[2] = 'invented'; u.pathname = u.pathname.replace('/slow/', '/invented/') }
    const [code, body, more = {}] = l.includes('trouble') ? TROUBLE[l[l.indexOf('trouble') + 1]] : invented(u) !== null ? [200, invented(u)] : await new Promise(ok => !process.env.GHREAD || l.includes('nobody') ? ok([404, '{}']) : execFile(process.env.GHREAD, args, { maxBuffer: 1 << 28 }, (e, out) => ok(e ? [404, '{}'] : [200, out])))
    await cdp('Fetch.fulfillRequest', { requestId, responseCode: code, responseHeaders: [{ name: 'access-control-allow-origin', value: '*' }, { name: 'access-control-expose-headers', value: 'x-ratelimit-remaining, x-ratelimit-reset' }, ...Object.entries(more).map(([name, value]) => ({ name, value }))], body: Buffer.from(body).toString('base64') }).catch(() => { })
  })
}
