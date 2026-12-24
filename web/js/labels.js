// Photos of the nutrition table that were taken for a barcode. The answer
// comes later and to an entry, so the phone remembers which code it is for.

import { remember, remembered } from './device.js';
import { queue } from './queue.js';

const MOST = 30;
const all = () => remembered('labelled') ?? [];

/** {code, unit} for the entry with this number, or null. */
export const labelledAs = (id) => all().find(({ entry }) => entry === id) ?? null;

queue.addEventListener('sent', ({ detail: { job, result } }) => {
  if (job.kind === 'meal' && job.labelled) remember('labelled', [{ entry: result.id, ...job.labelled }, ...all()].slice(0, MOST));
});
