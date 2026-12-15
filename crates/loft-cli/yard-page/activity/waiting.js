// What waits on the person in the branch's Yard Log shown: every open submission, oldest first,
// together in a panel along the bottom of the page. It opens by itself when the person opens a
// Yard Log where something waits, at the first block that waits, which the page brings into view,
// and for a submission they have not seen in this visit, unless the record the page shows
// answers every block that waits in place; it stays closed once they close it until another is
// sent or they open the Yard Log again, opens again at their asking and closes by itself once
// nothing in it waits. An Assembly's record answers every block that waits, so on an Assembly the
// panel never opens by itself, and the person's asking leads to the station where the block
// waits and puts the focus on what answers it there.

import { drawAll } from '../diagrams/diagrams.js';
import { count } from '../format.js';
import * as modal from '../shell/modal.js';
import { rejectionStations } from '../answers/answers.js';
import { answerable, blocksByKey, openSubmissions, waitingBlocks } from './yard-log.js';
import { submissionPanel } from '../answers/answering.js';
import { begin } from '../answers/question-form.js';

const NAME = 'waiting';

/**
 * @typedef {import('./yard-log.js').Submission} Submission
 * @typedef {import('./yard-log.js').Block} Block
 * @typedef {import('../answers/answering.js').Where} Where
 * @typedef {{ submission: Submission, waiting: Block[],
 *   stations: Map<string, { id: string, title: string }[]> }} Waiting
 */

/** The submissions shown in this visit, for each Yard Log by its key. @type {Map<string, Set<string>>} */
const seen = new Map();
/**
 * The key of the Yard Log the panel last followed, or null after none: another key is the person
 * opening a Yard Log. It is the log's own key, not the address, since the page draws the Yard Log
 * it leaves once more while the next one loads.
 * @type {string | null}
 */
let followed = null;
/** What the panel shows now, and what it was last drawn from. */
const current = { /** @type {Waiting[]} */ items: [], /** @type {Where | null} */ where: null, drawn: '' };
/**
 * The block the person asked for that the page was showing elsewhere, by its key: once the page
 * is drawn at its station, the focus goes to what answers it there.
 * @type {string | null}
 */
let pending = null;

/**
 * The open submissions of `log` that the person can answer, each with the blocks that still wait
 * and, for an Assembly, the stations a rejection of each may send it to.
 * @param {any} log
 * @returns {Waiting[]}
 */
export function waitingIn(log) {
  if (!log || !answerable(log)) return [];
  const blocks = blocksByKey(log);
  return openSubmissions(log)
    .map((submission) => {
      const waiting = waitingBlocks(submission, blocks);
      const stations = new Map(waiting.map((block) => [block.key, rejectionStations(log, block)]));
      return { submission, waiting, stations };
    })
    .filter((item) => item.waiting.length);
}

/** @param {Waiting[]} items */
function signature(items) {
  return JSON.stringify(items.map((item) => [item.submission.key, item.waiting.map((block) => [block.key, block.version.number, block.versionCount])]));
}

/** The panel's title and the cards of what waits, docked. */
function shown() {
  const where = /** @type {Where} */ (current.where);
  // A panel asks for a refresh where what it shows changed in this browser alone, as when the
  // person accepts the recommendations: the panel draws it at once, and the page loads again.
  const inside = { ...where, refresh: () => { redraw(); where.refresh(); } };
  const blocks = current.items.reduce((sum, item) => sum + item.waiting.length, 0);
  begin('panel');
  return {
    title: `${count(blocks, 'block')} ${blocks === 1 ? 'waits' : 'wait'} on you`,
    content: current.items.map((item) => submissionPanel(item.submission, item.waiting, inside, item.stations)),
    docked: true,
  };
}

function redraw() {
  if (!current.items.length || !current.where) return;
  current.drawn = signature(current.items);
  modal.update(NAME, shown());
  drawDiagrams();
}

/** Draws the diagrams of the blocks in the panel, which lies outside what the page draws them in. */
function drawDiagrams() {
  const body = modal.body(NAME);
  if (body) drawAll(body);
}

