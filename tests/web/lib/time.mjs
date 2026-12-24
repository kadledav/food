// The time of the tests. Every suite runs in a time zone in which it is now
// early afternoon: what the app offers and counts depends on the time of day,
// and the tests must not. FOOD_WEB_HOUR chooses another hour.

// At 14:00 lunch ends, so no suite may run over that: one that starts in the
// second half of an hour has it an hour less.
const lunchHour = new Date().getUTCMinutes() < 30 ? 13 : 12;
const hour = Number(process.env.FOOD_WEB_HOUR ?? lunchHour);
const ahead = ((hour - new Date().getUTCHours() + 36) % 24) - 12;

/** Of the server, the browser and this process. The signs of these names are reversed. */
export const zone = ahead === 0 ? 'Etc/GMT' : `Etc/GMT${ahead > 0 ? '-' : '+'}${Math.abs(ahead)}`;
process.env.TZ = zone;

/** A time zone in which it is another day than here. */
export const zoneOfAnotherDay = [14, 13, 12, 11, -12, -11, -10]
  .map((offset) => `Etc/GMT${offset > 0 ? '-' : '+'}${Math.abs(offset)}`)
  .find((timeZone) => new Date().toLocaleDateString('sv', { timeZone }) !== new Date().toLocaleDateString('sv'));

export const sleep = (ms) => new Promise((resolve) => { setTimeout(resolve, ms); });

const two = (number) => String(number).padStart(2, '0');
/** The date so many days from today, as YYYY-MM-DD. */
export function day(offset = 0) {
  const date = new Date(Date.now() + offset * 86_400_000);
  return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
}
/** The time now as HH:MM. */
export const now = () => `${two(new Date().getHours())}:${two(new Date().getMinutes())}`;

/** Repeats the check until it does not throw, and returns what it returned. */
export async function until(check, ms = 12_000) {
  const end = Date.now() + ms;
  for (;;) {
    try {
      return await check();
    } catch (error) {
      if (Date.now() > end) throw error;
      await sleep(60);
    }
  }
}

/** Repeats the question until its answer is truthy, and returns it. */
export async function untilTrue(question, ms = 15_000) {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    const answer = await question().catch(() => null);
    if (answer) return answer;
    await sleep(60);
  }
  throw new Error(`still not true after ${ms} ms: ${question}`);
}
