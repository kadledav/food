// Editing what a meal consists of. The values follow the grams until they are
// rewritten by hand.

import { ApiError } from './api.js';
import { basicFood, pieceOf } from './basic-foods.js';
import { cancel, fill, h, icon, sheet } from './dom.js';
import { amount, field, numberOf } from './form.js';
import { kcal, measure, typed } from './format.js';
import { COUNTED, DETAILS, detailsOf } from './nutrients.js';
import { doubtsNote, eatenFat, mostFat } from './parts.js';

/** In the order of a label. */
const VALUES = [
  ['kcal', 'Energie (kcal)', 'energii'],
  ['fat', 'Tuky (g)', 'tuky'],
  ['saturated_fat', 'Z toho nasycené (g)', 'nasycené tuky'],
  ['carbs', 'Sacharidy (g)', 'sacharidy'],
  ['sugars', 'Z toho cukry (g)', 'cukry'],
  ['fiber', 'Vláknina (g)', 'vlákninu'],
  ['protein', 'Bílkoviny (g)', 'bílkoviny'],
  ['salt', 'Sůl (g)', 'sůl'],
];
/** [a detail, what it is a part of] */
const PARTS = [['saturated_fat', 'fat'], ['sugars', 'carbs']];
/** Without these a value would be only a guess. */
const NEEDED = ['kcal', 'fat'];

/** NaN for what is not filled in, null for a detail that nobody knows. */
const valuesOf = ({ kcal: energy, protein, carbs, fat, fat_high: high, fiber, ...others }) => ({
  ...Object.fromEntries(Object.entries({ kcal: energy, protein, carbs, fat, fat_high: high ?? fat, fiber }).map(([name, value]) => [name, value ?? NaN])),
  ...detailsOf(others),
});

/** Salt is as fine as on a label. */
const digitsOf = (name) => (name === 'salt' ? 2 : 1);

/** The same for only some of them, as they were kept. */
const valuesWritten = (some) => Object.fromEntries(Object.entries(some ?? {}).map(([name, value]) => [name, value ?? (DETAILS.includes(name) ? null : NaN)]));

/** From ten grams up in whole ones: a tenth of a gram there is only from counting. */
const wholeGrams = (value) => (value >= 10 ? Math.round(value) : value);

let fieldCount = 0;
/** The same field stands in the page many times. */
const fieldNumber = () => { fieldCount += 1; return fieldCount; };

/**
 * Fields for the values, of a portion or of 100 g. `changed` gets the name of
 * the one. The details of a label may stay empty: then they are null. `doubted` {name: hint} are those that nobody may take as they are:
 * they start empty and have to be filled in.
 */
export function valueFields(values, changed = () => {}, doubted = {}) {
  const inputs = Object.fromEntries(VALUES.map(([name]) => [name, amount(null, name in doubted ? NaN : values[name], {
    unit: name === 'kcal' ? 'kcal' : 'g', digits: digitsOf(name), ...(DETAILS.includes(name) && { placeholder: 'neví se' }),
  })]));
  const get = (name) => (inputs[name].value.trim() !== '' || NEEDED.includes(name) || name in doubted ? numberOf(inputs[name]) : DETAILS.includes(name) ? null : 0);
  /** What the person has written themselves. */
  const written = new Set();
  for (const [name] of VALUES) inputs[name].addEventListener('input', () => {
    written.add(name);
    changed(name);
  });
  // Who writes less fat than was the saturated one, need not put that right too: it was said about something else.
  for (const [part, name] of PARTS) inputs[name].addEventListener('change', () => {
    if (written.has(part) || !(get(part) > get(name))) return;
    inputs[part].value = '';
    changed(part);
  });
  return {
    element: h('div', { class: 'pair food-values' }, VALUES.map(([name, label]) => {
      inputs[name].id = `value-${name}-${fieldNumber()}`;
      return field(label, inputs[name], doubted[name]);
    })),
    show: (fresh) => { for (const [name] of VALUES) if (inputs[name] !== document.activeElement) inputs[name].value = Number.isFinite(fresh[name]) ? typed(fresh[name], digitsOf(name)) : ''; },
    /** What one of them says now, NaN when it is no number, null when nobody knows a detail. */
    get,
    /** {name: text} as they are typed, to be put back later. */
    typed: () => Object.fromEntries(VALUES.map(([name]) => [name, inputs[name].value])),
    retype: (texts) => { for (const [name] of VALUES) inputs[name].value = texts[name] ?? ''; },
    /** Throws an ApiError when one of them makes no sense. */
    read: (whose) => Object.fromEntries(VALUES.map(([name, , said]) => {
      const value = get(name);
      if (value !== null && !(value >= 0)) {
        inputs[name].focus();
        throw new ApiError(`${whose}: ${said} zadej jako číslo.`, 422);
      }
      return [name, value];
    })),
  };
}
/** The server takes no more of one food. */
const MOST_GRAMS = 5000;
/** Such parts of a piece are written back when only the grams are known. */
const HALF = 0.5;
/**
 * How many pieces of so many grams, `each` of one: another way to write the grams, which stay what counts. `weigh` gets
 * the grams of what is typed here, `settle` is called when it is done. `show(size)` says how many pieces the grams are,
 * nothing when they are no whole pieces nor halves. `check(title)` throws an ApiError when what stands here is no amount.
 */
