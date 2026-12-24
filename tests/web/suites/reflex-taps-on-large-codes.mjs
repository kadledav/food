// A finger that taps "Zapsat" of the photo form at any moment, when the product comes instead of it.

import { reflexes } from '../lib/reflexes.mjs';
import { start } from '../lib/world.mjs';

const world = await start();
const { tapAtAnyMoment } = reflexes(world);

await world.test('taps at any moment, a large code', () => tapAtAnyMoment(0.45));

await world.end();
