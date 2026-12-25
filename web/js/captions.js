// What the captions of a film say (WebVTT), as plain sentences without times.

const TIMES = '-->';

/** One text for each caption. Everything else in the file, such as its head and notes, has no times. */
export function sentencesOf(file) {
  const blocks = file.replace(/\r\n?/g, '\n').split(/\n{2,}/);
  return blocks.map((block) => {
    const lines = block.split('\n');
    const times = lines.findIndex((line) => line.includes(TIMES));
    return times < 0 ? '' : lines.slice(times + 1).join(' ').trim();
  }).filter(Boolean);
}
