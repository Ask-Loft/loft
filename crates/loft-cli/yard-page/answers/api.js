// The page server, as the page reaches it: every request goes to the server that served the
// page, which takes the page's own `Origin` for what changes something.

import { withDelegates } from '../delegates.js';

/**
 * @typedef {{ status: number, body: any }} Reply
 */

/**
 * What the page says of a request the page server did not record: its errors, else its status.
 * @param {Reply} reply
 */
export function notSentWords(reply) {
  const errors = (reply.body?.errors ?? []).map((/** @type {any} */ error) => error.message).join(' ');
  return `Not sent: ${errors || `the page server answered ${reply.status}`}.`;
}

/**
 * @param {string} path
 * @returns {Promise<Reply>}
 */
export async function get(path) {
  const response = await fetch(path, { headers: { Accept: 'application/json' } });
  return { status: response.status, body: await body(response) };
}

/**
 * @param {string} path
 * @param {unknown} sent
 * @returns {Promise<Reply>}
 */
export async function post(path, sent) {
  let response;
  try {
    response = await fetch(path, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
      body: JSON.stringify(sent),
    });
  } catch {
    return { status: 0, body: { errors: [{ kind: 'unreachable', message: 'the page server could not be reached' }] } };
  }
  return { status: response.status, body: await body(response) };
}

/** @param {Response} response */
async function body(response) {
  const text = await response.text();
  try {
    return JSON.parse(text);
  } catch {
    return { errors: [{ kind: 'response', message: text || response.statusText }] };
  }
}

/** Every tree served and its current branch's Yard Log, and what waits on the person. */
export function trees() {
  return get('/api/trees');
}

/**
 * The page from `from` of a repository's inherited Yard Logs whose branch or title holds `filter`.
 * @param {string} repository
 * @param {string} filter
 * @param {number} from
 */
export function inherited(repository, filter, from) {
  const query = new URLSearchParams({ repository, filter, from: String(from) });
  return get(`/api/inherited?${query}`);
}

/**
 * A branch's Yard Log in a tree, each T3 delegate in it a subagent of its launcher.
 * @param {string} tree
 * @param {string} branch
 */
export async function log(tree, branch) {
  const query = new URLSearchParams({ tree, branch });
  const reply = await get(`/api/log?${query}`);
  return { ...reply, body: withDelegates(reply.body) };
}

/**
 * The person's answers and decisions for a branch's Yard Log.
 * @param {string} tree
 * @param {string} branch
 * @param {object[]} answers
 */
export function answer(tree, branch, answers) {
  return post('/api/answer', { tree, branch, answers });
}

/**
 * The person's comment on a block of a branch's Yard Log that waits on them.
 * @param {string} tree
 * @param {string} branch
 * @param {string} block the block's key
 * @param {string} text
 */
export function comment(tree, branch, block, text) {
  return post('/api/comment', { tree, branch, block, text });
}

/**
 * The person's pause, resume or return of the Assembly of a branch's Yard Log, with its reason
 * and, for a return, the station it goes back to.
 * @param {'pause' | 'resume' | 'back'} action
 * @param {string} tree
 * @param {string} branch
 * @param {{ reason?: string, to?: string }} fields
 */
export function assembly(action, tree, branch, fields) {
  return post(`/api/assembly/${action}`, { tree, branch, ...fields });
}

/** @typedef {import('../shell/change.js').Change} Change */

/**
 * Listens to the page server's stream: `onHello` with its protocol each time it connects, and
 * `onChange` with what changed each time a Yard Log it serves changes. Gives a function that
 * stops listening.
 * @param {{ onHello: (protocol: any) => void, onChange: (change: Change) => void,
 *   onState?: (open: boolean, stopped?: boolean) => void }} handlers
 */
export function follow({ onHello, onChange, onState }) {
  const source = new EventSource('/api/stream');
  let stopped = false;
  source.addEventListener('stopped', () => {
    stopped = true;
    onState?.(false, true);
  });
  source.addEventListener('hello', (event) => {
    stopped = false;
    onState?.(true);
    try {
      onHello(JSON.parse(/** @type {MessageEvent} */ (event).data));
    } catch {
      onHello({});
    }
  });
  source.addEventListener('change', (event) => {
    try {
      onChange(JSON.parse(/** @type {MessageEvent} */ (event).data));
    } catch {
      onChange({ all: true });
    }
  });
  source.addEventListener('error', () => onState?.(false, stopped));
  return () => source.close();
}
