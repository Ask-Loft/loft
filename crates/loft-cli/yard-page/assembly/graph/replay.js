// The replay of an Assembly in its graph: the time drawn, which runs from the Assembly's start to
// its last record, and the controls that play it, pause it, move it and bring back the Assembly as
// it stands.

import { h } from '../../dom.js';
import { when } from '../../format.js';

/**
 * @typedef {{ from: number, to: number, at: number, playing: boolean }} Replay
 * `at` is the time drawn, or infinite while the Assembly is drawn as it stands.
 */

/** How long a whole Assembly takes to replay, in milliseconds. */
const PLAYED = 45_000;
/** The steps the range moves in. */
const STEPS = 1000;

/** @returns {Replay} */
export function live() {
  return { from: 0, to: 1, at: Infinity, playing: false };
}

/**
 * Plays `replay` on by `passed` milliseconds of the person's time; at its end the Assembly is
 * drawn as it stands again.
 * @param {Replay} replay
 * @param {number} passed
 */
export function advance(replay, passed) {
  if (!replay.playing) return;
  replay.at += (passed / PLAYED) * (replay.to - replay.from);
  if (replay.at >= replay.to) Object.assign(replay, { at: Infinity, playing: false });
}

/**
 * The controls of `replay`, each of which calls `onChange` once it changed it, and `show`, which
 * draws them as the replay stands.
 * @param {Replay} replay
 * @param {() => void} onChange
 */
export function replayControls(replay, onChange) {
  const play = h('button', { type: 'button', class: 'graph-play' });
  const range = /** @type {HTMLInputElement} */ (h('input', { type: 'range', class: 'graph-range', 'aria-label': 'The time the graph shows', min: 0, max: STEPS, step: 1 }));
  const time = h('span', { class: 'graph-time' });
  const end = /** @type {HTMLButtonElement} */ (h('button', { type: 'button', class: 'graph-live' }, 'Live'));
  const change = (/** @type {Partial<Replay>} */ changed) => {
    Object.assign(replay, changed);
    onChange();
  };
  play.addEventListener('click', () => change(replay.playing ? { playing: false } : { playing: true, at: replay.at >= replay.to ? replay.from : replay.at }));
  range.addEventListener('input', () => change({ playing: false, at: replay.from + ((replay.to - replay.from) * Number(range.value)) / STEPS }));
  end.addEventListener('click', () => change({ playing: false, at: Infinity }));
  const show = () => {
    const replayed = replay.at !== Infinity;
    play.textContent = replay.playing ? 'Pause' : replayed ? 'Play' : 'Replay';
    range.value = String(Math.round(((Math.min(replay.at, replay.to) - replay.from) / (replay.to - replay.from)) * STEPS));
    time.textContent = replayed ? when(new Date(replay.at).toISOString()) : 'Live';
    end.disabled = !replayed;
  };
  return { controls: h('div', { class: 'graph-replay' }, play, range, time, end), show };
}
