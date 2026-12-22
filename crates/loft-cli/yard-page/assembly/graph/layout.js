// Where each thing of an Assembly's graph lies, fitted to the room the page gives it. The stations
// share the width by how much each holds, and the cards of each station are sized so that its
// column fits the height: the largest size whose rows fit, or where no size that holds a line of
// text does, the shapes of their kinds.

/**
 * @typedef {import('./model.js').Model} Model
 * @typedef {import('./model.js').GraphStation} GraphStation
 * @typedef {import('./model.js').GraphStage} GraphStage
 * @typedef {import('../assembly.js').Gate} Gate
 * @typedef {{ width: number, height: number }} Room
 * @typedef {{ key: string, x: number, y: number, w: number, h: number }} Place
 * @typedef {Place & { kind: 'head', station: GraphStation }} Head
 * @typedef {Place & { kind: 'frame', stage: GraphStage, station: GraphStation }} Frame
 * @typedef {Place & { kind: 'card', lines: number, stage: GraphStage, station: GraphStation } & import('./model.js').Card & { key: string }} Item
 * @typedef {{ kind: 'gate', key: string, gate: Gate, station: string, side: 'opens' | 'ends', shared: boolean }} GateMark
 * @typedef {{ heads: Head[], frames: Frame[], items: Item[], gates: GateMark[], top: number, width: number, height: number }} Layout
 */

/** The canvas's margin, and the gap between two stations, where their gates stand. */
const MARGIN = 4;
export const GATE = 28;
/** A station's head, a stage's title with the bar of its time, and the space beneath each. */
const HEAD = 52;
export const TITLE = 30;
const SPACE = 8;
/** A stage's inner margin, between two cards, and a line of a card's text. */
const INSET = 6;
const GAP = 4;
export const LINE = 13;
/** What a card holds beside its text, across and down. */
export const BESIDE = 22;
const AROUND = 6;
/** The smallest card and the widest, the least width of text worth drawing, and the largest shape. */
const CARD = { least: 12, widest: 232, text: 26, shape: 20 };
/** The narrowest column, where the width allows it. */
const COLUMN = 104;
/** The room above the heads, and that which the arcs of the returns take. */
const ABOVE = 10;
const ARCS = 30;

/**
 * The widths of columns that share `total` by their `weights`, none narrower than `least`.
 * @param {number} total
 * @param {number[]} weights
 * @param {number} least
 */
export function widths(total, weights, least) {
  const out = weights.map(() => least);
  let open = weights.map((_, index) => index);
  let room = total;
  while (open.length) {
    const sum = open.reduce((all, index) => all + weights[index], 0);
    const narrow = open.filter((index) => (room * weights[index]) / sum < least);
    if (!narrow.length) {
      for (const index of open) out[index] = (room * weights[index]) / sum;
      break;
    }
    room -= least * narrow.length;
    open = open.filter((index) => !narrow.includes(index));
  }
  return out;
}

/**
 * The size of the cards of a column `inner` wide whose stages hold `counts` cards: of the sizes
 * whose rows fit `room` high, the one that shows the most of a title; where none with a line of
 * text fits, the largest shape that does, or else the smallest there is.
 * @param {number[]} counts
 * @param {number} inner
 * @param {number} room
 * @returns {{ perRow: number, w: number, h: number, lines: number }}
 */
export function fit(counts, inner, room) {
  const titles = counts.length * (TITLE + INSET + SPACE);
  const fits = (/** @type {number} */ perRow, /** @type {number} */ tall) => titles + counts.reduce((all, count) => all + Math.ceil(count / perRow), 0) * (tall + GAP) <= room;
  const fewest = Math.max(1, Math.ceil((inner + GAP) / (CARD.widest + GAP)));
  const widthOf = (/** @type {number} */ perRow) => (inner - (perRow - 1) * GAP) / perRow;
  let best = null;
  let shown = 0;
  for (let perRow = fewest; widthOf(perRow) - BESIDE >= CARD.text; perRow += 1) {
    const w = widthOf(perRow);
    for (const lines of [3, 2, 1]) {
      const tall = lines * LINE + AROUND;
      const text = (w - BESIDE) * lines;
      if (text > shown && fits(perRow, tall)) {
        best = { perRow, w, h: tall, lines };
        shown = text;
      }
    }
  }
  if (best) return best;
  for (let perRow = fewest; ; perRow += 1) {
    const w = widthOf(perRow);
    const tall = Math.max(CARD.least, Math.min(w, CARD.shape));
    if (fits(perRow, tall) || w <= CARD.least) return { perRow, w, h: tall, lines: 0 };
  }
}

