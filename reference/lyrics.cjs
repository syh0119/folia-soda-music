/** @param {string} s @returns {string} */
function fixMojibake(s) {
  if (!s) return '';
  try { const d = Buffer.from(s, 'latin1').toString('utf8'); if (!d.includes('\ufffd')) return d; } catch (e) { }
  return s;
}
/** KRC / LRC → 行数组 [{ms, text}] */
/** @param {string} raw @returns {object[]} */
function parseLyricToLines(raw) {
  const s = fixMojibake(raw || '').replace(/\r\n/g, '\n');
  const out = [];
  for (const line of s.split('\n')) {
    const t = line.trim();
    if (!t) continue;
    let m = t.match(/^\[(\d+),(\d+)\](.*)$/);      // KRC
    if (m) {
      const ms = parseInt(m[1], 10);
      let body = m[3];
      let text = body.includes('<') ? (body.match(/>([^<]*)/g) || []).map(x => x.slice(1)).join('') : body;
      text = text.replace(/\u200b/g, '').trim();
      if (text) out.push({ ms, text });
      continue;
    }
    m = t.match(/^\[(\d+):(\d+(?:\.\d+)?)\](.*)$/); // LRC
    if (m) {
      const ms = Math.round((parseInt(m[1], 10) * 60 + parseFloat(m[2])) * 1000);
      const text = m[3].trim();
      if (text) out.push({ ms, text });
    }
  }
  out.sort((a, b) => a.ms - b.ms);
  return out;
}
/** @param {string} raw @returns {string} */
function lrcFrom(raw) {
  return parseLyricToLines(raw).map(({ ms, text }) => {
    const mm = String(Math.floor(ms / 60000)).padStart(2, '0');
    const ss = ((ms % 60000) / 1000).toFixed(2).padStart(5, '0');
    return '[' + mm + ':' + ss + ']' + text;
  }).join('\n');
}
/** OpenSubsonic songLyrics v1：line[] 带毫秒 start */
/** @param {string} raw @returns {object[]} */
function openSubsonicLrc(raw) {
  return parseLyricToLines(raw).map(({ ms, text }, i) => ({ index: i, start: ms, value: text }));
}
/**
 * KRC → OpenSubsonic songLyrics v2（line[] + **cueLine[]**，单位毫秒）
 *
 * KRC 一行形如：`[31090,2290]<0,350,0>爱<350,260,0>过<610,280,0>的…`
 *   外层 [行起始ms, 行时长ms]，内层 <字相对行首的偏移ms, 字时长ms, 0>字
 *
 * 为什么必须给 cueLine：Folia 的 parseNavidromeStructuredLyrics 只有在 cueLine 里有 cue 时间轴时
 * 才走逐字分支（`cues.flatMap(...)` 生成 words）；拿不到 cueLine 就退回 parseNavidromeLineLyrics，
 * 表现就是「歌词有、逐字动画没有」。而 pickMainCueLines 只会保留带 cue 的行，
 * 所以没有逐字的行也要补一个覆盖整行的 cue，否则那一行会整个消失。
 */
/** @param {string} raw @returns {object} */
function krcToStructured(raw) {
  const rows = [];
  for (const rawLine of String(raw || '').split('\n')) {
    const t = rawLine.trim();
    let m = t.match(/^\[(\d+),(\d+)\](.*)$/);                 // KRC
    if (!m) {
      const l = t.match(/^\[(\d+):(\d+(?:\.\d+)?)\](.*)$/);   // 已经是 LRC 的，只能做行级
      if (!l) continue;
      const ms = Math.round((parseInt(l[1], 10) * 60 + parseFloat(l[2])) * 1000);
      const text = l[3].replace(/\u200b/g, '').trim();
      if (text) rows.push({ ms, dur: 0, text, cue: null });
      continue;
    }
    const lineStart = parseInt(m[1], 10);
    const lineDur = parseInt(m[2], 10);
    const body = m[3];
    const cue = [];
    let text = '';
    const re = /<(\d+),(\d+),(\d+)>([^<]*)/g;                 // <偏移,时长,0>字
    let w;
    while ((w = re.exec(body))) {
      const off = parseInt(w[1], 10);
      const dur = parseInt(w[2], 10);
      const ch = w[4].replace(/\u200b/g, '');
      if (!ch) continue;
      cue.push({ start: lineStart + off, end: lineStart + off + Math.max(dur, 10), value: ch });
      text += ch;
    }
    if (!text) text = body.replace(/<[^>]*>/g, '').replace(/\u200b/g, '').trim();
    if (!text) continue;
    rows.push({ ms: lineStart, dur: lineDur, text, cue: cue.length ? cue : null });
  }
  rows.sort((a, b) => a.ms - b.ms);

  const line = [], cueLine = [];
  rows.forEach((r, i) => {
    const lineEnd = Math.max(r.ms + r.dur, r.ms + 1);
    line.push({ index: i, start: r.ms, value: r.text });
    const cue = (r.cue && r.cue.length)
      ? r.cue
      : [{ start: r.ms, end: lineEnd, value: r.text }];      // 无逐字的行补整行 cue，免得被丢掉
    cueLine.push({
      index: i, start: r.ms, end: Math.max(lineEnd, cue[cue.length - 1].end), value: r.text, cue,
    });
  });
  return { line, cueLine };
}
/** 毫秒 → `mm:ss.xx` */
const lrcTime = (ms) => String(Math.floor(ms / 60000)).padStart(2, '0') + ':' +
  ((ms % 60000) / 1000).toFixed(2).padStart(5, '0');
/**
 * KRC → enhanced-LRC：`[00:15.50]<00:15.50>肌<00:15.84>寒…`
 * 经典 Subsonic 的 getLyrics 只能传纯文本，Folia 会自己 detectTimedLyricFormat ——
 * 它认得 enhanced-lrc（`<\d\d:\d\d.\d\d>`），不认得 krc。
 * 有逐字就给逐字；没有逐字的行退化成「整行一个字」，视觉上等于行级。
 */
/** @param {string} raw @returns {string} */
function enhancedLrcFrom(raw) {
  return krcToStructured(raw).cueLine.map(cl => {
    const cues = (cl.cue && cl.cue.length) ? cl.cue : [{ start: cl.start, value: cl.value }];
    return '[' + lrcTime(cl.start) + ']' + cues.map(c => '<' + lrcTime(c.start) + '>' + c.value).join('');
  }).join('\n');
}

module.exports = { fixMojibake, parseLyricToLines, lrcFrom, openSubsonicLrc, krcToStructured, enhancedLrcFrom };
