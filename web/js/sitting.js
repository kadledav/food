// What was eaten as one meal, by the rule of the server (sitting.rs): the limit of a meal counts all of it together.

/** After a longer pause it is another meal, though of the same kind. */
const PAUSE_MINUTES = 4 * 60;
const minutesOf = (time) => Number(time.slice(0, 2)) * 60 + Number(time.slice(3, 5));

/** Tells of a time whether it belongs to the meal at the time `at`; `times` are all of the same kind on that day. */
export function sittingAt(at, times) {
  const start = minutesOf(at);
  const all = times.map(minutesOf).sort((a, b) => a - b);
  let [first, last] = [start, start];
  for (const time of all.filter((one) => one > start)) if (time - last <= PAUSE_MINUTES) last = time;
  for (const time of all.filter((one) => one < start).reverse()) if (first - time <= PAUSE_MINUTES) first = time;
  return (time) => minutesOf(time) >= first && minutesOf(time) <= last;
}
