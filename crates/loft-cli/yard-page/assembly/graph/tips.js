// What an Assembly's graph says in full, beside the pointer, of the thing it rests on: the first
// line names it and each further line tells one thing of it. A card that cuts its title, or has no
// room for any, is read here.

import { assignee, count, length, when, who } from '../../format.js';
import { stationWords } from '../line.js';
import { PARTS } from './model.js';
import { CREW_STATES, memberWords } from './subagents.js';

/**
 * @typedef {import('./scene.js').Thing} Thing
 * @typedef {import('./layout.js').Item} Item
 * @typedef {import('./model.js').GraphStage} GraphStage
 * @typedef {import('./model.js').GraphStation} GraphStation
 * @typedef {{ narrowed?: string, titles: Map<string, string>, tasks: import('./model.js').Card[] }} About
 * `titles` are the stations' by their ids, and `tasks` the cards of the Assembly's tasks.
 */

/** How long a list in a tip grows before the rest of it is counted. */
const LISTED = { members: 8, tasks: 3, views: 6 };

/** A time as the page shows it. @param {number} time */
function at(time) {
  return when(new Date(time).toISOString());
}

/** The first `most` of `items`, and how many more there are. @param {string[]} items @param {number} most */
function first(items, most) {
  return items.length > most ? [...items.slice(0, most), `and ${items.length - most} more`] : items;
}

/**
 * The words beneath a station's name: where it stands, and its cycles where it took more than one.
 * @param {GraphStation} station
 */
export function headWords(station) {
  return [stationWords(station), station.cycles.length > 1 ? count(station.cycles.length, 'cycle') : ''].filter(Boolean).join(' · ');
}

/** @param {Item} card */
function taskTip({ title, state, fix, detail }) {
  const worked = detail.executions ? `at work ${length(detail.worked)} over ${count(detail.executions, 'execution')}` : 'not worked on';
  return [
    title,
    `task${fix ? ', a fix' : ''} · ${state}`,
    detail.assignee ? `Assigned to ${assignee(detail.assignee)}` : detail.by ? `Worked on by ${assignee(detail.by)}` : 'Assigned to no one',
    `Listed ${at(detail.from)}; ${worked}${state === 'done' ? `; done ${at(detail.to)}` : ''}`,
    ...(state === 'dropped' ? [detail.reason ? `Dropped: ${detail.reason}` : 'Dropped with no reason'] : []),
  ];
}

/** @param {Item} card @param {About['tasks']} tasks */
function crewTip({ detail }, tasks) {
  const { type, members, runs, took } = detail;
  const each = members.map((/** @type {import('./subagents.js').Member} */ member) => {
    const own = tasks.filter((task) => task.agents.has(member.agent)).map((task) => task.title);
    return `${memberWords(member)}${own.length ? `; on ${first(own, LISTED.tasks).join('; ')}` : ''}`;
  });
  return [members.length === 1 ? `${type} subagent` : `${members.length} ${type} subagents`, `For this stage: ${count(runs, 'run')}, ${length(took)}`, ...first(each, LISTED.members)];
}

/** @param {Item} card */
function waitTip({ title, state, detail }) {
  return [title, state === 'waiting' ? `Waits on you, for ${length(detail.took)} so far` : `Waited on you ${length(detail.took)}, from ${at(detail.from)}`];
}

/** @param {Item} card */
function loftTip({ title, detail }) {
  const { runs, views } = detail;
  const lines = [...new Set(runs.map((/** @type {any} */ run) => run.name))].map((name) => {
    const alike = runs.filter((/** @type {any} */ run) => run.name === name);
    const failed = alike.filter((/** @type {any} */ run) => run.failed).length;
    const took = alike.reduce((/** @type {number} */ all, /** @type {any} */ run) => all + run.to - run.from, 0);
    return `loft ${name}: ${count(alike.length, 'run')}, ${length(took)}${failed ? `, ${failed} failed` : ''}`;
  });
  return [title, ...lines, ...(views.length ? [`Views: ${first(views.map((/** @type {any} */ view) => view.view), LISTED.views).join(', ')}`] : [])];
}

/** @param {Item} card @param {About} about */
function cardTip(card, about) {
  const tip = { task: taskTip, crew: crewTip, wait: waitTip, loft: loftTip }[card.type](card, about.tasks);
  return [...tip, `${card.stage.title}, at ${card.station.title}`];
}

/** @param {GraphStage} stage @param {GraphStation} station */
function stageTip(stage, station) {
  const total = PARTS.reduce((all, [part]) => all + stage.split[part], 0);
  return [
    stage.title,
    `${stage.status}, from ${at(stage.from)} for ${length(stage.to - stage.from)}, at ${station.title}`,
    ...PARTS.filter(([part]) => stage.split[part]).map(([part, words]) => `${words}: ${length(stage.split[part])}, ${Math.round((stage.split[part] / total) * 100)}%`),
  ];
}

/** @param {GraphStation} station @param {About} about */
function stationTip(station, { narrowed, titles }) {
  const crew = CREW_STATES.filter((state) => station.crew[state]).map((state) => `${station.crew[state]} ${state}`);
  return [
    station.title,
    headWords(station),
    ...station.returns.map((back) => `Sent back from ${titles.get(back.from) ?? back.from}: ${back.reason}`),
    ...(crew.length ? [`Subagents: ${crew.join(', ')}`] : []),
    narrowed === station.id ? 'Pick it again to see the whole Assembly' : `Pick it to see ${station.title} alone`,
  ];
}

/** @param {import('../assembly.js').Gate} gate */
function gateTip({ id, state, passed }) {
  return [`Gate: ${id.replaceAll('-', ' ')}`, state === 'passed' && passed ? `passed ${when(passed.act.at)} by ${who(passed.act.by)}` : state];
}

/**
 * What the graph says of `thing`, a line at a time, its name first.
 * @param {Thing} thing
 * @param {About} about
 * @returns {string[]}
 */
export function tipOf(thing, about) {
  switch (thing.kind) {
    case 'card':
      return cardTip(thing, about);
    case 'frame':
      return stageTip(thing.stage, thing.station);
    case 'head':
      return stationTip(thing.station, about);
    default:
      return gateTip(thing.gate);
  }
}
