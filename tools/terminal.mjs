// Draws what a terminal shows: text with its colour signs -> a page. For tools/pictures.mjs and film/film.mjs.
const COLOUR = { 31: '#FF9385', 32: '#7FD6B8', 33: '#F2C262', 34: '#A6BFFF', 35: '#F0A8E0', 36: '#A6BFFF', 90: '#A9C2BD', 2: '#A9C2BD' }
const safe = t => t.replace(/&/g, '&amp;').replace(/</g, '&lt;')
export function lines(text) {
  let style = ''
  return text.replace(/\r/g, '').replace(/\^D\x08\x08/g, '').replace(/[\x04\x08]/g, '').trimEnd().split('\n').map(line => line.split(/(\x1b\[[0-9;]*m)/).map(part => {
    const m = /^\x1b\[([0-9;]*)m$/.exec(part)
    if (!m) return part && (style ? `<span style="${style}">${safe(part)}</span>` : safe(part))
    for (const n of (m[1] || '0').split(';').map(Number)) style = n === 0 ? '' : n === 1 ? style + 'font-weight:700;' : COLOUR[n] ? `color:${COLOUR[n]};` + style.replace(/color:[^;]*;/, '') : style
    if (style === 'font-weight:700;') style = 'color:#fff;font-weight:700;'
    return ''
  }).join(''))
}
export const LOOK = "@font-face{font-family:Fira;src:url(../../page/fonts/FiraCode-Regular.woff2)}body{margin:0;background:#0F2422}main{box-sizing:border-box;width:max-content;padding:26px 30px;background:#0F2422;color:#EAF4F1;font:16px/1.45 Fira,monospace;font-variant-ligatures:none;font-feature-settings:'calt' 0}pre{margin:0;font:inherit;width:100ch;white-space:pre-wrap;overflow-wrap:break-word}b{color:#fff;font-weight:400}"
/** What stands on the screen when the command has ended: everything from the first line that begins with `from`. */
export const screen = (text, from) => { const l = lines(text), at = l.findIndex(x => x.replace(/<[^>]*>/g, '').startsWith(from)); return `<!DOCTYPE html><meta charset="utf-8"><style>${LOOK}</style><main><pre>${l.slice(Math.max(0, at)).join('\n')}\n<b>$ </b></pre></main>` }
