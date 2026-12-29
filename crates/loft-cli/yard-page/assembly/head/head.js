// The head of an Assembly's view: the path of its repository and its label, or the short form of
// its key until it has one, and for a sub-assembly the link to its main; its name; and when it
// started and shipped, its size, how far its branch is behind its base and the figures of the
// whole Assembly, each after an icon of its own. Pointing at the path, or giving it the focus,
// shows the tree, the branch and the branch it was cut from, and the start who started it.
// Beneath them stand, once dropped or paused, when and why, and the controls that pause, resume or
// send it back. The controls and the tabs of the views follow it, as on a plain Yard Log.

import { h } from '../../dom.js';
import { base, dated, when } from '../../format.js';
import { actor } from '../../agents.js';
import { icon } from '../../drawing/icons.js';
import { headTools } from '../../activity/log.js';
import { format } from '../../route.js';
import { PAUSED_BY, mainName } from '../../shell/repositories.js';
import { assemblyControls } from './controls.js';
import { figuresOf, startFigure, telling, totals, wholeOf } from './figures.js';
import { behindFigure, sizeFigure } from './measures.js';

/**
 * @typedef {import('../../activity/log.js').LogContext & { onCosts?: (cycle?: string) => void,
 *   main?: { key: string, name: string, label?: string } | null }} HeadContext
 * `main` is a sub-assembly's main as the list of Yard Logs names it.
 */

/**
 * The path that leads to the Assembly's name: its repository, then its label or short key.
 * @param {any} log
 * @param {any} assembly
 * @param {import('../../activity/log.js').LogContext} context
 */
function path(log, assembly, context) {
  const step = () => h('span', { class: 'path-step', 'aria-hidden': 'true' }, '/');
  const from = log.yardLog?.base;
  return telling(
    'assembly-path',
    [`Tree ${base(context.tree)}`, `Branch ${log.yardLog?.branch ?? context.branch}`, from ? `Cut from ${from}` : null],
    [
      h('span', { class: 'path-part' }, icon('document'), h('span', {}, base(context.place?.repository ?? context.tree))),
      step(),
      h('span', { class: 'path-part path-code' }, icon('assembly'), h('span', {}, assembly.label ?? assembly.short)),
      step(),
    ],
  );
}

/**
 * The link of a sub-assembly, whose Yard Log is `log`, to its main Assembly, named as the list
 * names it; none for any other Assembly.
 * @param {any} log
 * @param {HeadContext} context
 */
function mainLink(log, context) {
  const parent = log.yardLog?.parent;
  if (!parent?.task) return null;
  const main = context.main?.key === parent.key ? context.main : null;
  return h(
    'a',
    { class: 'assembly-main', href: format({ assembly: parent.key }) },
    icon('assembly'),
    h('span', {}, 'Sub-assembly of ', h('strong', {}, main ? mainName(main) : 'its main Assembly')),
  );
}

/**
 * When the Assembly started, its first cycle's start or else the opening of its Yard Log, and
 * beside it when it shipped, once it has, its size and how far its branch is behind its base, and
 * the figures of the whole Assembly, whose tokens, a main's those of its whole intent, open its
 * costs.
 * @param {any} log
 * @param {any} assembly
 * @param {HeadContext} context
 */
function times(log, assembly, context) {
  const started = assembly.cycles?.[0]?.started ?? log.yardLog?.opened;
  const shipped = assembly.shippedAt;
  return h(
    'p',
    { class: 'assembly-times figures', parts: true },
    started ? startFigure('assembly', started, dated(started.at)) : null,
    assembly.state === 'shipped'
      ? h(
          'span',
          { class: 'assembly-ship', title: 'Shipped' },
          icon('shipped'),
          h('span', { class: shipped ? 'sr-only' : null }, 'Shipped '),
          shipped ? h('time', { datetime: shipped }, dated(shipped, started?.at)) : null,
        )
      : null,
    sizeFigure(log, assembly),
    behindFigure(assembly),
    figuresOf('assembly', totals(assembly.cycles ?? []), wholeOf(log), () => context.onCosts?.()),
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
      ' ',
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
  // The person who paused it is named; anything else that paused it, as the list says it.
  const by = pause.cause !== 'person' && PAUSED_BY[pause.cause] ? PAUSED_BY[pause.cause] : actor(pause.paused.act.by);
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
 * @param {HeadContext} context
 */
export function assemblyHead(log, assembly, context) {
  return [
    h(
      'div',
      { class: 'head-text assembly-head', parts: true },
      h('p', { class: 'assembly-kicker' }, path(log, assembly, context), mainLink(log, context)),
      h('h1', { id: 'log-title' }, assembly.name),
      times(log, assembly, context),
      endings(assembly),
      assemblyControls(log, assembly, context),
    ),
    ...headTools(log, context),
  ];
}