function piecesField(each, { weigh, settle }) {
  const count = amount(`item-pieces-${fieldNumber()}`, NaN, { unit: 'pieces', 'aria-label': `Kusy, jeden má ${each}\u00a0g` });
  const most = Math.floor(MOST_GRAMS / each);
  const isAmount = () => numberOf(count) > 0 && numberOf(count) <= most;
  let grams = NaN;
  const show = (size) => {
    grams = size;
    const near = Math.round(size / each / HALF) * HALF;
    const isWhole = near > 0 && Math.abs(wholeGrams(near * each) - wholeGrams(size)) < 0.05;
    if (count !== document.activeElement) count.value = isWhole ? typed(near) : '';
  };
  count.addEventListener('input', () => {
    if (!isAmount()) return;
    const size = wholeGrams(Math.round(numberOf(count) * each * 10) / 10);
    if (!(size > 0)) return;
    grams = size;
    weigh(size);
  });
  count.addEventListener('change', settle);
  const isEmpty = () => count.value.trim() === '';
  // An empty one only says nothing. What is no amount stays to be put right: the grams do not say it.
  count.addEventListener('blur', () => { if (isEmpty() || isAmount()) show(grams); });
  const element = h('span', { class: 'item-pieces' }, count, h('span', { 'aria-hidden': 'true' }, `ks po ${each}\u00a0g`));
  return {
    element,
    show,
    check: (title) => {
      if (element.hidden || isEmpty() || isAmount()) return;
      count.focus();
      throw new ApiError(`${title}: ${numberOf(count) > most ? `kusů může být nejvýš ${most}` : 'kusy zadej jako číslo větší než nula'}.`, 422);
    },
  };
}

/**
 * One food: {element, read, totals, flags, state}; `flags` null when nobody knows them; `item.weight` is what was typed as
 * its grams in a kept one, `item.unknown` the names of values that nobody knows:
 * these must not become a zero only because nothing was filled in. `item.doubts` {message}
 * say why its values may be wrong, until the energy and the fat are written by hand. Without
 * `item.grams` the values are of the whole food, whatever it weighs: no
 * weight that is filled in here changes them. `renamed` is called when it gets another name.
 * With `item.old` its values are those that the phone knew from before, whatever it is called now; `old` gives it
 * back with the names of what was `typed`. Who has written the energy and the fat, has written all of it.
 */
