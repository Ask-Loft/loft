// The size a spec diff measures, as a read gives it: in its Impact, the size its Features,
// Requirements and criteria measure with those numbers, beside the size the intent holds, and for a
// main Assembly each part's measure, each sub-assembly's by its number and name beside the size the
// split gives it and the main's own last; and in its card's header, what a flagged spec diff calls
// for, a split or a change of the split. A spec diff a read does not measure, a sub-assembly's,
// shows neither.

import { h } from '../../dom.js';
import { count } from '../../format.js';
import { icon } from '../../drawing/icons.js';

/**
 * @typedef {{ size: string, features: number, requirements: number, criteria: number }} Figures
 * @typedef {{ subAssembly?: number, name?: string, main?: boolean }} Whose
 * @typedef {Whose & Partial<Figures> & { splitSize?: string, dropped?: boolean }} Part
 * @typedef {Figures & { intentSize?: string, parts?: Part[] }} Measure
 * @typedef {{ calls: 'split', size: string } | { calls: 'change of split', parts: (Whose & { size: string })[] }} Flag
 */

/** The size a measure gives, in words. @param {string} size */
const measures = (size) => h('span', { class: 'measure-size' }, 'Measures ', h('strong', {}, size));

/**
 * The Features, Requirements and criteria `figures` counts, each in words; its criteria none where
 * it holds none, as the reach an earlier `loft` recorded does not.
 * @param {{ features: number, requirements: number, criteria?: number }} figures
 * @returns {[string, string, string | null]}
 */
export function specWords({ features, requirements, criteria }) {
  return [count(features, 'Feature'), count(requirements, 'Requirement'), criteria === undefined ? null : count(criteria, 'criterion', 'criteria')];
}

/** The numbers a measure came from, in words. @param {Partial<Figures>} figures */
function from({ features = 0, requirements = 0, criteria = 0 }) {
  const [first, second, last] = specWords({ features, requirements, criteria });
  return h('span', { class: 'measure-from' }, `from ${first}, ${second} and ${last}`);
}

/** The size another holds, beside a measure, in `words`; none where it holds none. @param {string} words @param {string | undefined} size */
const beside = (words, size) => (size ? h('span', { class: 'measure-beside' }, `${words} ${size}`) : null);

/** A part of a main Assembly's spec diff: whose it is, and its measure, or that it was dropped. @param {Part} part */
function partRow(part) {
  const whose = part.main
    ? [h('span', { class: 'sub-name' }, "The main's own part")]
    : [h('span', { class: 'sub-number' }, `${part.subAssembly}.`), part.name ? h('span', { class: 'sub-name' }, part.name) : null];
  const measured = part.dropped ? [h('span', { class: 'measure-beside' }, 'Dropped, so not measured')] : [measures(part.size ?? ''), from(part), beside('The split gives', part.splitSize)];
  return h('li', { class: ['measure-part', part.dropped && 'is-dropped', part.main && 'is-main'] }, whose, measured);
}

/**
 * The measure of a spec diff in its Impact, the parts of a main Assembly's beneath it; none where a
 * read gives none.
 * @param {Measure | undefined} measure
 */
export function measureSection(measure) {
  if (!measure) return null;
  return h(
    'section',
    { class: 'impact-measure' },
    h('p', { class: 'measure-whole' }, measures(measure.size), from(measure), beside('The intent holds', measure.intentSize)),
    measure.parts?.length ? h('ol', { class: 'measure-parts' }, measure.parts.map(partRow)) : null,
  );
}

/** A part a flag names, by whose it is, with the size it measures. @param {Whose & { size: string }} part */
function flaggedPart({ subAssembly, name, main, size }) {
  if (main) return `the main's own part measures ${size}`;
  return `${name ? `${subAssembly}. ${name}` : `sub-assembly ${subAssembly}`} measures ${size}`;
}

/**
 * What the flag of a spec diff calls for, for its card's header; none where it is not flagged.
 * @param {Flag | undefined} flag
 */
export function flagLine(flag) {
  if (!flag) return null;
  const words = flag.calls === 'split' ? `Measures ${flag.size}, which calls for a split` : `Its split calls for a change: ${flag.parts.map(flaggedPart).join(', ')}`;
  return h('span', { class: 'document-flag' }, icon('size'), words);
}
