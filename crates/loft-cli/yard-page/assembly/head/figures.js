// The figures of an Assembly and of one of its cycles, drawn in one form in the Assembly's head and
// beside the title of a station's record: the time at work, the time waiting on the person, the
// time paused and the revisions where there are any, and the tokens, which open the costs. Each
// is an icon and its number; its name shows while the person points at it or it has the focus.

import { h } from '../../dom.js';
import { icon } from '../../drawing/icons.js';
import { length, tokens as amount, who } from '../../format.js';

/**
 * @typedef {{ atWork?: number, waiting?: number, paused?: number, revisions?: number,
 *   people?: { name: string }[] }} Figures The times in seconds.
 * @typedef {{ input?: number, cacheRead?: number, cacheWrite?: number, output?: number }} Counts
 */

/** The four counts of tokens, in order, with their words. @type {[keyof Counts, string][]} */
const COUNTS = [
  ['input', 'input'],
  ['cacheRead', 'cache read'],
  ['cacheWrite', 'cache write'],
  ['output', 'output'],
];

/**
 * Each of the four counts of `sums` in words, one it gives none of as not reported.
 * @param {Counts} sums
 */
function countLines(sums) {
  return COUNTS.map(([key, word]) => `${sums[key] === undefined ? 'not reported' : amount(sums[key])} ${word}`);
}

/**
 * The four counts of `sums` in words, or that none were counted.
 * @param {Counts | undefined} sums
 */
export function countWords(sums) {
  return sums ? countLines(sums).join(', ') : 'no tokens counted yet';
}

/** The sum of the four counts of `sums`, as the page shows an amount. @param {Counts} sums */
export const totalOf = (sums) => amount(COUNTS.reduce((all, [key]) => all + (sums[key] ?? 0), 0));

/**
 * The tokens of the whole of the Assembly whose Yard Log is `log`, as the page server summed
 * them: a main's whole intent, its sub-assemblies' included, else its own; none where none
 * were counted.
 * @param {any} log
 * @returns {Counts | undefined}
 */
export function wholeOf(log) {
  const sums = log.tokenSums;
  const whole = sums?.intent ? { counted: sums.intent.counted, all: sums.intent.tokens } : sums;
  return whole?.counted ? whole.all : undefined;
}

/**
 * A part that gives `lines` beneath it while the person points at it or it has the focus, and
 * gives them to a reader as its description: a button where a press of it does something.
 * @param {string} name
 * @param {any[]} lines
 * @param {any[]} children
 * @param {() => void} [onPress]
 */
export function telling(name, lines, children, onPress) {
  const id = `${name}-tip`;
  const tip = h('span', { class: 'head-tip', role: 'tooltip', id }, lines.filter(Boolean).map((line) => h('span', {}, line)));
  const attributes = { class: ['telling', name], 'aria-describedby': id };
  return onPress
    ? h('button', { type: 'button', ...attributes, onclick: onPress }, children, tip)
    : h('span', { tabindex: 0, ...attributes }, children, tip);
}

/**
 * When `scope` started, as `words`, giving who started it.
 * @param {string} scope
 * @param {{ at: string, by?: any }} started
 * @param {string} words
 */
export function startFigure(scope, started, words) {
  return telling(`${scope}-start`, [`Started by ${who(started.by)}`], [
    icon('start'),
    h('span', { class: 'sr-only' }, 'Started '),
    h('time', { datetime: started.at }, words),
  ]);
}

/**
 * The figures of `scope`, each where it is given, and the time paused and the revisions only where
 * there are any. The time waiting on the person gives the people it waited on. The tokens are the
 * sum of the four counts of `sums` and lead where `onCosts` does.
 * @param {string} scope
 * @param {Figures} figures
 * @param {Counts | undefined} sums
 * @param {() => void} onCosts
 */
export function figuresOf(scope, figures, sums, onCosts) {
  /**
   * @param {string} name @param {import('../../drawing/icons.js').IconName} mark
   * @param {string} word @param {string | null} value @param {string | null} [more]
   */
  const figure = (name, mark, word, value, more) =>
    value === null ? null : telling(`${scope}-${name}`, [word, more], [icon(mark), h('span', { class: 'sr-only' }, `${word} `), h('span', { class: 'figure' }, value)]);
  const time = (/** @type {number | undefined} */ seconds) => (seconds === undefined ? null : length(seconds * 1000));
  const people = figures.people?.length ? `People: ${figures.people.map((person) => person.name).join(', ')}` : null;
  return [
    figure('at-work', 'clock', 'At work', time(figures.atWork)),
    figure('waiting', 'person', 'Waiting on you', time(figures.waiting), people),
    figure('paused', 'pause', 'Paused', figures.paused ? time(figures.paused) : null),
    figure('revisions', 'pencil', 'Revisions', figures.revisions ? String(figures.revisions) : null),
    sums
      ? telling(
          `${scope}-tokens`,
          ['Tokens', ...countLines(sums)],
          [icon('tokens'), h('span', { class: 'sr-only' }, 'Tokens '), h('span', { class: 'figure' }, totalOf(sums))],
          onCosts,
        )
      : null,
  ];
}

/**
 * The figures of the whole Assembly: the sums of those of its cycles, each where any cycle gives it.
 * @param {Figures[]} cycles
 * @returns {Figures}
 */
export function totals(cycles) {
  const sum = (/** @type {'atWork' | 'waiting' | 'paused' | 'revisions'} */ key) => {
    const given = cycles.map((cycle) => cycle[key]).filter((value) => value !== undefined);
    return given.length ? given.reduce((all, value) => all + value, 0) : undefined;
  };
  return { atWork: sum('atWork'), waiting: sum('waiting'), paused: sum('paused'), revisions: sum('revisions') };
}
