// Where each thing of an Assembly's graph lies: the columns share the width, the cards of a column
// take the largest size that keeps it within the height, and the gates stand between the columns;
// and how a card's text is wrapped and cut.

import '../../dom.js';

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { fit, lay, widths } from '../../../../yard-page/assembly/graph/layout.js';
import { clip, wrap } from '../../../../yard-page/assembly/graph/text.js';
import { ROOM, busy, graphOf, recorder } from './busy.js';

/** The graph of an Assembly whose Build stage holds `count` tasks. */
function crowded(count) {
  const model = graphOf(busy());
  const build = model.stages.find((stage) => stage.id === 'build');
  const [card] = build?.cards ?? [];
  if (build) build.cards = Array.from({ length: count }, (_, index) => ({ ...card, key: `task-${index}`, title: `Task number ${index}` }));
  return model;
}

/** The cards `layout` draws at the station `id`. */
const cardsAt = (layout, id) => layout.items.filter((item) => item.station.id === id);

test('the columns of the graph lie in the order of the line and share the width of the page by how much each holds, whatever that width', () => {
  for (const width of [320, 640, 960, 1600]) {
    const layout = lay(crowded(120), { width, height: ROOM.height });
    assert.deepEqual(layout.heads.map((head) => head.station.id), ['order', 'specify', 'build', 'qa', 'ship']);
    assert.equal(layout.width, width);
    layout.heads.reduce((end, head) => {
      assert.ok(head.x > end, `${head.station.title} follows the column before it at ${width}`);
      return head.x + head.w;
    }, 0);
    const ends = [...layout.heads, ...layout.frames, ...layout.items].map((each) => each.x + each.w);
    assert.ok(Math.max(...ends) <= width, `nothing lies past ${width}`);
  }
  const [order, , build] = lay(crowded(120), ROOM).heads;
  assert.ok(build.w > order.w * 2, 'the column that holds the most is the widest');
  assert.deepEqual(widths(300, [1, 1, 4], 60), [60, 60, 180]);
});

test('every card of a column takes one size, the largest of one to three lines that keeps the column within the height', () => {
  const lines = [1, 3, 12, 40, 90].map((count) => {
    const layout = lay(crowded(count), ROOM);
    const cards = cardsAt(layout, 'build');
    assert.equal(cards.length, count);
    for (const side of /** @type {const} */ (['w', 'h', 'lines'])) assert.equal(new Set(cards.map((card) => card[side])).size, 1, `${side} of ${count} cards`);
    assert.ok(layout.height <= ROOM.height, `${count} cards stay within the height`);
    return cards[0].lines;
  });
  assert.equal(lines[0], 3);
  assert.deepEqual([...lines].sort((a, b) => b - a), lines, 'the more cards, the fewer lines');
  assert.ok(lines.includes(1) || lines.includes(2));
  // Each card is as large as the room lets it be: in a little less room it would not fit.
  const roomy = fit([12], 230, 400);
  const tight = fit([12], 230, 200);
  assert.ok(roomy.lines * roomy.w > tight.lines * tight.w);
  assert.deepEqual([fit([1], 230, 400).lines, fit([1], 230, 70).lines], [3, 1]);
});

test('no two cards of the graph overlap, and each lies within the frame of its stage', () => {
  const layout = lay(crowded(90), ROOM);
  for (const item of layout.items) {
    const frame = layout.frames.find((each) => each.stage.key === item.stage.key);
    assert.ok(frame && item.x >= frame.x && item.y >= frame.y && item.x + item.w <= frame.x + frame.w + 0.01 && item.y + item.h <= frame.y + frame.h, item.title);
  }
  const cards = cardsAt(layout, 'build');
  for (const [index, card] of cards.entries()) {
    const over = cards.slice(index + 1).find((each) => each.x < card.x + card.w && card.x < each.x + each.w && each.y < card.y + card.h && card.y < each.y + each.h);
    assert.ok(!over, `${card.title} over ${over?.title}`);
  }
});

test('where no card of a column can show a line of text within the height, its cards are the shapes of their kinds', () => {
  const layout = lay(crowded(400), ROOM);
  const [card] = cardsAt(layout, 'build');
  assert.equal(card.lines, 0);
  assert.ok(layout.height <= ROOM.height, 'and the column stays within the height');
  assert.ok(cardsAt(layout, 'order').every((each) => each.lines > 0), 'while another column keeps its text');
});

test('where even the smallest shapes need more than the height, the graph reaches down as far as they need', () => {
  const layout = lay(crowded(4000), ROOM);
  assert.equal(cardsAt(layout, 'build')[0].lines, 0);
  assert.ok(layout.height > ROOM.height);
  assert.ok(Math.max(...layout.items.map((item) => item.y + item.h)) <= layout.height);
});

test('each gate of the graph stands at the side of its station it opens or ends', () => {
  const { gates } = lay(graphOf(busy()), ROOM);
  assert.deepEqual(
    gates.map((mark) => [mark.gate.id, mark.station, mark.side, mark.shared]),
    [
      ['intent-agreed', 'order', 'ends', false],
      ['spec-approved', 'specify', 'ends', true],
      ['plan-approved', 'build', 'opens', true],
      ['ship-approved', 'ship', 'opens', false],
    ],
  );
});

test('a graph narrowed to a station lays out that station alone, over the whole width', () => {
  const layout = lay(graphOf(busy()), ROOM, 'build');
  assert.deepEqual(layout.heads.map((head) => head.station.id), ['build']);
  assert.deepEqual([...new Set(layout.items.map((item) => item.station.id))], ['build']);
  assert.ok(layout.heads[0].w > ROOM.width * 0.9);
});

test('a title longer than the lines of its card is wrapped by its words and cut with an ellipsis', () => {
  // The recorded canvas takes every character to be 6 pixels wide.
  const ctx = recorder();
  assert.deepEqual(wrap(ctx, 'Store the shelf', 200, 3), ['Store the shelf']);
  assert.deepEqual(wrap(ctx, 'Store the shelf in one table', 66, 3), ['Store the', 'shelf in', 'one table']);
  assert.deepEqual(wrap(ctx, 'Store the shelf in one table', 66, 2), ['Store the', 'shelf in o…']);
  assert.deepEqual(wrap(ctx, 'Store the shelf in one table', 66, 1), ['Store the…']);
  assert.deepEqual(wrap(ctx, 'crates/shelf/src/import.rs', 66, 2), ['crates/shel', 'f/src/impo…'], 'a word longer than a line is broken');
  assert.equal(clip(ctx, 'Store', 12), '', 'nothing is shown where fewer than two characters would be');
});
