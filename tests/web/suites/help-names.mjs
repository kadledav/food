// The help may name only what really stands on some screen: a button that is
// called otherwise now, or is gone, must not stay in it silently. No browser is
// needed for that, only the texts of the pages.

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

import { ADDED } from '../../../web/js/help/added.js';
import { GROUPS, STEPS } from '../../../web/js/help/buttons.js';
import { ANSWERS, SOURCES } from '../../../web/js/help/inside.js';
import { monthly, monthlyCosts } from '../../../web/js/help/spending.js';

/**
 * Names that come only with other branches of 0.9.0. As soon as a screen has
 * one, it has to go from here; at the release the list is empty.
 */
const NOT_YET = [];

const WEB = path.join(import.meta.dirname, '../../../web/js');
const spaced = (text) => text.replaceAll('\u00a0', ' ');

/** Every text that the pages have, without the help itself. */
function textsOfPages() {
  const files = fs.readdirSync(WEB, { recursive: true }).filter((file) => file.endsWith('.js') && !/^help\/|^views\/help\.js$|^basic-foods-list\.js$/.test(file));
  assert.ok(files.length > 50);
  const texts = new Set();
  for (const file of files) {
    const code = fs.readFileSync(path.join(WEB, file), 'utf8').replace(/\/\*.*?\*\//gs, '').replace(/^\s*\/\/.*$/gm, '');
    for (const [, text] of code.matchAll(/'((?:[^'\\\n]|\\.)*)'/g)) texts.add(spaced(text.replaceAll('\\u00a0', ' ')));
  }
  return texts;
}

/** What the server says that analyses cost: by the default, all by one model, each kind of work by another, and when it does not know. */
const COSTS = [[600, 600, 11_000], [600, 600, 600], [11_000, 600, 600], [600, 600, null]].map(([meal, others, precise]) => ({ meal, label: others, dishes: others, recipe: others, precise }));
const allCosts = [...COSTS, null].map((costs) => monthlyCosts({ limit: 30, costs }));

/** Everything that the help can say, whatever is on or off. */
function sayings() {
  const kinds = [true, false].flatMap((analyses) => [true, false].flatMap((diet) => [true, false].flatMap((products) =>
    [undefined, 'also', 'only'].flatMap((google) => [true, false].map((isSameAgain) => (
      { analyses, diet, products, google, isOff: !analyses, isSameAgain, isStrongerAgain: !isSameAgain, admin: true, limit: 30, today: '2026-03-01' }))))));
  const names = new Set();
  const texts = new Set();
  const add = (what, at) => {
    const text = typeof what === 'function' ? what(at) : what;
    if (typeof text === 'string') texts.add(text);
  };
  const items = [...GROUPS.flatMap((group) => group.items), ...Object.values(ADDED).flat(), ...ANSWERS];
  for (const { name } of items) if (name) names.add(name);
  for (const at of kinds) {
    for (const { say } of items) for (const one of say) add(one, at);
    for (const [, how] of STEPS(at)) add(how, at);
    for (const { about, does, sent = [], never, money, limit, offline } of SOURCES) for (const one of [about, ...does, ...sent, never, money, limit, offline]) add(one, at);
  }
  for (const { about, say } of allCosts) for (const one of [about, ...say]) texts.add(one);
  for (const text of texts) {
    const parts = text.split('*');
    assert.equal(parts.length % 2, 1, `a star is missing in: ${text}`);
    parts.forEach((part, index) => { if (index % 2) names.add(part); });
  }
  return { names, texts };
}

let failed = 0;
const test = (name, body) => {
  try {
    body();
    console.log(`ok    ${name}`);
  } catch (error) {
    failed += 1;
    console.log(`FAIL  ${name}\n${String(error.message).replace(/^/gm, '      ')}`);
  }
};

const onScreens = textsOfPages();
const { names, texts } = sayings();

test('every name in the help stands on some screen', () => {
  assert.ok(names.size > 60, `only ${names.size} names`);
  assert.deepEqual([...names].filter((name) => !onScreens.has(name) && !NOT_YET.includes(name)), []);
});

test('nothing is excused that is there already, or that the help does not say', () => {
  assert.deepEqual(NOT_YET.filter((name) => onScreens.has(name)), [], 'take these out of NOT_YET');
  assert.deepEqual(NOT_YET.filter((name) => !names.has(name)), []);
});

test('each group of the additions exists, and no two items have the same name', () => {
  assert.deepEqual(Object.keys(ADDED).filter((id) => !GROUPS.some((group) => group.id === id)), []);
  const all = [...GROUPS.flatMap(({ items }) => items), ...Object.values(ADDED).flat(), ...SOURCES, ...ANSWERS].map(({ name, title }) => name ?? title);
  assert.deepEqual(all.filter((name, index) => all.indexOf(name) !== index), []);
});

test('the spending follows from what the server says that an analysis costs', () => {
  const rows = (limit, cost) => monthly(limit, cost).map(([count, price]) => [count, spaced(price)]);
  assert.deepEqual(rows(30, 600), [[3, '0,05 $'], [5, '0,09 $'], [10, '0,18 $'], [30, '0,54 $']]);
  assert.deepEqual(rows(5, 20_000), [[3, '1,80 $'], [5, '3,00 $']]);
  assert.deepEqual(rows(3, 10), [[3, 'méně než 0,01 $']]);
  const [usual, same, own, unknownPrecise, unknown] = allCosts.map(({ about, rows: all, say }) => ({ about: spaced(about), count: all.length, say: spaced(say.join(' ')) }));
  assert.match(usual.about, /vyjde na necelou desetinu amerického centu\.$/);
  assert.match(usual.say, /Zkusit přesněji\* je dražší: 10× za měsíc stojí asi 0,11 \$\./);
  assert.match(usual.say, /Jako fotka se počítá i \*Můžu tohle\?\*/);
  assert.match(same.say, /Zkusit přesněji\* stojí stejně\./);
  assert.match(own.about, /vyjde asi na 1,1 amerického centu\.$/);
  assert.match(own.say, /můžou stát jinak.*Zkusit přesněji\* stojí míň\./);
  assert.doesNotMatch(unknownPrecise.say, /Zkusit přesněji/);
  assert.deepEqual([unknown.count, /amerického/.test(unknown.about), /Zkusit přesněji|Jako fotka/.test(unknown.say)], [0, false, false]);
});

test('sentences are short and are sentences', () => {
  for (const text of texts) for (const sentence of text.split(/[.?!:]\s/)) assert.ok(sentence.length <= 170, `${sentence.length} characters: ${sentence}`);
});

if (failed) process.exitCode = 1;
