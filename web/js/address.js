// Addresses of the screens that depend on a day.

import { now } from './format.js';

/** Today has the short one, so that it is the same screen every day. */
export const dayAddress = (date) => (date === now().date ? '#/' : `#/den/${date}`);

/** The day whose screen is shown, or would be the way back from another one. */
export const shownDay = () => /^#\/(?:den|zaznam)\/(\d{4}-\d\d-\d\d)/.exec(location.hash)?.[1] ?? now().date;
