// When something happened, as the page writes a time.

import { h } from '../dom.js';
import { when } from '../format.js';

/** The time `at`, in words. @param {string} at */
export const timed = (at) => h('time', { datetime: at }, when(at));
