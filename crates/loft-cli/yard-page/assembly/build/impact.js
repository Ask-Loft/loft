// The impact of a spec diff, as `loft` computed it when the view was recorded: first the size it
// measures, where a read measures it; how far it reaches and how much it adds, in numbers and as a
// strip of each Product it touches; what it touches of what is approved already; and beside that
// the Components, the decisions and the tests it concerns. A report recorded before `loft`
// computed it shows only its measure and what the diff touches.

import { h } from '../../dom.js';
import { count } from '../../format.js';
import { segmentBar, segmentKey } from './bar.js';
import { measureSection } from './measure.js';
import { opened, opener } from './opening.js';
import { touchedList } from './touched.js';

/**
 * @typedef {import('./groups.js').Node} Node
 * @typedef {{ held: number, added: number, changed: number, removed: number }} Criteria
 * @typedef {{ key: string, label: string | null, name: string }} Named
 * @typedef {Named & { change: string | null, touched: boolean, criteria: Criteria }} Feature
 * @typedef {Named & { held: number, criteria: number, features?: Feature[] }} Product
 * @typedef {{
 *   base: { features: number, requirements: number, criteria: number },
 *   products: Product[],
 *   components: (Named & { change: string | null, touched: Named[], others: Named[] })[],
 *   decisions: (Named & { on: (Named & { kind: string, change: string | null })[] })[],
 *   tests: (Named & { tests: { file: string, name: string }[] })[],
 * }} Impact
 */

/** What a change does to a Feature, in the order the strip's key gives it, with its words. @type {[string, string][]} */
const STANDINGS = [
  ['changed', 'with changes'],
  ['grown', 'with new criteria only'],
  ['added', 'new'],
  ['removed', 'removed'],
  ['left', 'not touched'],
];

/** What the change does to `feature`. @param {Feature} feature */
function standingOf({ change, touched, criteria }) {
  if (change === 'added' || change === 'removed') return change;
  if (!touched) return 'left';
  return criteria.added && !criteria.changed && !criteria.removed && !change ? 'grown' : 'changed';
}

/** A share of `all` in percent, with a decimal only below one. @param {number} part @param {number} all */
function percent(part, all) {
  const share = all ? (100 * part) / all : 0;
  return `${share && share < 1 ? share.toFixed(1) : Math.round(share)}%`;
}

/** The sum of one number of the criteria of `features`. @param {Feature[]} features @param {keyof Criteria} of */
const sum = (features, of) => features.reduce((all, { criteria }) => all + criteria[of], 0);

/** What becomes of a Feature's criteria, in words. @param {Criteria} criteria */
export function criteriaWords({ held, added, changed, removed }) {
  const parts = [changed && `${changed} changed`, removed && `${removed} removed`, added && `${added} new`].filter(Boolean);
  return [count(held, 'criterion', 'criteria'), parts.join(', ')].filter(Boolean).join(': ');
}

/**
 * The criteria of a Feature as a bar: those left as they are, changed, removed and new, as long as
 * their number beside `most`, the largest Feature's.
 * @param {Criteria} criteria
 * @param {number} most
 */
export function criteriaBar(criteria, most) {
  const { held, added, changed, removed } = criteria;
  const bar = segmentBar(
    [
      { kind: 'left', amount: held - changed - removed },
      { kind: 'changed', amount: changed },
      { kind: 'removed', amount: removed },
      { kind: 'added', amount: added },
    ],
    criteriaWords(criteria),
  );
  if (bar) bar.style.width = `${(100 * (held + added)) / most}%`;
  return h('span', { class: 'impact-bar' }, bar);
}

/** A number with what it counts and, beneath, what to hold it against. @param {string} value @param {string} words @param {string} against */
const figure = (value, words, against) => h('li', {}, h('strong', {}, value), ' ', words, h('span', { class: 'impact-against' }, against));

/** How far the change reaches, how much approved text it alters and how much it adds. @param {Impact} impact */
function figures({ base, products }) {
  const features = products.flatMap((product) => product.features ?? []);
  const touched = (/** @type {Feature[]} */ of) => of.filter((feature) => feature.touched && feature.change !== 'added').length;
  const [added, altered] = [sum(features, 'added'), sum(features, 'changed') + sum(features, 'removed')];
  const reached = products.filter((product) => product.features && product.held);
  return h(
    'ul',
    { class: 'impact-figures' },
    figure(`${touched(features)} of ${base.features}`, 'approved Features touched', reached.map((product) => `${touched(product.features ?? [])} of ${product.held} in ${product.name}`).join(', ')),
    figure(`${altered} of ${base.criteria}`, 'approved criteria changed or removed', percent(altered, base.criteria)),
    figure(String(added), 'new criteria', base.criteria ? `${percent(added, base.criteria)} more` : ''),
  );
}

/**
 * A Product as a strip of its Features, each as wide as the number of its criteria and drawn by what
 * the change does to it, which its title tells.
 * @param {Product} product
 */