function itemRow(item, { changed, renamed, remove, open }) {
  const name = h('input', { id: `item-name-${fieldNumber()}`, value: item.name, maxlength: 100, autocomplete: 'off', 'aria-label': 'Název' });
  const written = item.grams >= 10 ? String(wholeGrams(item.grams)) : null;
  const weight = amount(`item-grams-${fieldNumber()}`, written === null ? item.grams : Number(written), { unit: item.unit === 'ml' ? null : 'g' });
  /** The exact weight, until another one is written. */
  const size = () => (weight.value === written ? item.grams : numberOf(weight));
  /** For how many grams the values were said, null for the whole food. */
  let base = { grams: item.grams, values: valuesOf(item) };
  /** What was written while there was no amount: it is of the one that comes, whatever that is. */
  let fixed = valuesWritten(item.fixed);
  /** Of an own food: the server counts its values itself until they are rewritten. */
  let food = item.food_id ?? null;
  /** Goes back as it came: the server knows whether the values are still those of the package. */
  const origin = Object.fromEntries(['unit', 'source', 'code'].filter((name) => item[name] != null).map((name) => [name, item[name]]));
  /** The added fat of the meal, until it is changed here: then it is food as any other. */
  let isAdded = item.added === true;
  const added = () => (isAdded && size() === item.grams && name.value.trim() === item.name ? { added: true } : {});
  /** What is known about it, until it becomes something else here. */
  let known = item.flags ?? (isAdded ? [] : basicFood(item)?.flags) ?? null;
  const isRenamed = () => name.value.trim() !== item.name.trim();
  const flags = () => (isRenamed() ? null : known);
  const inMillilitres = item.unit === 'ml';

  const totals = () => {
    const share = base.grams === null ? 1 : size() / base.grams;
    const all = { ...Object.fromEntries(Object.entries(base.values).map(([key, value]) => [key, value === null ? null : value * share])), ...fixed };
    // A part that was said about more than is written now is not known any more, as in `valueFields`.
    for (const [part, name] of PARTS) if (name in fixed && !(part in fixed) && all[part] > all[name]) all[part] = null;
    return all;
  };
  /** Where the values came from, null when that is no question any more. */
  let old = item.old ?? null;
  const typedNow = new Set(old?.typed);
  const areTheirs = () => NEEDED.every((which) => typedNow.has(which));
  const oldNow = () => {
    if (!old) return null;
    if (areTheirs()) for (const one of ['grams', 'unit', ...COUNTED, ...DETAILS]) typedNow.add(one);
    return { ...old, typed: [...typedNow] };
  };
  let doubts = item.doubts ?? [];
  const warning = doubtsNote(doubts);
  const rewritten = new Set();
  /** From now on all values follow the amount, if there is any. */
  const settle = () => {
    if (Object.keys(fixed).length === 0 || (base.grams !== null && !(size() > 0))) return;
    base = { grams: base.grams === null ? null : size(), values: totals() };
    fixed = {};
  };
  const values = valueFields(item, (which) => {
    rewritten.add(which);
    typedNow.add(which);
    if (which === 'fat') typedNow.add('fat_high');
    if (NEEDED.every((name) => rewritten.has(name))) {
      doubts = [];
      warning?.remove();
    }
    const value = values.get(which);
    // Who writes the fat, knows it.
    fixed = { ...fixed, [which]: value, ...(which === 'fat' && { fat_high: value }) };
    settle();
    food = null;
    isAdded = false;
    known = null;
    draw();
  }, Object.fromEntries((item.unknown ?? []).map((name) => [name, 'Neví se. Zadej aspoň odhad.'])));
  if (item.weight !== undefined) {
    weight.value = item.weight;
    // Nobody is in the field any more.
    settle();
    values.show(totals());
  }
  const said = h('span', {});
  const detail = h('div', { hidden: !open }, values.element);
  const toggle = h('button', { type: 'button', class: 'link', 'aria-expanded': String(open), onclick: () => {
    detail.hidden = !detail.hidden;
    toggle.setAttribute('aria-expanded', String(!detail.hidden));
  } }, 'Hodnoty', icon('open'));
  const draw = () => {
    const { kcal: energy, fat, fat_high: high } = totals();
    said.textContent = Number.isFinite(energy) && Number.isFinite(fat) ? `${kcal(energy)}, ${mostFat({ fat, fat_high: high })} tuku` : size() > 0 ? 'Doplň hodnoty' : 'Zadej množství';
    changed();
  };
  const weighed = () => {
    typedNow.add('grams');
    values.show(totals());
    pieces?.show(size());
    draw();
  };
  weight.addEventListener('input', weighed);
  // Not sooner: the first digit is no amount yet.
  weight.addEventListener('change', settle);
  const each = pieceOf(item);
  const pieces = each === null ? null : piecesField(each, { weigh: (grams) => { weight.value = typed(grams); weighed(); }, settle });
  pieces?.show(size());
  name.addEventListener('input', () => {
    // Of other food nobody knows what one weighs.
    if (pieces) pieces.element.hidden = isRenamed();
    renamed();
  });
  const element = h('li', { class: 'item-edit' },
    h('div', { class: 'item-line' }, name,
      h('button', { type: 'button', class: 'icon-only', 'aria-label': `Odebrat ${item.name || 'položku'}`, onclick: remove }, icon('remove'))),
    h('div', { class: 'item-line' },
      h('span', { class: 'item-grams' }, weight, h('span', { 'aria-hidden': 'true' }, inMillilitres ? 'ml' : 'g')),
      pieces?.element,
      h('span', { class: 'item-said' }, said, toggle)),
    warning,
    detail);
  weight.setAttribute('aria-label', inMillilitres ? 'Mililitry' : 'Gramy');
  // Not before the row is in the list, which `changed` sums up.
  queueMicrotask(draw);
  return {
    element,
    totals,
    flags,
    isRenamed,
    name: () => name.value.trim(),
    size,
    old: oldNow,
    areTheirs,
    confirm: () => { old = null; },
    /** As it is written, to go on with later. */
    state: () => ({
      name: name.value, ...base.values, grams: base.grams, weight: weight.value, food_id: food, flags: flags(), ...origin, ...added(),
      ...(item.better && { better: item.better }), ...(oldNow() && { old: oldNow() }), ...(doubts.length > 0 && { doubts }),
      ...(Object.keys(fixed).length > 0 && { fixed }),
      ...(item.unknown && { unknown: item.unknown.filter((name) => !Number.isFinite({ ...base.values, ...fixed }[name])) }),
    }),
    focus: () => (item.name ? weight : name).focus(),
    /** As the server takes it; throws an ApiError when something is missing. */
    read: () => {
      const title = name.value.trim();
      if (!title) {
        name.focus();
        throw new ApiError('Každá položka potřebuje název.', 422);
      }
      pieces?.check(title);
      const grams = size();
      if (!(grams > 0)) {
        weight.focus();
        throw new ApiError(`${title}: ${inMillilitres ? 'mililitry' : 'gramy'} zadej jako číslo větší než nula.`, 422);
      }
      if (food !== null && title === item.name) return { food_id: food, grams };
      const exact = totals();
      if (Object.values(exact).every((value) => value >= 0)) return { name: title, grams, ...exact, ...origin, ...added(), ...(flags() && !isAdded && { flags: flags() }) };
      // Something is not filled in, or makes no sense.
      if (detail.hidden) toggle.click();
      const filled = values.read(title);
      return { name: title, grams, ...filled, fat_high: Math.max(exact.fat_high || 0, filled.fat), ...origin };
    },
  };
}

