// The head of an Assembly's view: where it lies, the tree it belongs to and the branch it was cut
// from; its name, with its label once it has one or else the short form of its key; who started it
// and when; every model its agents ran on; once shipped, dropped or paused, when and why; and the
// controls that pause, resume or send it back. The controls and the tabs of the views follow it,
// as on a plain Yard Log.

import { h } from '../dom.js';
import { base, when } from '../format.js';
import { actor } from '../agents.js';
import { modelsOf } from './assembly.js';
import { headTools } from '../activity/log.js';
import { assemblyControls } from './controls.js';

/**
 * Who started the Assembly and when: its first cycle's start, else the opening of its Yard Log.
 * @param {any} log
 * @param {any} assembly
 */
function startedLine(log, assembly) {
  const started = assembly.cycles?.[0]?.started ?? log.yardLog?.opened;
  if (!started) return null;
  return h('span', { class: 'started' }, 'Started by ', actor(started.by), ', ', h('time', { datetime: started.at }, when(started.at)));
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
 * What ended or holds the Assembly, where something does: its ship, its drop or its pause.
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
  if (assembly.state === 'shipped') {
    const at = assembly.merged?.mergedAt ?? assembly.merged?.act?.at;
    return h('p', { class: 'assembly-ending is-shipped' }, 'Shipped', at ? [', ', h('time', { datetime: at }, when(at))] : null);
  }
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
  const where = context.place;
  const models = modelsOf(log);
  return [
    h(
      'div',
      { class: 'head-text assembly-head', parts: true },
      h(
        'p',
        { class: 'kicker' },
        h('span', { class: 'repository', title: where?.repository ?? context.tree }, base(where?.repository ?? context.tree)),
        h('span', { class: 'tree', title: context.tree }, base(context.tree)),
        h('span', { class: 'branch' }, log.yardLog?.branch ?? context.branch),
        log.yardLog?.base ? h('span', { class: 'base' }, `from ${log.yardLog.base}`) : null,
      ),
      h('h1', { id: 'log-title' }, assembly.label ? h('span', { class: 'label' }, assembly.label) : null, assembly.name),
      h(
        'p',
        { class: 'summary' },
        assembly.label ? null : h('span', { class: 'short-key', title: assembly.key }, assembly.short),
        startedLine(log, assembly),
        models.length ? h('span', { class: 'models' }, `Ran on ${models.join(', ')}`) : null,
      ),
      endings(assembly),
      assemblyControls(log, assembly, context),
    ),
    ...headTools(log, context),
  ];
}
