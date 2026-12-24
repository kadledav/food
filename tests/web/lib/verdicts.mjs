// The words of the suites about verdicts, which are shown only as long as they hold.

import { sleep } from './time.mjs';

/** What only a verdict says. */
export const VERDICT = /Tuk se vejde|Vejde se|V pohodě|Opatrně|zbude|Klidně|Radši ne|Můžeš|Do limitu/;

/**
 * Another page of the same person: `prepare` it, then two hours pass while the
 * app is hidden and the signal is gone, and `check` it. It also gets the text
 * that was there at once when the app came back.
 */
export async function twoHoursLater({ context, network, newPhone, setHidden, text }, prepare, check) {
  const phone = await newPhone({ storageState: await context.storageState() });
  const page = await phone.newPage();
  try {
    await page.clock.install();
    await page.goto(network.url);
    await page.locator('.left').waitFor();
    await page.clock.resume();
    await prepare(page);
    network.down = true;
    await setHidden(true, page);
    await page.clock.fastForward('02:00:00');
    await setHidden(false, page);
    const atOnce = await text('#screen', page);
    await sleep(1500);
    await check(page, atOnce);
  } finally {
    network.down = false;
    await phone.close();
  }
}
