// Answers the page's questions to GitHub: the real content, fetched through a script that can only read (GHREAD=path of it). Without GHREAD every project is "not there".
// What is NOT tried this way: GitHub's own headers for other pages (CORS), its limits, and its speed.
import { execFile } from 'node:child_process'
// An invented project with links (mode 120000) of every kind: to a file, to a folder, out of the project, to nothing, in a circle.
const LINKS = { 'live/main.tf': 'module "n" { source = "../lib" }\n', 'live/shared.tf': ['../common/eip.tf'], 'live/net': ['../common'], 'live/out.tf': ['../../secret.tf'], 'live/gone': ['../nowhere'], 'live/loop': ['../live'], 'live/README': ['../README.md'], 'README.md': 'x', 'common/eip.tf': 'resource "aws_eip" "a" { vpc = true }\n', 'lib/main.tf': 'resource "aws_eip" "b" { vpc = true }\n' }
const invented = u => { const l = u.pathname.split('/').map(decodeURIComponent); if (!l.includes('invented')) return null; if (u.host === 'api.github.com') return JSON.stringify({ truncated: false, tree: Object.entries(LINKS).map(([path, t]) => ({ path, type: 'blob', mode: typeof t === 'string' ? '100644' : '120000' })) }); return [LINKS[l.slice(4).join('/')]].flat()[0] }
export async function github(cdp, c) {
  await cdp('Fetch.enable', { patterns: [{ urlPattern: 'https://api.github.com/*' }, { urlPattern: 'https://raw.githubusercontent.com/*' }] })
  c.on('Fetch.requestPaused', async ({ requestId, request }) => {
    const u = new URL(request.url), l = u.pathname.split('/').map(decodeURIComponent), args = u.host === 'api.github.com' ? [l.slice(1).join('/'), '-f', 'recursive=1'] : [`repos/${l[1]}/${l[2]}/contents/${l.slice(4).join('/')}`, '--raw', ...(l[3] === 'HEAD' ? [] : ['-f', 'ref=' + l[3]])]
    const [code, body] = invented(u) !== null ? [200, invented(u)] : await new Promise(ok => !process.env.GHREAD || l.includes('nobody') ? ok([404, '{}']) : execFile(process.env.GHREAD, args, { maxBuffer: 1 << 28 }, (e, out) => ok(e ? [404, '{}'] : [200, out])))
    await cdp('Fetch.fulfillRequest', { requestId, responseCode: code, responseHeaders: [{ name: 'access-control-allow-origin', value: '*' }], body: Buffer.from(body).toString('base64') }).catch(() => { })
  })
}