/**
 * A column at `x`, `w` wide: the head of its station, and each stage's frame with its cards in
 * rows; and how far down it reaches.
 * @param {GraphStation} station
 * @param {GraphStage[]} stages
 * @param {{ x: number, w: number, top: number, height: number }} room
 */
function column(station, stages, { x, w, top, height }) {
  /** @type {Frame[]} */ const frames = [];
  /** @type {Item[]} */ const items = [];
  let y = top + HEAD + SPACE;
  const size = fit(stages.map((stage) => stage.cards.length), w - INSET * 2, height - y);
  for (const stage of stages) {
    stage.cards.forEach((card, index) => {
      const across = index % size.perRow;
      const down = Math.floor(index / size.perRow);
      items.push({ ...card, kind: 'card', stage, station, x: x + INSET + across * (size.w + GAP), y: y + TITLE + down * (size.h + GAP), w: size.w, h: size.h, lines: size.lines });
    });
    const rows = Math.ceil(stage.cards.length / size.perRow);
    const h = TITLE + rows * (size.h + GAP) - (rows ? GAP : 0) + INSET;
    frames.push({ kind: 'frame', key: `frame:${stage.key}`, stage, station, x, y, w, h });
    y += h + SPACE;
  }
  return { head: /** @type {Head} */ ({ kind: 'head', key: `head:${station.id}`, station, x, y: top, w, h: HEAD }), frames, items, bottom: y };
}

/**
 * The gates of `shown`, each in the gap beside its station; a gate that ends a station and one
 * that opens the next share the gap between them.
 * @param {GraphStation[]} shown
 * @returns {GateMark[]}
 */
function gatesOf(shown) {
  return shown.flatMap((station, index) => {
    const mark = (/** @type {Gate | undefined} */ gate, /** @type {'opens' | 'ends'} */ side, /** @type {Gate | undefined} */ beside) =>
      gate ? [/** @type {GateMark} */ ({ kind: 'gate', key: `gate:${gate.id}`, gate, station: station.id, side, shared: Boolean(beside) })] : [];
    return [...mark(station.opens, 'opens', shown[index - 1]?.ends), ...mark(station.ends, 'ends', shown[index + 1]?.opens)];
  });
}

/**
 * Where the stations of `model` lie in `room`, all of them or the one `picked` alone, with their
 * stages, their cards and their gates. The graph is as wide as the room, and no taller unless its
 * smallest cards need more.
 * @param {Model} model
 * @param {Room} room
 * @param {string} [picked]
 * @returns {Layout}
 */
export function lay(model, room, picked) {
  const shown = picked ? model.stations.filter((station) => station.id === picked) : model.stations;
  const top = !picked && shown.some((station) => station.returns.length) ? ARCS : ABOVE;
  const stagesOf = shown.map((station) => model.stages.filter((stage) => stage.station === station.id));
  const cards = stagesOf.map((stages) => stages.reduce((all, stage) => all + stage.cards.length, 0));
  const left = shown[0]?.opens ? GATE : MARGIN;
  const right = shown.at(-1)?.ends ? GATE : MARGIN;
  const usable = room.width - left - right - GATE * (shown.length - 1);
  const spans = widths(usable, cards.map((count) => Math.sqrt(count) + 1.5), Math.min(COLUMN, usable / Math.max(1, shown.length)));
  let x = left;
  const columns = shown.map((station, index) => {
    const made = column(station, stagesOf[index], { x, w: spans[index], top, height: room.height });
    x += spans[index] + GATE;
    return made;
  });
  const deepest = Math.max(top + HEAD + SPACE, ...columns.map((each) => each.bottom));
  return {
    heads: columns.map((each) => each.head),
    frames: columns.flatMap((each) => each.frames),
    items: columns.flatMap((each) => each.items),
    gates: gatesOf(shown),
    top,
    width: room.width,
    height: deepest,
  };
}
