// The page's address: a branch's Yard Log is opened at `#tree=<dir>&branch=<name>`, the
// address `loft` gives it, so that each has an address of its own; an Assembly at
// `#assembly=<key>`, which the list of Yard Logs leads to the tree and the branch that hold it,
// with the station and the cycle picked on its line as `&station=<id>&cycle=<key>` and the spec
// node picked in its spec diff as `&node=<key>`. The stage and the block chosen in its timeline
// follow as `&stage=<id>&block=<id>`.

/**
 * @typedef {{ tree?: string, branch?: string, assembly?: string, station?: string,
 *   cycle?: string, node?: string, stage?: string, block?: string }} Route
 */

/**
 * The Yard Log or the Assembly a hash names, or null for the list of Yard Logs.
 * @param {string} hash
 * @returns {Route | null}
 */
export function parse(hash) {
  const params = new URLSearchParams(String(hash ?? '').replace(/^#/, ''));
  const given = (/** @type {string} */ name) => params.get(name) || undefined;
  const chosen = { stage: given('stage'), block: given('block') };
  const assembly = given('assembly');
  if (assembly) return { assembly, station: given('station'), cycle: given('cycle'), node: given('node'), ...chosen };
  const tree = params.get('tree');
  const branch = params.get('branch');
  if (!tree || !branch) return null;
  return { tree, branch, ...chosen };
}

/**
 * The hash of a branch's Yard Log or of an Assembly, and of what is picked and chosen in it.
 * @param {Route} route
 */
export function format({ tree, branch, assembly, station, cycle, node, stage, block }) {
  const params = assembly ? new URLSearchParams({ assembly }) : new URLSearchParams({ tree: tree ?? '', branch: branch ?? '' });
  if (assembly && station) params.set('station', station);
  if (assembly && cycle) params.set('cycle', cycle);
  if (assembly && node) params.set('node', node);
  if (stage) params.set('stage', stage);
  if (block) params.set('block', block);
  return `#${params}`;
}
