// The measures of an Assembly in its head: its size, as its intent holds it, and the number of
// commits its branch is behind its base as git last fetched it, only where there are any, marked
// where the move of the base touches the Assembly. Each gives more while the person points at it
// or it has the focus: the size where it came from and the reach the agent estimated, the number
// the base and, where it touches, each file and spec node the move touches.

import { h } from '../../dom.js';
import { count } from '../../format.js';
import { icon } from '../../drawing/icons.js';
import { KIND_NAMES } from '../../diagrams/spec-graph.js';
import { gatedBlock } from '../records.js';
import { telling } from './figures.js';

/** Where a size came from, in words. @type {Record<string, string>} */
const SOURCES = {
  history: 'Sized by what earlier Assemblies of the repository took',
  reach: 'Sized by its reach alone',
  split: "Sized by its main Assembly's split",
};

/**
 * The size the intent of the Assembly `assembly`, whose Yard Log is `log`, holds: in the version
 * the person agreed, else in its latest; none where it holds none.
 * @param {any} log
 * @param {any} assembly
 * @returns {{ size: string, source: string, reach?: Record<string, number> } | null}
 */
function sizing(log, assembly) {
  const block = gatedBlock(log, 'intent-agreed');
  const agreed = (block?.versions ?? []).find((/** @type {any} */ version) => version.key === assembly.intent?.version);
  return (agreed ?? block?.version)?.body?.size ?? null;
}

/**
 * The reach the agent estimated, in words: its criteria only where it holds them, as the reach an
 * earlier `loft` recorded does not.
 * @param {Record<string, number>} reach
 */
function reachWords(reach) {
  const criteria = reach.criteria === undefined ? null : count(reach.criteria, 'criterion', 'criteria');
  const parts = [count(reach.features, 'Feature'), count(reach.requirements, 'Requirement'), criteria, `${count(reach.parts, 'part')} of the code`, count(reach.tasks, 'task')];
  return `Reach estimated: ${parts.filter(Boolean).join(', ')}`;
}

/**
 * The size of the Assembly `assembly`, whose Yard Log is `log`, where its intent holds one.
 * @param {any} log
 * @param {any} assembly
 */
export function sizeFigure(log, assembly) {
  const sized = sizing(log, assembly);
  if (!sized) return null;
  const lines = [`Size ${sized.size}`, SOURCES[sized.source] ?? null, sized.reach ? reachWords(sized.reach) : null];
  return telling('assembly-size', lines, [icon('size'), h('span', { class: 'sr-only' }, 'Size '), h('span', { class: 'figure' }, sized.size)]);
}

/**
 * A base by the name a person gives it: its branch, without `refs/heads/` or `refs/remotes/`.
 * @param {string} reference
 */
function branchOf(reference) {
  return String(reference ?? '').replace(/^refs\/(heads|remotes)\//, '');
}

/**
 * Each file and spec node the move of the base touches, in words.
 * @param {any} behind
 */
function touchedLines(behind) {
  const files = (behind.files ?? []).filter((/** @type {any} */ file) => file.touches).map((/** @type {any} */ file) => `File ${file.path}`);
  const nodes = (behind.nodes ?? [])
    .filter((/** @type {any} */ node) => node.touches)
    .map((/** @type {any} */ node) => `${KIND_NAMES[/** @type {keyof typeof KIND_NAMES} */ (node.kind)] ?? node.kind} ${node.name}`);
  return ['The move touches this Assembly:', ...files, ...nodes];
}

/**
 * The number of commits the branch of the Assembly `assembly` is behind its base, where it is
 * more than zero: marked, where the move touches the Assembly, as touching it.
 * @param {any} assembly
 */
export function behindFigure(assembly) {
  const behind = assembly.behind;
  const commits = behind?.commits?.length ?? 0;
  if (!commits) return null;
  const touching = Boolean(behind.touches);
  const lines = [`Behind ${branchOf(behind.base)} by ${count(commits, 'commit')}`, ...(touching ? touchedLines(behind) : [])];
  const figure = telling('assembly-behind', lines, [
    icon('behind'),
    h('span', { class: 'sr-only' }, 'Behind its base by '),
    h('span', { class: 'figure' }, String(commits)),
    h('span', { class: 'sr-only' }, ` ${commits === 1 ? 'commit' : 'commits'}`),
    touching ? h('span', { class: 'touch-mark' }, icon('affects'), h('span', { class: 'sr-only' }, ', touching this Assembly')) : null,
  ]);
  if (touching) figure.classList.add('is-touching');
  return figure;
}
