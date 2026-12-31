// The address that is shown, and those of the screens that depend on a day.

import { now } from './format.js';
import { ROUTES } from './routes.js';

/** As `ROUTES` have it, without "#/". */
export const address = () => location.hash.replace(/^#\/?/, '');

/** The day, key or number that the shown address is about, when it belongs to one of these routes, else null. */
export function shownThing(...routes) {
  const where = address();
  return routes.map((route) => route.exec(where)).find(Boolean)?.[1] ?? null;
}

/** Today has the short one, so that it is the same screen every day. */
export const dayAddress = (date) => (date === now().date ? '#/' : `#/day/${date}`);

/** The day whose screen is shown, or would be the way back from another one. */
export const shownDay = () => shownThing(ROUTES.day, ROUTES.entry, ROUTES.editEntry) ?? now().date;
