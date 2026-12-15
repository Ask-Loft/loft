// The person's answers to a submission while they choose them: kept in this browser only until
// they are sent, and sent all at once.

export const PLAN_APPROVAL = "Approving authorizes the planned work, subject to the agent's mode and permissions.";

/**
 * @typedef {{ labels: string[], words?: string, ownWordsSelected?: boolean, ownWordsOpen?: boolean }} Answer
 * @typedef {{ verdict: 'approved' | 'rejected', reason?: string }} Verdict
 * @typedef {Record<string, Answer>} Draft
 */

/**
 * The answer a draft holds for a question, or an empty one.
 * @param {Draft} draft
 * @param {string} key
 * @returns {Answer}
 */
export function answerOf(draft, key) {
  return draft[key] ?? { labels: [] };
}

/**
 * The draft with `label` chosen for the question `block`: the only choice of a question that
 * takes one option, or added to or taken from the choices of one that takes more.
 * @param {Draft} draft
 * @param {any} block
 * @param {string} label
 * @returns {Draft}
 */
export function choose(draft, block, label) {
  const answer = answerOf(draft, block.key);
  let labels;
  if (block.version.body.multiple) {
    labels = answer.labels.includes(label)
      ? answer.labels.filter((chosen) => chosen !== label)
      : [...answer.labels, label];
  } else {
    labels = [label];
  }
  const selected = block.version.body.multiple ? {} : { ownWordsSelected: false };
  return { ...draft, [block.key]: { ...answer, labels, ...selected } };
}

/**
 * Selects the own-words radio or toggles its checkbox, independently of retained text.
 * @param {Draft} draft
 * @param {any} block
 * @returns {Draft}
 */
export function chooseOwnWords(draft, block) {
  const answer = answerOf(draft, block.key);
  const multiple = block.version.body.multiple;
  return { ...draft, [block.key]: { ...answer,
    labels: multiple ? answer.labels : [],
    ownWordsSelected: multiple ? answer.ownWordsSelected !== true : true,
  } };
}

/**
 * Editing the person's own words selects their option, including when the edit clears text.
 * @param {Draft} draft
 * @param {any} block
 * @param {string} words
 * @returns {Draft}
 */
export function say(draft, block, words) {
  const answer = answerOf(draft, block.key);
  const selected = { ownWordsSelected: true, labels: block.version.body.multiple ? answer.labels : [] };
  return { ...draft, [block.key]: { ...answer, words, ...selected } };
}

/**
 * Whether the field of the person's own words for a question is open: as the person last left it,
 * else while they are selected or hold text.
 * @param {Answer} answer
 */
export function ownWordsOpen(answer) {
  return answer.ownWordsOpen ?? (answer.ownWordsSelected === true || Boolean(answer.words));
}

/**
 * The draft with the field of the person's own words for the question `block` opened.
 * @param {Draft} draft
 * @param {any} block
 * @returns {Draft}
 */
export function openOwnWords(draft, block) {
  const answer = answerOf(draft, block.key);
  return { ...draft, [block.key]: { ...answer, ownWordsOpen: true } };
}

/**
 * The draft with the person's own words for the question `block` canceled: not chosen and their
 * field closed, the options chosen and the words the person typed kept.
 * @param {Draft} draft
 * @param {any} block
 * @returns {Draft}
 */
export function cancelOwnWords(draft, block) {
  const answer = answerOf(draft, block.key);
  return { ...draft, [block.key]: { ...answer, ownWordsSelected: false, ownWordsOpen: false } };
}

/**
 * The draft with the question `block`'s choice cleared: none of its options and not its own words
 * chosen, the words the person typed kept.
 * @param {Draft} draft
 * @param {any} block
 * @returns {Draft}
 */
export function clear(draft, block) {
  const answer = answerOf(draft, block.key);
  return { ...draft, [block.key]: { ...answer, labels: [], ownWordsSelected: false } };
}

/**
 * The draft with the recommended options chosen for each question that has nothing chosen: all
 * of them for a question that takes more than one option, the first for one that takes one.
 * @param {Draft} draft
 * @param {any[]} questions
 * @returns {Draft}
 */
export function acceptRecommendations(draft, questions) {
  let next = { ...draft };
  for (const block of questions) {
    if (block.kind !== 'question') continue;
    const answer = answerOf(next, block.key);
    if (answer.labels.length || answer.ownWordsSelected === true) continue;
    const recommended = block.version.body.options
      .filter((option) => option.recommended)
      .map((option) => option.label);
    if (recommended.length === 0) continue;
    const labels = block.version.body.multiple ? recommended : recommended.slice(0, 1);
    next = { ...next, [block.key]: { ...answerOf(next, block.key), labels } };
  }
  return next;
}

/**
 * Whether the selected answer is valid: a chosen own-words option needs non-blank text.
 * @param {Draft} draft
 * @param {any} block
 */
export function isAnswered(draft, block) {
  const answer = answerOf(draft, block.key);
  if (answer.ownWordsSelected === true) return (answer.words ?? '').trim() !== '';
  return answer.labels.length > 0;
}

/**
 * Whether the questions of a submission can be sent: each of them answered.
 * @param {Draft} draft
 * @param {any[]} questions
 */
export function readyToSend(draft, questions) {
  const asked = questions.filter((block) => block.kind === 'question');
  return asked.length > 0 && asked.every((block) => isAnswered(draft, block));
}

/**
 * How many of the questions of a submission have an answer, out of how many it asks.
 * @param {Draft} draft
 * @param {any[]} questions
 */
export function answeredCount(draft, questions) {
  const asked = questions.filter((block) => block.kind === 'question');
  return { answered: asked.filter((block) => isAnswered(draft, block)).length, asked: asked.length };
}

/**
 * The answers to send for `questions`, as the page server takes them.
 * @param {Draft} draft
 * @param {any[]} questions
 */
export function toSend(draft, questions) {
  return questions
    .filter((block) => block.kind === 'question')
    .map((block) => {
      const answer = answerOf(draft, block.key);
      const sent = { block: block.key, labels: answer.labels };
      const words = (answer.words ?? '').trim();
      return answer.ownWordsSelected === true && words ? { ...sent, words } : sent;
    });
}

/**
 * The decision to send for an approval or a plan: a rejection needs its reason, and an
 * Assembly's names the station it sends the Assembly to.
 * @param {any} block
 * @param {'approved' | 'rejected'} verdict
 * @param {string} [reason]
 * @param {string} [station]
 * @returns {{ block: string, verdict: string, reason?: string, station?: string } | null}
 */
export function verdictToSend(block, verdict, reason, station) {
  const given = (reason ?? '').trim();
  if (verdict === 'rejected' && !given) return null;
  const sent = given ? { block: block.key, verdict, reason: given } : { block: block.key, verdict };
  return verdict === 'rejected' && station ? { ...sent, station } : sent;
}

/**
 * The stations a rejection of `block` may send its Assembly to, in the line's order: each
 * station before the block's, then the block's own, where the Assembly stays. None where `log`
 * is a plain Yard Log or the block's stage belongs to no station.
 * @param {any} log
 * @param {{ key: string }} block
 * @returns {{ id: string, title: string }[]}
 */
export function rejectionStations(log, block) {
  const stations = log?.yardLog?.assembly?.line?.stations ?? [];
  const stage = (log?.stages ?? []).find((held) => (held.blocks ?? []).some((child) => child.key === block.key));
  const own = stage?.version?.body?.station;
  const at = stations.findIndex((station) => station.id === own);
  return at < 0 ? [] : stations.slice(0, at + 1).map(({ id, title }) => ({ id, title }));
}
