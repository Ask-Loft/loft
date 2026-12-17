// The page's stylesheet, read as text and as its rules, for the tests that hold how the page looks.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

/** The stylesheet's text. */
export const css = readFileSync(new URL('../../yard-page/yard.css', import.meta.url), 'utf8');

/** Each rule of the stylesheet that holds declarations, as its selector and its declarations, its
 * comments left out. A rule inside an at-rule is one too, wherever it is written.
 * @type {[string, string][]} */
export const RULES = [...css.replace(/\/\*[\s\S]*?\*\//g, '').matchAll(/([^{};]+)\{([^{}]*)\}/g)].map(([, selector, body]) => [selector.trim(), body]);

/** The declarations of the first rule whose selector is exactly `selector`. @param {string} selector */
export function rule(selector) {
  const found = RULES.find(([written]) => written === selector);
  assert.ok(found, `the stylesheet holds ${selector}`);
  return found[1];
}

/** The value of `property` in the first rule whose selector is exactly `selector`, or '' where it
 * sets none. @param {string} selector @param {string} property */
export function declared(selector, property) {
  return rule(selector).match(new RegExp(`(?:^|[;\\s])${property}:\\s*([^;]*);`))?.[1].trim() ?? '';
}
