// A main Assembly's sub-assemblies, in its view between its spec diff and the record of the station
// picked: each sub-assembly of its split, in order, by its number and the name the split gives it.
// One not yet started reads as not started. A started one leads to its own view and reads where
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
 *   merged?: { commit: string }, dropped?: { reason?: string } }} Sub
 */

/**
 * Where the sub-assembly `sub` stands, by a word for its mark and in words, with its station while
 * it is under way.
 * @param {Sub} sub
 * @returns {[string, any]}
 */
function standing(sub) {
  if (sub.dropped) return ['dropped', ['dropped', sub.dropped.reason ? [': ', h('q', {}, sub.dropped.reason)] : null]];
  if (sub.merged) return ['shipped', ['shipped, merged as ', h('code', {}, String(sub.merged.commit).slice(0, 10))]];
  if (!sub.key) return ['not-started', 'not started'];
  if (!sub.found || !sub.state) return ['not-found', `not found here: ${sub.why ?? 'no worktree on its branch holds its Yard Log'}`];
  const underWay = sub.state !== 'shipped' && sub.state !== 'dropped';
  const station = underWay && sub.stationTitle ? h('span', { class: 'item-station' }, sub.stationTitle) : null;
  return [sub.state.replaceAll(' ', '-'), [stateWords({ state: sub.state, pausedBy: sub.pausedBy }), station ? [' at ', station] : null]];
}

/**
 * The row of the sub-assembly `sub`: its number and name, which leads to it once it has started,
 * where it stands, its pull request and how far its branch is behind its base.
 * @param {Sub} sub
 */
function subItem(sub) {
  const [mark, words] = standing(sub);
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
  return h(
    'section',
    { class: 'sub-assemblies', 'aria-labelledby': 'sub-assemblies-title', parts: true },
    h('h2', { class: 'sub-assemblies-title', id: 'sub-assemblies-title' }, 'Sub-assemblies'),
    h('ol', { class: 'sub-assembly-list', parts: true }, subs.map(subItem)),
  );
}
