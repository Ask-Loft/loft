// The head of an Assembly's view: the path of its repository and its label, or the short form of
// its key until it has one; its name; and when it started and shipped, each after an icon of its
// own. Pointing at the path, or giving it the focus, shows the tree, the branch and the branch it
// was cut from, and the start who started it. Beneath them stand, once dropped or paused, when and
// why, and the controls that pause, resume or send it back. The controls and the tabs of the views
// follow it, as on a plain Yard Log.

import { h } from '../dom.js';
import { base, dated, when } from '../format.js';
import { actor } from '../agents.js';
import { icon } from '../activity/blocks.js';
import { headTools } from '../activity/log.js';
import { assemblyControls } from './controls.js';

/**
 * A part of the head that gives `lines` beneath it while the person points at it or it has the
 * focus, and gives them to a reader as its description.
 * @param {string} name
 * @param {any[]} lines
 * @param {...any} children
 */
function telling(name, lines, ...children) {
  const id = `${name}-tip`;
  return h(
    'span',
    { class: ['telling', name], tabindex: 0, 'aria-describedby': id },
    children,
    h('span', { class: 'head-tip', role: 'tooltip', id }, lines.filter(Boolean).map((line) => h('span', {}, line))),
  );
}

/**
 * The path that leads to the Assembly's name: its repository, then its label or short key.
 * @param {any} log
 * @param {any} assembly
 * @param {import('../activity/log.js').LogContext} context
 */
function path(log, assembly, context) {
  const step = () => h('span', { class: 'path-step', 'aria-hidden': 'true' }, '/');
  const from = log.yardLog?.base;
  return telling(
    'assembly-path',
    [`Tree ${base(context.tree)}`, `Branch ${log.yardLog?.branch ?? context.branch}`, from ? `Cut from ${from}` : null],
    h('span', { class: 'path-part' }, icon('document'), h('span', {}, base(context.place?.repository ?? context.tree))),
    step(),
    h('span', { class: 'path-part path-code' }, icon('assembly'), h('span', {}, assembly.label ?? assembly.short)),
    step(),
  );
}

/**
 * When the Assembly started, its first cycle's start or else the opening of its Yard Log, and
 * beside it when it shipped, once it has.
 * @param {any} log
 * @param {any} assembly
 */
function times(log, assembly) {
  const started = assembly.cycles?.[0]?.started ?? log.yardLog?.opened;
  const shipped = assembly.merged?.mergedAt ?? assembly.merged?.act?.at;
  return h(
    'p',
    { class: 'assembly-times' },
    started
      ? telling(
          'assembly-start',
          [['Started by ', actor(started.by)]],
          icon('start'),
          h('span', { class: 'sr-only' }, 'Started '),
          h('time', { datetime: started.at }, dated(started.at)),
        )
      : null,
    assembly.state === 'shipped'
      ? h(
          'span',
          { class: 'assembly-ship', title: 'Shipped' },
          icon('shipped'),
          h('span', { class: shipped ? 'sr-only' : null }, 'Shipped '),
          shipped ? h('time', { datetime: shipped }, dated(shipped, started?.at)) : null,
        )
      : null,
  );
}

/**
 * Whether the pull request of a dropped Assembly was closed: its last recorded state.
 * @param {any} assembly
 */
function pullClosed(assembly) {
  const last = (assembly.pulls ?? []).at(-1);
  if (!last) return 'It had no pull request.';
  return last.state === 'closed' ? 'Its pull request was closed.' : 'Its pull request is still open.';
}

/**
 * What ended the Assembly before it shipped, or holds it, where something does: its drop or its pause.
 * @param {any} assembly
 */
function endings(assembly) {
  if (assembly.dropped) {
    const { act, reason } = assembly.dropped;
    return h(
      'p',
      { class: 'assembly-ending is-dropped' },
      'Dropped by ',
      actor(act.by),
      ', ',
      h('time', { datetime: act.at }, when(act.at)),
      ': ',
      h('q', {}, reason),
      ` ${pullClosed(assembly)}`,
    );
  }
  if (assembly.state === 'shipped') return null;
  const pause = (assembly.pauses ?? []).find((/** @type {any} */ each) => !each.resumed);
  if (!pause && assembly.interrupted) {
    return h('p', { class: 'assembly-ending is-paused' }, 'Paused by an interruption since ', h('time', { datetime: assembly.interrupted }, when(assembly.interrupted)));
  }
  if (!pause) return null;
  const by = pause.cause === 'interruption' ? 'an interruption' : actor(pause.paused.act.by);
  const since = pause.since ?? pause.paused.act.at;
  return h(
    'p',
    { class: 'assembly-ending is-paused' },
    'Paused by ',
    by,
    ' since ',
    h('time', { datetime: since }, when(since)),
    pause.reason ? [': ', h('q', {}, pause.reason)] : null,
  );
}

/**
 * The head of the Assembly `assembly`, whose Yard Log is `log`.
 * @param {any} log
 * @param {any} assembly
 * @param {import('../activity/log.js').LogContext} context
 */
export function assemblyHead(log, assembly, context) {
  return [
    h(
      'div',
      { class: 'head-text assembly-head', parts: true },
      h('p', { class: 'assembly-kicker' }, path(log, assembly, context)),
      h('h1', { id: 'log-title' }, assembly.name),
      times(log, assembly),
      endings(assembly),
      assemblyControls(log, assembly, context),
    ),
    ...headTools(log, context),
  ];
}
