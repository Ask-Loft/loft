// What the page server's stream asks the page to load again: its own files, where another page
// server took over, and what a change touched.

/**
 * What a page server says of itself as a page connects: its version, and a digest of the page
 * files it serves; nothing that could be read is an empty one.
 * @typedef {{ loft?: string, page?: string }} Hello
 */

/**
 * Whether the page server that says `now` serves other page files than the one that said `first`
 * as this page first connected: it is of another version, or gives another digest of them.
 * @param {Hello | null} first
 * @param {Hello} now
 */
export function servesOtherFiles(first, now) {
  if (!first || !now.loft) return false;
  return now.loft !== first.loft || now.page !== first.page;
}

/**
 * What a change touched: everything, where `all`; the trees served, where `trees`; and each
 * branch's Yard Log in a tree, with `log` where its own files changed and not only its sessions'.
 * @typedef {{ all?: boolean, trees?: boolean,
 *   logs?: { tree: string, branch: string, log: boolean }[] }} Change
 */

/**
 * What `change` asks the page to load again: the listing where the trees or a Yard Log's own
 * files changed; the Yard Log shown at `route` where its files or its sessions' changed.
 * @param {Change} change
 * @param {{ tree: string, branch: string } | null} route
 * @returns {{ listing: boolean, log: boolean }}
 */
export function wantedBy(change, route) {
  if (change.all || change.trees) return { listing: true, log: true };
  const logs = change.logs ?? [];
  return {
    listing: logs.some((log) => log.log),
    log: Boolean(route) && logs.some((log) => log.tree === route?.tree && log.branch === route?.branch),
  };
}
