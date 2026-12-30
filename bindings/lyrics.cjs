'use strict'
const {isDeepStrictEqual} = require('node:util')

function bindLyrics(original, mode = process.env.FOLIA_LYRICS_MODE, report = () => {},
                    load = () => require('../rust/folia-lyrics/index.cjs')) {
  if (!['new', 'shadow'].includes(mode)) return original
  let native
  try { native = load() } catch (error) {
    report('unavailable', error)
    return original
  }
  const api = {...original}
  for (const name of ['fixMojibake','parseLyricToLines','openSubsonicLrc','lrcFrom','krcToStructured','enhancedLrcFrom']) {
    if (typeof original[name] !== 'function' || typeof native[name] !== 'function') continue
    api[name] = function (raw) {
      // The native codec only accepts well-formed strings. Oversized decimal
      // timestamps can lose precision differently in parseInt and Rust.
      if (arguments.length !== 1 || typeof raw !== 'string' || !raw.isWellFormed?.() ||
          /[0-9]{16}/.test(raw)) return original[name].apply(this, arguments)
      let next
      try { next = native[name](raw) } catch (error) {
        report('fallback', name)
        return original[name].call(this, raw)
      }
      if (mode === 'new') return next
      const prev = original[name].call(this, raw)
      if (!isDeepStrictEqual(next, prev)) report('mismatch', name)
      return prev
    }
  }
  return api
}
module.exports = {bindLyrics, ...bindLyrics(require('../reference/lyrics.cjs'))}
