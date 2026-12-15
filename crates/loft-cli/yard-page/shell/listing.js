// The Assemblies of the listing the page server gives, which holds each repository it serves with
// its trees and the Yard Logs of each tree.

/**
 * The Assembly of the listing whose key is `key`, with the tree that holds it and its branch.
 * @param {any} listing
 * @param {string} key
 * @returns {{ tree: string, branch: string, entry: any } | null}
 */
export function listedAssembly(listing, key) {
  for (const repository of listing?.repositories ?? []) {
    const found = assembliesOf(repository).find(({ entry }) => entry.key === key);
    if (found) return { tree: found.tree, branch: found.entry.branch, entry: found.entry };
  }
  return null;
}

/**
 * The Assemblies that the trees of `repository` hold, each once, with the tree it opens in: where
 * several hold it, as those cut from a branch that carried it do, the tree that is on its branch,
 * else the repository's main worktree, else the first.
 * @param {any} repository
 * @returns {{ tree: string, entry: any }[]}
 */
export function assembliesOf(repository) {
  /** @type {Map<string, { tree: string, entry: any, rank: number }>} */
  const found = new Map();
  for (const { tree, main, assemblies } of repository.trees ?? []) {
    for (const entry of assemblies ?? []) {
      const rank = entry.inherited ? (main ? 1 : 2) : 0;
      if (rank < (found.get(entry.key)?.rank ?? Infinity)) found.set(entry.key, { tree, entry, rank });
    }
  }
  return [...found.values()].map(({ tree, entry }) => ({ tree, entry }));
}
