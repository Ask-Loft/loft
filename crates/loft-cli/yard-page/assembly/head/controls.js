// The controls of an Assembly in its head: pause it, resume the pause the person made, and send
// it back to a station before its own. Each sends the person's request to the page server, which
// records it for them on the channel `page`. None starts an agent: one carries on once a session
// prompts it, and an Assembly paused by an interruption shows the command that resumes its last
// session, which the person copies and runs. A pause and a return each ask in a small dialog centered over the page, which Cancel closes having
// recorded nothing: a pause for an optional reason, a return for the station and the prompt for
// the stage there, which the return records as its reason and is not sent without.

import * as api from '../../answers/api.js';
import { h } from '../../dom.js';
import * as modal from '../../shell/modal.js';
import { RESUMES_ON_SESSION, controlsOf, resumeCommand } from '../assembly.js';
import { messageLine, notSentWords } from '../../answers/answering.js';

/** The name of the modal a pause or a return asks in. */
const NAME = 'assembly-hold';

/**
 * @typedef {{ tree: string, branch: string, refresh: () => void, notify: (text: string) => void }} Where
 */

/**
 * What the page says of the page server's reply: `done` where it recorded the request, else why
 * not.
 * @param {import('../../answers/api.js').Reply} reply
 * @param {string} done
 */
export function heldWords(reply, done) {
  return reply.status === 200 ? done : notSentWords(reply);
}

/**
 * Sends the request `action` with `fields`, says what came of it, and draws the page again.
 * Gives whether it was recorded.
 * @param {Where} where
 * @param {'pause' | 'resume' | 'back'} action
 * @param {{ reason?: string, to?: string }} fields
 * @param {string} done
 */
async function send(where, action, fields, done) {
  const reply = await api.assembly(action, where.tree, where.branch, fields);
  where.notify(heldWords(reply, done));
  where.refresh();
  return reply.status === 200;
}

/**
 * The end of a dialog's form: the line that says what came of its request, then Cancel, which
 * closes the dialog and records nothing, beside `confirm`, the button that sends it.
 * @param {HTMLElement} message
 * @param {HTMLElement} confirm
 */
function formEnd(message, confirm) {
  return [
    message,
    h('div', { class: 'hold-actions' }, h('button', { type: 'button', class: 'secondary', onclick: () => modal.close(NAME) }, 'Cancel'), confirm),
  ];
}

/**
 * Opens the dialog `title` on `form`, centered over the page.
 * @param {string} title
 * @param {HTMLElement} form
 */
function ask(title, form) {
  modal.show(NAME, { title, content: form, class: 'modal--compact' });
}

/**
 * The form of a pause: what a pause does, and the person's reason, which may be left out.
 * @param {Where} where
 */
function pauseForm(where) {
  const reason = /** @type {HTMLTextAreaElement} */ (h('textarea', { id: 'pause-reason', rows: 3, placeholder: 'Why you pause it' }));
  const message = messageLine();
  const confirm = async () => {
    message.textContent = 'Sending…';
    const said = reason.value.trim();
    if (await send(where, 'pause', said ? { reason: said } : {}, 'Paused.')) modal.close(NAME);
    else message.textContent = 'Not paused.';
  };
  return h(
    'div',
    { class: 'hold-form' },
    h('p', { class: 'hold-intro' }, 'The Assembly stays at its station and cycle, and each tool call of its agents is refused until you resume it.'),
    h('label', { for: 'pause-reason' }, 'Reason, if you give one', reason),
    formEnd(message, h('button', { type: 'button', class: 'primary', id: 'pause-confirm', onclick: confirm }, 'Pause')),
  );
}

/**
 * The form of a return: the station it goes back to, the one just before the Assembly's own
 * unless the person picks another, and the person's prompt for the stage there, which the return
 * records as its reason and the agent works from.
 * @param {Where} where
 * @param {import('../assembly.js').LineStation[]} stations
 */
function backForm(where, stations) {
  const station = /** @type {HTMLSelectElement} */ (
    h('select', { id: 'back-station' }, stations.map((each) => h('option', { value: each.id }, each.title)))
  );
  station.value = stations.at(-1)?.id ?? '';
  const reason = /** @type {HTMLTextAreaElement} */ (
    h('textarea', { id: 'back-reason', rows: 5, placeholder: 'What the agent does at that station, and why it goes back' })
  );
  const message = messageLine();
  const confirm = async () => {
    const said = reason.value.trim();
    if (!said) {
      message.textContent = 'Give the prompt for the stage; it is not sent back without one.';
      reason.focus();
      return;
    }
    message.textContent = 'Sending…';
    if (await send(where, 'back', { to: station.value, reason: said }, 'Sent back.')) modal.close(NAME);
    else message.textContent = 'Not sent back.';
  };
  return h(
    'div',
    { class: 'hold-form' },
    h('p', { class: 'hold-intro' }, 'The Assembly starts a new cycle at the station you pick, and each gate from there on must pass again. Its agent works there from your prompt.'),
    h('label', { for: 'back-station' }, 'Send it back to', station),
    h('label', { for: 'back-reason' }, 'Prompt for the stage', reason),
    formEnd(message, h('button', { type: 'button', class: 'danger', id: 'back-confirm', onclick: confirm }, 'Send back')),
  );
}

/**
 * What continues an Assembly paused by an interruption: the command that resumes the session last
 * active on it, shown, and a button that copies it for the person to run in a terminal. It records
 * nothing and starts no agent. None where no session can be named.
 * @param {any} log
 * @param {Where} where
 */
function continueControl(log, where) {
  const command = resumeCommand(log, where.tree);
  if (!command) return null;
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(command);
      where.notify('Copied. Run it in a terminal: the session reads Yard Log and carries on.');
    } catch {
      where.notify('Not copied: copy the command shown instead.');
    }
  };
  return h(
    'div',
    { class: 'continue-row' },
    h('button', { type: 'button', class: 'primary', id: 'assembly-continue', onclick: copy }, 'Continue in a terminal'),
    h('code', { class: 'resume-command' }, command),
  );
}

/**
 * The controls of the Assembly `assembly`, whose Yard Log is `log`, with what the head says of a
 * pause; none where it offers nothing.
 * @param {any} log
 * @param {any} assembly
 * @param {Where} where
 */
export function assemblyControls(log, assembly, where) {
  const offered = controlsOf(assembly, Boolean(log?.inherited));
  const pause = offered.pause
    ? h('button', { type: 'button', class: 'secondary', id: 'assembly-pause', onclick: () => ask('Pause the Assembly', pauseForm(where)) }, 'Pause')
    : null;
  const resume = offered.resume
    ? h('button', { type: 'button', class: 'primary', id: 'assembly-resume', onclick: () => send(where, 'resume', {}, 'Resumed.') }, 'Resume')
    : null;
  const back = offered.back.length
    ? h(
        'button',
        {
          type: 'button',
          class: 'secondary',
          id: 'assembly-back',
          dataset: { stations: offered.back.map(({ id }) => id).join(' ') },
          onclick: () => ask('Send the Assembly back', backForm(where, offered.back)),
        },
        'Send back',
      )
    : null;
  if (!pause && !resume && !back && !offered.note) return null;
  const carryOn = offered.note === RESUMES_ON_SESSION ? continueControl(log, where) : null;
  return h(
    'div',
    { class: 'assembly-controls', parts: true },
    pause,
    resume,
    back,
    offered.note ? h('p', { class: 'hold-note' }, offered.note) : null,
    carryOn,
  );
}
