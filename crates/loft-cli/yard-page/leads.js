// Where the controls of the Yard Log shown lead: a stage, a block, a station, a cycle, a spec node,
// a task or the costs, each an address of the page. A change leaves in place each part of the page
// it does not alter, with the controls drawn in it before, so each control reads the address and
// the Yard Log when the person uses it, and not when it was drawn.

import * as prefs from './prefs.js';
import { format, parse } from './route.js';
import { blocksByKey } from './activity/yard-log.js';
import { assemblyOf } from './assembly/assembly.js';
import { foldDocuments } from './assembly/documents.js';
import { placeOfBlock } from './assembly/record.js';

/**
 * @typedef {import('./route.js').Route} Route
 * @typedef {{ station?: string, cycle?: string }} Place
 */

/**
 * The id of the stage `id` names, itself or the stage that holds the block `id`.
 * @param {any} log
 * @param {string} id
 * @returns {string | undefined}
 */
function stageOf(log, id) {
  return (log?.stages ?? []).find((/** @type {any} */ stage) => stage.id === id || (stage.blocks ?? []).some((/** @type {any} */ block) => block.id === id))?.id;
}

/**
 * The block `id` names, where it is a block and not a stage.
 * @param {any} log
 * @param {string} id
 */
function blockOf(log, id) {
  return (log?.stages ?? []).some((/** @type {any} */ stage) => stage.id === id) ? undefined : id;
}

/**
 * The controls of the Yard Log `shown` of the page: `log` gives the Yard Log as the page holds it
 * now, `draw` draws the page from it, and `again` draws it and brings the place its address names
 * into view once more.
 * @param {{ log: () => any, shown: { tree: string, branch: string }, draw: () => void, again: () => void }} page
 */
export function leadsOf({ log, shown, draw, again }) {
  /**
   * Takes the page to `more`, from the station and the cycle it shows; an Assembly keeps its own
   * address, whichever address opened it. Gives whether the address changed, which draws the page.
   * @param {Route} more
   */
  const go = (more) => {
    const { station, cycle } = parse(location.hash) ?? {};
    const assembly = assemblyOf(log());
    const before = location.hash;
    location.hash = format(assembly ? { assembly: assembly.key, station, cycle, ...more } : { ...shown, ...more });
    return location.hash !== before;
  };
  /**
   * Leads to a place in the timeline, which the page comes to again where its address is the one
   * already shown, as when the person scrolled away from it.
   * @param {Route} more
   */
  const follow = (more) => {
    prefs.set('view', 'timeline');
    if (!go(more)) again();
  };
  /**
   * The stage and the block `id` names, for an address.
   * @param {string} id
   */
  const held = (id) => ({ stage: stageOf(log(), id), block: blockOf(log(), id) });
  /** Leads to the block `key` at its station and cycle. @param {string} key */
  const toBlock = (key) => {
    const id = blocksByKey(log()).get(key)?.id;
    if (id) follow({ cycle: undefined, ...placeOfBlock(log(), assemblyOf(log()), key), ...held(id) });
  };
  return {
    /**
     * A pick in an Assembly's chart names the station and the cycle it lies in as well, the cycle
     * shown before never carried to it.
     * @param {string} id
     * @param {Place} [at]
     */
    onPick: (id, at = {}) => {
      prefs.set('view', 'timeline');
      go({ cycle: undefined, ...at, ...held(id) });
    },
    /** @param {string} stage @param {string} [block] */
    onChoose: (stage, block) => void go({ stage, block }),
    /**
     * Each station picked folds the intent and the spec diff again. The pick of the station already
     * shown leaves the address as it is, so the page draws itself.
     * @param {string} station
     */
    onStation: (station) => {
      foldDocuments(log());
      if (!go({ station, cycle: undefined })) draw();
    },
    /** @param {string} cycle */
    onCycle: (cycle) => void go({ cycle }),
    /**
     * Tokens lead to the Assembly's costs: a cycle's opened at that cycle, the Assembly's at none.
     * @param {string} [cycle]
     */
    onCosts: (cycle) => {
      prefs.set('view', 'tokens');
      go({ cycle });
      draw();
    },
    /** A spec node leads to its row of the spec diff. @param {string} node */
    onNode: (node) => follow({ node }),
    /** A task leads to its row of Build's record. */
    onTask: toBlock,
    /** A decision replaced leads to the one that took its place. */
    onBlock: toBlock,
    /** What waits leads to the station where the record answers the block `key`. @param {string} key */
    toAnswer: (key) => {
      prefs.set('view', 'timeline');
      if (!go({ cycle: undefined, ...placeOfBlock(log(), assemblyOf(log()), key), stage: undefined, block: undefined })) draw();
    },
  };
}
