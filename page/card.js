// The picture that people share, 1200 x 630. It gets only the words and lines that may be shown; without a tick no name of the project ever reaches this file.
const Card = { draw(c, d) {
  const x = c.getContext('2d'), W = 1200, H = 630, rtl = d.dir === 'rtl', F = 'Aly', M = 'Fira', side = a => rtl ? W - a : a, put = (t, a, y, font, color, end) => { x.font = font; x.fillStyle = color; x.direction = d.dir; x.textAlign = end ? 'end' : 'start'; x.fillText(t, side(a), y) }
  const fit = (t, max, size, weight) => { do { x.font = `${weight} ${size}px ${F}` } while (x.measureText(t).width > max && --size > 24); return size }
  x.clearRect(0, 0, W, H); x.fillStyle = '#0F4A45'; x.fillRect(0, 0, W, H)
  const big = fit(d.head, 1090, 58, 780); put(d.head, 56, 92, `780 ${big}px ${F}`, '#FFFFFF')
  put(d.who, 56, 138, `500 28px ${F}`, '#C3DDD8'); x.font = `500 28px ${F}`; const after = d.who ? 56 + x.measureText(d.who).width + 26 : 56; put(d.way, after, 138, `500 28px ${F}`, '#C3DDD8')
  const T = 172, B = 540, L = 548, R = 652; x.fillStyle = '#1C625B'; x.fillRect(0, T, L, B - T); x.fillRect(R, T, W - R, B - T)
  x.save(); if (rtl) { x.translate(W, 0); x.scale(-1, 1) } x.lineCap = 'round'
  const lines = d.lines.slice(0, 24), n = lines.length, rest = Math.min(d.rest, 14), space = B - T - 30, step = Math.min(46, space / (n + rest * .35)), y0 = T + (B - T - step * (n + rest * .35 - 1)) / 2 - (rest ? 4 : 6), thick = Math.max(3, Math.min(6, step * .24)), sag = Math.min(26, step * 1.1)
  const order = lines.map((l, i) => [l, y0 + i * step]).sort((a, b) => (a[0].group === 'break') - (b[0].group === 'break'))
  const curve = (f, color, w, dash) => { x.beginPath(); f(); x.strokeStyle = color; x.lineWidth = w; x.setLineDash(dash || []); x.stroke(); x.setLineDash([]) }
  for (let i = 0; i < rest; i++) { const y = y0 + (n + i * .35) * step; curve(() => { x.moveTo(-9, y); x.lineTo(L, y); x.quadraticCurveTo(600, y + sag, R, y); x.lineTo(W + 9, y) }, '#5FA89D', 1.6) }
  for (const [l, y] of order) { const all = () => { x.moveTo(-9, y); x.lineTo(L, y); x.quadraticCurveTo(600, y + sag, R, y); x.lineTo(W + 9, y) }, m = y + sag / 2
    if (l.group === 'break' || l.group === 'before') { const len = Math.min(74, Math.max(34, step * 1.7)); curve(() => { x.moveTo(-9, y); x.lineTo(L, y); x.bezierCurveTo(L + 30, y, L + 36, y + 8, L + 33, y + len) }, '#FF8272', thick * 1.45); curve(() => { x.moveTo(R, y); x.lineTo(R + 34, y) }, '#8FCFC4', thick) }
    else if (l.group === 'skip') { curve(() => { x.moveTo(-9, y); x.lineTo(L, y) }, '#8FCFC4', thick); curve(() => { x.moveTo(L + 14, y + 3); x.quadraticCurveTo(600, y + sag, R, y); x.lineTo(W, y) }, '#B9CCC8', thick, [.1, thick * 2.6]) }
    else { curve(all, '#8FCFC4', thick); const k = Math.max(7, thick * 1.9); if (l.group === 'old') { x.fillStyle = '#F6C667'; x.beginPath(); x.moveTo(600, m - k); x.lineTo(600 + k, m); x.lineTo(600, m + k); x.lineTo(600 - k, m); x.fill() } if (l.group === 'rule') { x.fillStyle = '#FFFFFF'; x.fillRect(597, m - k * 1.3, 6, k * 2.6) } if (l.group === 'look') { x.beginPath(); x.arc(600, m, k * .85, 0, 7); x.fillStyle = '#0F4A45'; x.fill(); x.strokeStyle = '#BFD0FF'; x.lineWidth = 3; x.stroke() } } }
  x.restore()
  if (step >= 13) for (const [l, y] of order) if (l.name) { const size = Math.min(19, step * .86); x.font = `${size}px ${M}`; const w = x.measureText(l.name).width, a = side(44); x.fillStyle = '#1C625B'; x.fillRect(rtl ? a - w - 12 : a, y - step / 2 + 1, w + 12, step - 2); x.direction = 'ltr'; x.textAlign = rtl ? 'right' : 'left'; x.fillStyle = l.group === 'break' ? '#FFB3A8' : l.group === 'old' ? '#F6C667' : '#E3EEEB'; x.fillText(l.name, rtl ? a - 6 : a + 6, y + size * .34) }
  x.save(); x.translate(rtl ? W - 56 - 40 : 56, 565); x.scale(2.5, 2.5); x.fillStyle = '#FFFFFF'; x.beginPath(); x.roundRect(0, 0, 16, 16, 3); x.fill(); x.lineCap = 'round'; if (rtl) { x.translate(16, 0); x.scale(-1, 1) } x.beginPath(); x.rect(0, 0, 16, 16); x.clip(); curve(() => { x.moveTo(0, 5); x.lineTo(4.4, 5); x.bezierCurveTo(7.6, 5, 7.6, 8, 7.6, 13) }, '#C4231A', 2.6); curve(() => { x.moveTo(11.2, 5); x.lineTo(16, 5) }, '#0F4A45', 2.6); x.restore()
  put(d.app, 110, 596, `780 32px ${F}`, '#FFFFFF'); put(d.foot, W - 56, 595, `500 24px ${F}`, '#C3DDD8', true)
} }
