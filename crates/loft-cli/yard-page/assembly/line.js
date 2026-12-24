// An Assembly's line, drawn as a rail beneath its head: the stations of the line it carries, in
// order, each a wide tile with where it stands, how many cycles it took and each return to it,
// and its gates where they stand on the rail, a gate that opens a station before it and one that
// ends a station after it, each label lowered beneath the tiles. The Assembly's own station is
// marked as the current one; picking a station shows its record below the line.

import { h } from '../dom.js';
import { actor } from '../agents.js';
import { icon } from '../drawing/icons.js';
import { count, length, when, who } from '../format.js';

/**
 * @typedef {import('./assembly.js').Station} Station
 * @typedef {import('./assembly.js').Gate} Gate
 * @typedef {import('./assembly.js').Working} Working
 */

/**
 * Where a station stands, in words: done with how long it took, or its state.
 * @param {Station} station
 */
export function stationWords(station) {
  if (station.state === 'done') return station.took === undefined ? 'done' : `done in ${length(station.took)}`;
  return station.state;
}

/** No agent at work, as where nothing is known of them. */
const IDLE = { turn: false, subagent: false };

/**
 * Where a station stands, as its tile and the title of its record show it. At work it is a
 * spinner, which turns while an agent works; waiting on the person it is an icon of a person,
 * beside a turning spinner while a subagent works on. Each icon's words are its title, and what a
 * reader is given.
 * @param {Station} station
 * @param {Working} [working]
 */
export function stationState(station, working = IDLE) {
  const words = stationWords(station);
  const waits = station.state === 'waits on you';
  const draws = waits || station.state === 'at work';
  // A turn is held open while it waits on the person, so only a subagent works on then.
  const turns = draws && (working.subagent || (working.turn && !waits));
  const told = waits ? (turns ? 'Waits on you, while a subagent works on' : 'Waits on you') : turns ? 'At work' : 'At work, with no agent running now';
  return h(
    'span',
    { class: ['station-state', `state--${station.state.replaceAll(' ', '-')}`, turns ? 'is-turning' : null], title: draws ? told : null },
    waits ? icon('person') : null,
    draws && (turns || !waits) ? icon('working') : null,
    draws ? h('span', { class: 'sr-only' }, words) : words,
  );
}

/**
 * Where a gate stands, as its label shows it: not reached, waiting on the person, or the time it
 * was passed above who passed it.
 * @param {Gate} gate
 */
function gateState(gate) {
  if (gate.state === 'passed' && gate.passed) {
    return h(
      'span',
      { class: 'gate-state' },
      h('time', { class: 'gate-when', datetime: gate.passed.act.at }, when(gate.passed.act.at)),
      h('span', { class: 'gate-who', title: who(gate.passed.act.by) }, h('span', { class: 'sr-only' }, 'by '), actor(gate.passed.act.by)),
    );
  }
  return h('span', { class: 'gate-state' }, gate.state);
}

/**
 * A gate on the rail: a diamond where it stands, and its label lowered beneath the stations,
 * joined to the diamond by a stem.
 * @param {Gate | undefined} gate
 * @param {'opens' | 'ends'} place
 */
function gateMark(gate, place) {
  if (!gate) return null;
  return h(
    'li',
    { class: ['line-gate', `gate--${gate.state.replaceAll(' ', '-')}`, `gate--${place}`], dataset: { gate: gate.id } },
    h('span', { class: 'gate-stem', 'aria-hidden': 'true' }),
    h('span', { class: 'gate-label' }, h('span', { class: 'gate-id' }, gate.id.replaceAll('-', ' ')), gateState(gate)),
  );
}

/**
 * The returns to a station, within its tile: the station each came from, and the person's reason,
 * whole in its title where the tile cuts it short.
 * @param {Station} station
 * @param {Map<string, string>} titles
 */
function returnsTo(station, titles) {
  if (!station.returns.length) return null;
  return h(
    'span',
    { class: 'returns' },
    station.returns.map((back) =>
      h('span', { class: 'return', title: back.reason }, `Sent back from ${titles.get(back.from) ?? back.from}: `, h('q', {}, back.reason)),
    ),
  );
}

/**
 * A station on the rail, which shows its record when picked.
 * @param {Station} station
 * @param {boolean} shown
 * @param {Map<string, string>} titles
 * @param {(station: string) => void} onPick
 * @param {Working} [working]
 */
function stationMark(station, shown, titles, onPick, working) {
  return h(
    'li',
    { class: ['line-station', `status--${station.state.replaceAll(' ', '-')}`, station.current ? 'is-current' : null] },
    h(
      'button',
      {
        type: 'button',
        class: 'station-pick',
        'aria-pressed': shown ? 'true' : 'false',
        'aria-current': station.current ? 'step' : null,
        onclick: () => onPick(station.id),
      },
      h('span', { class: 'station-title' }, station.title),
      stationState(station, working),
      station.cycles.length > 1 ? h('span', { class: 'station-cycles' }, count(station.cycles.length, 'cycle')) : null,
      returnsTo(station, titles),
    ),
  );
}

/**
 * The rail of `stations`, with the station whose record is shown marked as pressed.
 * @param {Station[]} stations
 * @param {string} shown
 * @param {(station: string) => void} onPick
 * @param {Working} [working] whether an agent works on the Assembly now
 */
export function assemblyLine(stations, shown, onPick, working) {
  const titles = new Map(stations.map((station) => [station.id, station.title]));
  return h(
    'nav',
    { class: 'assembly-line', 'aria-label': 'The line', parts: true },
    h(
      'ol',
      { parts: true },
      stations.flatMap((station) => [
        gateMark(station.opens, 'opens'),
        stationMark(station, station.id === shown, titles, onPick, working),
        gateMark(station.ends, 'ends'),
      ]),
    ),
  );
}
