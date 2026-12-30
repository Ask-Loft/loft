// A main Assembly's sub-assemblies, in its view between its spec diff and the record of the station
// picked: each sub-assembly of its split, in order, by its number and the name the split gives it.
// One not yet started reads as not started; once the person approved the main's plan, as ready to
// start, as waiting for the sub-assemblies it waits on to merge, naming them, or as blocked by one
// it waits on that was dropped, naming it and saying that the person drops it or has it started.
// A started one leads to its own view and reads where
// it stands as the list of Yard Logs reads an Assembly, its pull request by its number, linked to
// its address, and its state, and how many commits its branch is behind its base as git last
// fetched it where there are any; a shipped one reads as shipped with its merge commit, one the
// main dropped as dropped with its reason, and one no worktree here holds says so.

import { h } from '../dom.js';
import { count } from '../format.js';
import { format } from '../route.js';
import { stateWords } from '../shell/repositories.js';
import { pullLink } from './ship.js';

/**
 * A sub-assembly of the split as the page server gives it.
 * @typedef {{ number: number, name: string, key?: string, branch?: string, found?: boolean,
 *   why?: string, state?: string, stationTitle?: string, pausedBy?: string,
 *   pull?: { number: number, state: string, url: string }, behind?: number,
 *   merged?: { commit: string }, dropped?: { reason?: string },
 *   start?: { state: string, on?: number[], says?: string } }} Sub
 */

/**
 * Where the sub-assembly `sub`, not yet started, stands to start, by a word for its mark and in
 * words, naming by `named` the sub-assemblies it waits on.
 * @param {Sub} sub
 * @param {(numbers: number[]) => string} named
 * @returns {[string, any]}
 */
function toStart(sub, named) {
  const on = sub.start?.on ?? [];
  switch (sub.start?.state) {
    case 'ready':
      return ['ready', 'ready to start'];
    case 'waiting':
      return ['waiting', `waits for ${named(on)} to merge`];
    case 'blocked':
      return ['blocked', `blocked: it waits on ${named(on)}, dropped; drop it or have it started`];
    default:
      return ['not-started', 'not started'];
  }
}

/**
 * Where the sub-assembly `sub` stands, by a word for its mark and in words, with its station while
 * it is under way, naming by `named` the sub-assemblies one not yet started waits on.
 * @param {Sub} sub
 * @param {(numbers: number[]) => string} named
 * @returns {[string, any]}
 */
function standing(sub, named) {
  if (sub.dropped) return ['dropped', ['dropped', sub.dropped.reason ? [': ', h('q', {}, sub.dropped.reason)] : null]];
  if (sub.merged) return ['shipped', ['shipped, merged as ', h('code', {}, String(sub.merged.commit).slice(0, 10))]];
  if (!sub.key) return toStart(sub, named);
  if (!sub.found || !sub.state) return ['not-found', `not found here: ${sub.why ?? 'no worktree on its branch holds its Yard Log'}`];
  const underWay = sub.state !== 'shipped' && sub.state !== 'dropped';
  const station = underWay && sub.stationTitle ? h('span', { class: 'item-station' }, sub.stationTitle) : null;
  return [sub.state.replaceAll(' ', '-'), [stateWords({ state: sub.state, pausedBy: sub.pausedBy }), station ? [' at ', station] : null]];
}

/**
 * The row of the sub-assembly `sub`: its number and name, which leads to it once it has started,
 * where it stands, its pull request and how far its branch is behind its base.
 * @param {Sub} sub
 * @param {(numbers: number[]) => string} named
 */
function subItem(sub, named) {
  const [mark, words] = standing(sub, named);
  const name = sub.key ? h('a', { class: 'sub-name', href: format({ assembly: sub.key }) }, sub.name) : h('span', { class: 'sub-name' }, sub.name);
  return h(
    'li',
    { class: ['sub-assembly', `state--${mark}`], dataset: { number: sub.number } },
    h('span', { class: 'sub-number' }, `${sub.number}.`),
    name,
    h('span', { class: 'standing' }, words),
    sub.pull ? h('span', { class: 'sub-pull' }, 'Pull request ', pullLink(sub.pull), ` ${sub.pull.state}`) : null,
    sub.behind ? h('span', { class: 'sub-behind' }, `${count(sub.behind, 'commit')} behind its base`) : null,
  );
}

/**
 * The sub-assemblies of the main Assembly `assembly`, where its split holds any.
 * @param {any} assembly
 */
export function subAssembliesPanel(assembly) {
  /** @type {Sub[]} */
  const subs = assembly.subAssemblies ?? [];
  if (!subs.length) return null;
  /** @param {number[]} numbers */
  const named = (numbers) =>
    numbers.map((number) => `${number}. ${subs.find((sub) => sub.number === number)?.name ?? 'a sub-assembly'}`).join(' and ');
  return h(
    'section',
    { class: 'sub-assemblies', 'aria-labelledby': 'sub-assemblies-title', parts: true },
    h('h2', { class: 'sub-assemblies-title', id: 'sub-assemblies-title' }, 'Sub-assemblies'),
    h('ol', { class: 'sub-assembly-list', parts: true }, subs.map((sub) => subItem(sub, named))),
  );
}
