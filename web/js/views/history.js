// Questions of the last 30 days.

import * as api from '../api.js';
import { confirmed, fill, h, icon, notice } from '../dom.js';
import { momentOf, said } from '../format.js';
import { questionTitle, status, thumbnail } from '../parts.js';
import * as questions from '../questions.js';

/** The server gives this many at once. */
const PAGE = 20;

export async function history({ session }) {
  const { today } = session();
  let shown;
  let more = false;
  let offline = false;
  try {
    shown = await api.questions();
    more = shown.length === PAGE;
  } catch (problem) {
    if (!(problem instanceof api.ApiError) || !problem.passing) throw problem;
    shown = questions.allKnown();
    offline = true;
  }

  const list = h('div', { class: 'history-list' });
  const load = async () => {
    const older = await api.questions(shown.at(-1)?.id);
    shown = [...shown, ...older];
    more = older.length === PAGE;
    draw();
  };
  const remove = async (question) => {
    if (!await confirmed('Smazat dotaz?', `${questionTitle(question)} zmizí${question.analysis.photo ? ' i s fotkou' : ''}. Co je zapsané v jídelníčku, zůstane.`, 'Smazat', 'Nechat')) return;
    await questions.remove(question.id).catch((problem) => { if (problem.status !== 404) throw problem; });
    shown = shown.filter(({ id }) => id !== question.id);
    draw();
    notice('Dotaz je smazaný.');
  };

  const row = (question) => {
    const { id, dishes, analysis } = question;
    const state = questions.isWaiting(question) ? 'zjišťuje se'
      : dishes.length === 0 ? 'bez odpovědi'
        : dishes.some((dish) => dish.entry_id !== null) ? 'zapsáno' : null;
    const best = dishes.length > 1 ? dishes[0].title : null;
    return h('li', {},
      h('a', { class: 'past', href: `#/dotaz/${id}`, 'data-focus': `question-${id}` },
        thumbnail({ analysis }),
        h('span', { class: 'meal-text' },
          h('strong', { class: 'meal-title' }, questionTitle(question)),
          best && h('span', { class: 'past-best' }, best),
          h('small', {}, [said(momentOf(questions.askedAt(question)), today), state].filter(Boolean).join(', ')))),
      h('button', { type: 'button', class: 'past-remove', 'aria-label': `Smazat dotaz ${questionTitle(question)}`, onclick: () => remove(question) }, icon('remove')));
  };

  const draw = () => fill(list,
    offline && status('missing', 'Bez signálu. Tohle jsou jen poslední odpovědi.'),
    shown.length > 0 ? h('ul', {}, shown.map(row)) : h('p', { class: 'empty' }, 'Zatím žádný dotaz.'),
    more && h('button', { type: 'button', onclick: load }, 'Starší dotazy'));
  draw();
  return h('section', { class: 'history' },
    h('h1', {}, 'Minulé dotazy'),
    h('p', { class: 'hint' }, 'Po 30 dnech se smažou samy.'),
    list,
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/' }, 'Zpět na dnešek')));
}
