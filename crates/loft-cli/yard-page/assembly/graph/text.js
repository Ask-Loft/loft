// Text on the graph's canvas, which breaks and cuts none of its own: a title wrapped by its words
// into the lines its card has, and cut with an ellipsis where it is longer.

/** @typedef {{ measureText: (text: string) => { width: number } }} Measure */

const ELLIPSIS = '…';

/**
 * How many characters of the start of `text` fit `width`.
 * @param {Measure} ctx
 * @param {string} text
 * @param {number} width
 */
function fitting(ctx, text, width) {
  let low = 0;
  let high = text.length;
  while (low < high) {
    const middle = Math.ceil((low + high) / 2);
    if (ctx.measureText(text.slice(0, middle)).width <= width) low = middle;
    else high = middle - 1;
  }
  return low;
}

/**
 * `text` cut to `width` with an ellipsis, or nothing where fewer than two of its characters would
 * show.
 * @param {Measure} ctx
 * @param {string} text
 * @param {number} width
 */
export function clip(ctx, text, width) {
  if (width <= 0) return '';
  if (ctx.measureText(text).width <= width) return text;
  const shown = fitting(ctx, text, width - ctx.measureText(ELLIPSIS).width);
  return shown >= 2 ? `${text.slice(0, shown).trimEnd()}${ELLIPSIS}` : '';
}

/**
 * `text` wrapped by its words into at most `lines` lines `width` wide, the last cut where text
 * remains; a word longer than a line is broken.
 * @param {Measure} ctx
 * @param {string} text
 * @param {number} width
 * @param {number} lines
 */
export function wrap(ctx, text, width, lines) {
  const wrapped = [];
  let rest = text.trim().replace(/\s+/g, ' ');
  while (wrapped.length < lines - 1 && ctx.measureText(rest).width > width) {
    const end = fitting(ctx, rest, width);
    if (!end) return [];
    const space = rest.lastIndexOf(' ', end);
    const cut = space > 0 ? space : end;
    wrapped.push(rest.slice(0, cut));
    rest = rest.slice(cut).trimStart();
  }
  return [...wrapped, clip(ctx, rest, width)].filter(Boolean);
}
