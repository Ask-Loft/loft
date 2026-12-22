// What the tests of an Assembly's graph share: an Assembly that went through every station with
// subagents, Loft runs, waits, a fix and a dropped task in it; what its graph shows at a time; and
// a canvas that records what is drawn on it, whose frames the test asks for one at a time.

import { chart } from '../../../../yard-page/activity/lanes.js';
import { modelOf } from '../../../../yard-page/assembly/graph/model.js';
import { EXPLORE, MAIN, PERSON, key } from '../../fixtures.js';
import { T, delivered } from '../delivered.js';

/** The room the graph takes before a page gives it one. */
export const ROOM = { width: 960, height: 560 };

/** A subagent's run for the stage `stage`, unended where no `ended` is given. */
function run(agent, type, stage, started, ended) {
  return { agent, type, stage: stage.key, started: T(started), ...(ended ? { ended: T(ended) } : {}) };
}

/** A Loft run of `command` for the stage `stage`. */
function loft(command, stage, started, ended, failed = false) {
  return { agent: 'main', commands: [command], stage: stage.key, started: T(started), ended: T(ended), failed };
}

/** A submission of `block`, sent at `sent` and, where `answered` is given, answered then. */
function submission(block, sent, answered) {
  const act = (at) => ({ at: T(at), revision: 4, by: MAIN });
  return {
    key: key(),
    agent: MAIN,
    state: answered ? 'answered' : 'open',
    blocks: [block.key],
    changes: [{ what: 'sent', act: act(sent) }, ...(answered ? [{ what: 'answered', act: act(answered) }] : [])],
  };
}

/**
 * An Assembly that went through every station. Its Build stage holds a task done, a fix at work
 * that the Explore subagent a1 took over, a task dropped with its reason, two Explore subagents, a
 * question that waits on the person and three Loft runs, one of them failed. The session of its
 * Specify stage stopped before its Plan subagent ended, and a Review subagent of its QA stage runs
 * on in a session still heard.
 */
export function busy() {
  const made = delivered();
  const { specify, build, check } = made.stages;
  const { intent, store, importing, sync, asked } = made.blocks;
  store.times = { listed: T('12:02'), started: T('12:05'), ended: T('12:20') };
  importing.times = { listed: T('12:02'), started: T('12:21') };
  Object.assign(importing.version.body, { state: 'active', type: 'fix', assignee: EXPLORE });
  sync.times = { listed: T('12:02'), ended: T('12:26') };
  sync.version.body.reason = 'Another Assembly syncs shelves.';
  made.log.sent = [submission(intent, '10:20', '10:30'), submission(asked, '12:24')];
  made.log.activity = [
    {
      host: 'claude-code',
      session: 's1',
      stopped: true,
      lastEnded: T('14:30'),
      turns: [{ started: T('10:00'), ended: T('14:30') }],
      subagents: [
        run('plan0000-1', 'Plan', specify, '11:30'),
        run('a1', 'Explore', build, '12:21', '12:25'),
        run('a1', 'Explore', build, '12:27', '12:28'),
        run('a2', 'Explore', build, '12:22', '12:24'),
      ],
      loft: [loft('check', build, '12:06', '12:07'), loft('check', build, '12:08', '12:09', true), loft('fmt', build, '12:10', '12:11')],
    },
    { host: 'claude-code', session: 's3', stopped: false, lastEnded: T('14:30'), turns: [], subagents: [run('r1', 'Review', check, '12:41')], loft: [] },
  ];
  return made;
}

/** A time of the first of January, 2026, in milliseconds. @param {string} hhmm */
export const at = (hhmm) => Date.parse(T(hhmm));

/** What the graph of `made` shows at `time`, or now where none is given. */
export function graphOf(made, time = Infinity) {
  return modelOf(chart(made.log, Date.now()), made.log, made.assembly, time);
}

/** The stage of the graph `model` whose id is `id`, and its cards of `type`. */
export function stageOf(model, id) {
  return model.stages.find((stage) => stage.id === id);
}

/** The cards of `type` the stage `id` of the graph `model` holds. */
export function cardsOf(model, id, type) {
  return (stageOf(model, id)?.cards ?? []).filter((card) => card.type === type);
}

/** The Assembly `made` at work at `station`, whose cycles after `cycle` have not been. */
export function stopAt(made, station, cycle, state = 'at work') {
  const last = made.assembly.cycles.findIndex((each) => each.key === cycle);
  const cycles = made.assembly.cycles.slice(0, last + 1).map((each, index) => (index === last ? { ...each, end: undefined } : each));
  Object.assign(made.assembly, { station, cycle, state, cycles });
  return made;
}

/** The gate `id` of the Assembly `made` as `state` has it, passed by the person at `hhmm` where it is passed. */
export function setGate(made, id, state, hhmm) {
  const gate = made.assembly.gates.find((each) => each.id === id);
  Object.assign(gate, { state, passed: hhmm ? { act: { at: T(hhmm), revision: 5, by: PERSON }, channel: 'page' } : undefined });
}

/** How wide the recorded canvas takes a character to be. */
const WIDE = 6;

/**
 * A canvas's 2D context that records each call with the colors and the strength it was made with,
 * its characters all one width.
 * @returns {any}
 */
export function recorder() {
  /** @type {any[]} */
  const calls = [];
  const look = /** @type {Record<string, any>} */ ({ font: '', fillStyle: '', strokeStyle: '', globalAlpha: 1, lineWidth: 1, textBaseline: '' });
  return new Proxy(look, {
    get(target, name) {
      if (name === 'calls') return calls;
      if (name === 'measureText') return (/** @type {string} */ text) => ({ width: text.length * WIDE });
      if (String(name) in target) return target[String(name)];
      return (/** @type {any[]} */ ...args) => void calls.push({ name, args, ...target });
    },
  });
}

/** The words `ctx` drew since it was last cleared, in order. */
export function wordsOn(ctx) {
  return drawnOn(ctx)
    .filter((call) => call.name === 'fillText')
    .map((call) => call.args[0]);
}

/** The calls made of `ctx` since it was last cleared. */
export function drawnOn(ctx) {
  return ctx.calls.slice(ctx.calls.findLastIndex((/** @type {any} */ call) => call.name === 'clearRect'));
}

/**
 * Takes over the window's frames and its clock: each frame comes when the test asks for it, 16
 * milliseconds after the one before.
 */
export function frames() {
  /** @type {(() => void) | null} */
  let next = null;
  let clock = 1000;
  window.requestAnimationFrame = /** @type {any} */ ((/** @type {() => void} */ callback) => ((next = callback), 1));
  window.cancelAnimationFrame = () => void (next = null);
  performance.now = () => clock;
  return {
    /** Draws up to `most` frames, each `apart` milliseconds after the last; gives how many were asked for. */
    run(most = 1, apart = 16) {
      let ran = 0;
      while (next && ran < most) {
        const callback = next;
        next = null;
        clock += apart;
        ran += 1;
        callback();
      }
      return ran;
    },
    /** Whether a frame is asked for. */
    isAsked: () => next !== null,
  };
}