/**
 * The list of foods with a sum. `offers(text)` are what can be added: [{name, grams,
 * …values, flags, food_id?, about}]. `added` gets the flags of what is other food than before, one that was
 * added or renamed, null when nobody knows them; `redrawn` is called after each change,
 * `isPartly` says whether there is food that is not in the sum.
 * `productsUnder(pick, signal)` makes what looks for more of them elsewhere, {element, follow}: `follow(text)`
 * gets what is typed, `pick` takes a food as from `offers`, and `signal` ends with the sheet.
 * One with `better` has better values than its own to be offered: `offer(item,
 * settle)` draws that. Returns {element, read, state, names, flags, changed, isAnother,
 * choose, complete, put, redraw, parts, unconfirmed}, `state` gives `items` for later.
 */
export function itemsField(items, { offers, added, redrawn = () => {}, isPartly = () => false, offer = null, productsUnder = () => null }) {
  const list = h('ul', { class: 'items-edit' });
  const sum = h('p', { class: 'items-sum', role: 'status' });
  let rows = [];
  let touched = false;
  /** Is there more or less of something now? What was only filled in was there before. */
  let isAnother = false;
  /** Rows of what only got its values. */
  const filledIn = new Set();
  /** What was in it from the beginning, also when it only got other values. */
  const first = new Set();
  /** What all of it has, null when something is not filled in. */
  const totals = () => {
    const all = rows.map((row) => row.totals());
    const total = (key) => all.reduce((before, one) => before + one[key], 0);
    const [energy, fat, high] = ['kcal', 'fat', 'fat_high'].map(total);
    return [energy, fat, high].every(Number.isFinite) ? { kcal: energy, fat, fat_high: high } : null;
  };
  const draw = () => {
    const known = totals();
    fill(sum, rows.length > 0 && (known ? ['Celkem ', h('strong', {}, `${kcal(known.kcal)}, ${eatenFat(known, isPartly())} tuku`)] : 'Celkem: něco ještě chybí'));
    redrawn();
  };
  /** `place` is the row that it replaces. */
  const add = (item, open, place = null) => {
    const row = itemRow(item, {
      open,
      changed: draw,
      renamed: () => { if (row.isRenamed()) added(null); },
      remove: () => {
        touched = true;
        isAnother = true;
        rows = rows.filter((one) => one !== row);
        row.element.remove();
        draw();
      },
    });
    if (place) {
      rows = rows.map((one) => (one === place ? row : one));
      place.element.replaceWith(row.element);
      // Under another name it is other food, whatever its values are.
      if (first.has(place) && !place.isRenamed()) first.add(row);
    } else {
      rows.push(row);
      list.append(row.element);
    }
    if (offer && item.better) {
      row.element.append(offer(item, (isBetter) => {
        touched = true;
        add(isBetter ? item.better.item : { ...row.state(), better: undefined }, false, row);
      }));
    }
    return row;
  };
  items.forEach((item) => add(item, item.unknown?.length > 0));
  for (const row of rows) first.add(row);
  list.addEventListener('input', ({ target }) => {
    touched = true;
    if (![...filledIn].some((row) => row.element.contains(target))) isAnother = true;
  }, { capture: true });

  /** Puts in what the person has chosen, a `blank` one to be filled in. */
  const put = (chosen, wasThere = false) => {
    touched = true;
    const row = add(chosen, chosen.blank === true || chosen.unknown?.length > 0);
    if (wasThere) {
      filledIn.add(row);
      first.add(row);
    } else isAnother = true;
    row.element.scrollIntoView({ block: 'center' });
    row.focus();
    added(row.flags());
  };
  /** What is known about it now was not known when the rest was said about the meal. */
  const replace = (row, item) => {
    touched = true;
    const fresh = add(item, false, row);
    first.delete(fresh);
    added(fresh.flags());
    draw();
  };
  /** `wanted` is what to look for, `wasThere` that it is no other food. Resolves to whether something was added. */
  const choose = (wanted = '', wasThere = false) => {
    let chosen = null;
    const closed = new AbortController();
    return sheet('Přidat', (close) => {
      const products = productsUnder((item) => pick(item), closed.signal);
      const search = h('input', { type: 'search', id: 'add-search', autocomplete: 'off', enterkeyhint: 'done', placeholder: 'třeba: rohlík', value: wanted });
      const found = h('ul', {});
      const pick = (item) => { chosen = item; close(); };
      const show = () => {
        const text = search.value.trim();
        products?.follow(text);
        fill(found,
          offers(text).map((item) => h('li', {}, h('button', { type: 'button', class: 'offer', onclick: () => pick(item) },
            h('strong', {}, item.name), h('small', {}, item.about)))));
      };
      search.addEventListener('input', show);
      show();
      return [
        field('Hledat', search),
        h('div', { class: 'offers' }, products?.element, found),
        h('button', { type: 'button', class: 'primary', onclick: () => pick({ name: search.value.trim(), grams: 100, blank: true }) }, 'Nová položka'),
        cancel(close),
      ];
    }).then(() => {
      closed.abort();
      if (chosen) put(chosen, wasThere);
      return chosen !== null;
    });
  };
  /** For one of which only the name is known: from the foods if there is such, else by hand. Resolves as `choose`. */
  const complete = async (name) => {
    if (offers(name).length > 0) return choose(name, true);
    put({ name, grams: 100, blank: true }, true);
    return true;
  };

  return {
    element: h('div', { class: 'items-field' }, list, sum, h('button', { type: 'button', onclick: () => choose() }, 'Přidat položku')),
    read: () => {
      if (rows.length === 0) throw new ApiError('Přidej aspoň jednu položku.', 422);
      return rows.map((row) => row.read());
    },
    state: () => rows.map((row) => row.state()),
    names: () => rows.map((row) => row.name()),
    /** Flags of each one, null for unknown ones; `added` only of those that were not there at first, at least not under this name. */
    flags: ({ added: isOnlyAdded = false } = {}) => rows.filter((row) => !isOnlyAdded || !first.has(row) || row.isRenamed()).map((row) => row.flags()),
    changed: () => touched,
    isAnother: () => isAnother,
    choose,
    complete,
    put,
    redraw: draw,
    /**
     * Those that the phone knew from before: [{old, here, areTheirs, leave, take, takeFlags}]. `here` is what it is now,
     * `areTheirs` that the person has written its values. The rest settles it: as it is, with what the
     * diary has instead, or only with its flags.
     */
    unconfirmed: () => rows.filter((row) => row.old()).map((row) => ({
      old: row.old(),
      here: { grams: row.size(), unit: row.old().unit, ...row.totals() },
      areTheirs: row.areTheirs(),
      leave: () => { row.confirm(); draw(); },
      take: (fresh) => replace(row, { ...fresh, name: row.name(), ...(row.old().typed.includes('grams') && { weight: row.state().weight }) }),
      takeFlags: (flags) => replace(row, { ...row.state(), old: undefined, flags }),
    })),
    /** What each one has: [{name, …values}], NaN for what is not filled in. */
    parts: () => rows.map((row) => ({ name: row.name(), ...row.totals() })),
  };
}
