// When something happened the last time, by the clock of the phone, which may
// be moved back meanwhile. What would lie in the future then has happened now.

/** {note, at}: `note` says that it happens now, `at` when it was, `start` until the first time. */
export function lastTime(start) {
  let last = start;
  return {
    note: () => { last = Date.now(); },
    at: () => {
      last = Math.min(last, Date.now());
      return last;
    },
  };
}
