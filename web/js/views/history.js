// Questions of the last 30 days.

import { ApiError } from '../api.js';
import { confirmed, fill, h, icon, notice } from '../dom.js';
import { momentOf, named, said } from '../format.js';
import { questionTitle, thumbnail } from '../parts.js';
import * as questions from '../questions.js';
import { refreshing } from '../refresh.js';
import { standing } from '../standing.js';
import { untouched } from '../touch.js';

export async function history({ session, signal }) {
  const { today } = session();
  let offline = false;
  const told = standing();
  const list = h('div', { class: 'history-list' });
  const older = async () => {
    await questions.loadOlder();
    draw();
  };
  const remove = async (question) => {
    if (!await confirmed('Smazat dotaz?', `${question.dishes.length === 1 ? `Dotaz na ${named(question.dishes[0].title)}` : questionTitle(question)} zmizí${question.analysis.photo ? ' i s fotkou' : ''}. Co je zapsané v jídelníčku, zůstane.`, 'Smazat', 'Nechat')) return;
    await questions.remove(question.id);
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
      h('a', { class: 'past', href: `#/questions/${id}`, 'data-focus': `question-${id}` },
        thumbnail({ analysis }),
        h('span', { class: 'meal-text' },
          h('strong', { class: 'meal-title' }, questionTitle(question)),
          best && h('span', { class: 'past-best' }, best),
          h('small', {}, [said(momentOf(questions.askedAt(question)), today), state].filter(Boolean).join(', ')))),
      h('button', { type: 'button', class: 'past-remove', 'aria-label': `Smazat dotaz ${questionTitle(question)}`, onclick: () => remove(question) }, icon('remove')));
  };

  let drawn = '';
  const draw = () => {
    const past = questions.knownPast();
    told.say(offline && 'Bez signálu. Tohle je, co telefon zná z minula.');
    const shape = JSON.stringify([past, offline]);
    if (shape === drawn) return;
    drawn = shape;
    fill(list,
      past.list.length > 0 ? h('ul', {}, past.list.map(row)) : h('p', { class: 'empty' }, 'Zatím žádný dotaz.'),
      past.more && !offline && h('button', { type: 'button', onclick: older }, 'Starší dotazy'));
  };
  const load = async () => {
    try {
      await questions.loadPast();
      offline = false;
    } catch (problem) {
      if (!(problem instanceof ApiError) || !problem.passing) throw problem;
      offline = true;
    }
    await untouched();
    if (!signal.aborted) draw();
    return offline ? 'offline' : 'settled';
  };
  // What is known already is shown at once, so the way back leads to the same place.
  if (questions.knownPast().list.length === 0) await load();
  draw();
  refreshing(load, signal)();
  return h('section', { class: 'history' },
    h('h1', {}, 'Minulé dotazy'),
    h('p', { class: 'hint' }, 'Po 30 dnech se smažou samy.'),
    list,
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, told.element, h('a', { class: 'button', href: '#/' }, 'Zpět na dnešek')));
}
