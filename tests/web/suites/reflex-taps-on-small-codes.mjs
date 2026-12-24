// A finger that taps "Zapsat" of the photo form at any moment, with a small barcode on the photo.

import { reflexes } from '../lib/reflexes.mjs';
import { start } from '../lib/world.mjs';

const world = await start();
const { tapAtAnyMoment } = reflexes(world);

await world.test('taps at any moment, a small code', () => tapAtAnyMoment(0.2));
await world.test('taps at any moment, a small and slanted code', () => tapAtAnyMoment(0.27, { angle: 18 }));

await world.end();