/**
 * Brings the panel in line with `log`, the branch's Yard Log just drawn, or with none: it opens
 * where the person opened another Yard Log and for a submission not seen in this visit, is drawn
 * again where what waits changed, and closes once nothing waits.
 * @param {any} log
 * @param {Where} where
 */
export function waitingModal(log, where) {
  const items = waitingIn(log);
  const key = log ? log.yardLog?.key ?? `${where.tree}\n${where.branch}` : null;
  const opened = key !== followed;
  followed = key;
  current.items = items;
  current.where = where;
  const asked = pending;
  pending = null;
  if (!items.length) {
    current.drawn = '';
    modal.close(NAME);
    return;
  }
  const known = seen.get(key) ?? new Set();
  seen.set(key, known);
  const fresh = items.some((item) => !known.has(item.submission.key));
  for (const item of items) known.add(item.submission.key);
  // An Assembly's record answers every block that waits; what the record a plain Yard Log shows
  // answers in place needs no panel of its own either.
  const inRecord = Boolean(log?.yardLog?.assembly);
  const elsewhere = !inRecord && items.some((item) => item.waiting.some((block) => !formHere(block.key)));
  if (asked) {
    // The page was drawn at the station the person asked for.
    const form = formHere(asked);
    if (form) reach(form);
    else if (!inRecord) openPanel(asked);
  } else if (opened) {
    // The person opened this Yard Log: the focus goes to the form of the first block that waits,
    // in the record or else in the panel, and the page brings that block to its top, above the
    // panel along the bottom.
    const first = items[0].waiting[0];
    if (elsewhere) openPanel(first.key);
    else focusForm(formHere(first.key));
    document.getElementById(`block-${first.id}`)?.scrollIntoView?.({ block: 'start' });
  } else if (fresh && elsewhere) {
    // A submission sent while the person reads moves neither their focus nor the page.
    openPanel();
  } else if (modal.isOpen(NAME) && signature(items) !== current.drawn) {
    redraw();
  }
}

/**
 * Leads the person to what answers the block `blockKey`, or the first block that waits where none
 * is named: the form in the record the page shows where it answers the block there; else the
 * station where the record answers it, where the page can show it; else the panel at its form.
 * @param {string} [blockKey]
 */
export function openWaiting(blockKey) {
  if (!current.items.length || !current.where) return;
  const key = blockKey ?? current.items[0].waiting[0].key;
  const form = formHere(key);
  if (form) {
    reach(form);
    return;
  }
  if (current.where.show) {
    pending = key;
    current.where.show(key);
    return;
  }
  openPanel(blockKey);
}

/**
 * Opens the panel of what waits, at the form of the block `blockKey` where one is named.
 * @param {string} [blockKey]
 */
function openPanel(blockKey) {
  if (!current.items.length || !current.where) return;
  current.drawn = signature(current.items);
  modal.show(NAME, shown());
  drawDiagrams();
  if (!blockKey) return;
  const form = modal.body(NAME)?.querySelector(`.question-form[data-key="${blockKey}"], .decision-form[data-key="${blockKey}"]`);
  if (form) reach(form, 'start');
}

/**
 * Brings `form` into view and puts the focus on its first control.
 * @param {Element} form
 * @param {ScrollLogicalPosition} [at] where in the view it is brought
 */
function reach(form, at = 'center') {
  form.scrollIntoView?.({ block: at });
  focusForm(form);
}

/**
 * What answers the block `key` in the record the page shows, outside the panel, where the record
 * answers it there: a question's form or the bar that decides an approval or a plan.
 * @param {string} key
 * @returns {Element | null}
 */
function formHere(key) {
  return document.querySelector(`.question-form[data-here][data-key="${key}"], .decision-bar[data-key="${key}"]`);
}

/**
 * Puts the focus on the first control of `form`.
 * @param {Element | null} form
 */
function focusForm(form) {
  const controls = /** @type {HTMLElement[]} */ ([...(form?.querySelectorAll('input, textarea, button') ?? [])]);
  // A bar whose rejection is open hides its own controls.
  controls.find((control) => !control.closest('[hidden]'))?.focus();
}
