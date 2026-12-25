// An administrator may have let an account ask nothing since the page asked
// what holds: what the server refuses is the first to tell.

/** Refusals that were told already: older ones stay in the diary. */
const told = new Set();

/** Tells the page when something of this `kind`, an entry or a question, was refused because the account may ask nothing. */
export function tellRefused(kind, { id, revision, analysis }) {
  if (analysis?.failure?.code !== 'not_allowed') return;
  const key = `${kind}/${id}/${revision}`;
  if (told.has(key)) return;
  told.add(key);
  document.dispatchEvent(new Event('notallowed'));
}