function strip({ name, features = [] }) {
  const of = (/** @type {string} */ standing) => features.filter((feature) => standingOf(feature) === standing).length;
  const key = STANDINGS.filter(([kind]) => of(kind)).map(([kind, words]) => ({ kind, words: `${of(kind)} ${words}` }));
  const parts = features.map((feature) => ({
    kind: standingOf(feature),
    amount: Math.max(1, feature.criteria.held + feature.criteria.added),
    title: `${[feature.label, feature.name].filter(Boolean).join(' ')}. ${criteriaWords(feature.criteria)}`,
  }));
  const words = `The Features of ${name}: ${key.map((each) => each.words).join(', ')}`;
  return h('div', { class: 'impact-strip' }, h('h4', {}, name, h('span', { class: 'node-path' }, 'Each part is a Feature, as wide as its criteria')), segmentBar(parts, words), segmentKey(key));
}

/** A part of the impact under its title, with its number; none where it holds nothing. @param {string} title @param {any[]} rows @param {any} [aside] */
function section(title, rows, aside = null) {
  return rows.length ? h('section', { class: 'touched-group' }, h('h4', {}, h('span', {}, title, aside ? h('span', { class: 'node-path' }, aside) : null)), h('ul', { class: 'node-list' }, rows)) : null;
}

/**
 * The impact of the spec diff that touches `radius`, with what `loft` computed of it, `impact`, where
 * its report holds it, and the size it measures, `measure`, where a read gives one. `name` names a
 * node, and `path` is where its folds are kept.
 * @param {any} radius
 * @param {Impact | undefined} impact
 * @param {{ nodes: Map<string, Node>, name: (node: any, mark?: HTMLElement | null) => any, detail: (node: Node) => any, toggle: (node: Node) => any, path: string | null, measure?: import('./measure.js').Measure }} context
 */
export function impactPanel(radius, impact, { path, measure, ...context }) {
  const { name } = context;
  const head = h('header', {}, h('h3', {}, 'Impact'));
  const panel = (/** @type {any[]} */ ...parts) => h('section', { class: 'card-panel touched' }, head, measureSection(measure), ...parts);
  // A report of no change reaches nothing, and says so alone.
  if (!impact?.products.some((product) => product.features) && !impact?.components.length) return panel(touchedList(radius, [], context));
  const features = impact.products.flatMap((product) => product.features ?? []);
  const most = Math.max(...features.map(({ criteria }) => criteria.held + criteria.added), 1);
  const beside = (/** @type {Feature} */ { criteria }) => [h('span', { class: 'criteria-count' }, criteriaWords(criteria)), criteriaBar(criteria, most)];
  const approved = features.filter((feature) => feature.touched && feature.change !== 'added');
  const left = impact.products.filter((product) => !product.features);
  /**
   * A node with what its control `words` opens beneath it, kept under `group`.
   * @param {any} node
   * @param {string} group
   * @param {string} words
   * @param {any} content
   */
  const row = (node, group, words, content) => {
    const place = { id: `${group}-${node.key}`, path: path ? `${path}/${group}/${node.key}` : null };
    return h('li', { dataset: { key: node.key } }, h('span', {}, name({ ...node, change: null }), opener(place, { title: words, worded: true })), opened(place, 'impact-opened', content));
  };
  const named = (/** @type {any[]} */ nodes) => h('ul', { class: 'node-list' }, nodes.map((node) => h('li', {}, name({ ...node, change: null }))));
  const tests = impact.tests.flatMap((node) => node.tests);
  const distinct = new Set(tests.map(({ file, name }) => `${file}\n${name}`)).size;
  const untested = features.length ? (radius.changed ?? []).filter((/** @type {Node} */ { key, kind }) => kind === 'criterion' && !impact.tests.some((node) => node.key === key)) : [];
  return panel(
    figures(impact),
    impact.products.filter((product) => product.features).map(strip),
    left.length ? h('p', { class: 'change-note' }, `Not touched: ${left.map((product) => product.name).join(', ')}.`) : null,
    touchedList(radius, approved.map((feature) => ({ node: { kind: 'feature', ...feature }, beside: beside(feature) })), context),
    section(
      'Components shared with other Features',
      impact.components.filter(({ others }) => others.length).map((each) => row({ kind: 'component', ...each }, 'relies', count(each.others.length, 'other Feature'), named(each.others.map((feature) => ({ kind: 'feature', ...feature }))))),
    ),
    section(
      'Decisions to keep to',
      impact.decisions.map((each) => row({ kind: 'decision', ...each }, 'decided', `on ${each.on.map((node) => node.label ?? node.name).join(', ')}`, named(each.on))),
    ),
    section(
      'Tests to check',
      [
        ...impact.tests.map((node) =>
          row(
            { kind: 'criterion', ...node },
            'tests',
            count(node.tests.length, 'test'),
            h('ul', { class: 'impact-tests' }, node.tests.map((test) => h('li', {}, test.name, ' ', h('code', {}, test.file)))),
          ),
        ),
        ...untested.map((/** @type {Node} */ node) => h('li', { dataset: { key: node.key } }, name({ ...node, change: null }), h('p', { class: 'change-note' }, 'No test is linked to it.'))),
      ],
      tests.length ? `${count(distinct, 'test')} in ${count(new Set(tests.map(({ file }) => file)).size, 'file')}` : null,
    ),
  );
}
