// The help: found from the settings and from "Jinak", searched, without a
// signal, only about what the person has, and with a film where there is one.
// That the names in it are right is in help-names.mjs.

import assert from 'node:assert/strict';

import { until } from '../lib/time.mjs';
import { engine, start } from '../lib/world.mjs';

const { page, context, network, test, end, api, changeProfile, go, goAnew, fresh, button, link, text, reads, settled, onAnotherPhone, newPhone } = await start({
  serviceWorkers: 'allow',
  beforeEach: async () => {
    network.rewrite = null;
    await changeProfile({ diet: { enabled: true, limits: { meal: 15, day: 50 } } });
  },
});

const search = page.getByLabel('Hledat v nápovědě');
const item = (name) => page.locator('details[data-item]').filter({ has: page.locator('summary').getByText(name, { exact: true }) });
const isOpen = (name) => item(name).evaluate((one) => one.open);
/** All that is in the help, closed or not. */
const everything = () => page.locator('.help-page').evaluate((one) => one.textContent.replaceAll('\u00a0', ' '));
/** The help as if the server had answered so. */
const helpWith = async (change) => {
  network.rewrite = (path, body) => (path.startsWith('/api/session') ? JSON.stringify(change(JSON.parse(body))) : null);
  await fresh();
  await go('/napoveda');
  return everything();
};

await test('it is in the settings and in "Jinak", and nowhere opens by itself', async () => {
  await fresh();
  assert.equal(await page.locator('.help-page').count(), 0);
  await go('/nastaveni');
  await link('Otevřít nápovědu').click();
  await page.getByRole('heading', { name: 'Nápověda', level: 1 }).waitFor();
  await link('Zpět na den').click();
  await button('Jinak').click();
  await page.locator('dialog').getByRole('link', { name: 'Nápověda' }).click();
  await page.getByRole('heading', { name: 'Začni tady' }).waitFor();
  await until(async () => assert.equal(await page.locator('dialog').count(), 0));
});

await test('its parts are headings, and the buttons at the top go to them', async () => {
  await goAnew('/napoveda');
  assert.deepEqual(await page.locator('.help-page h1, .help-page h2').allInnerTexts(), ['Nápověda', 'Začni tady', 'Krátká ukázka', 'Co dělá které tlačítko', 'Jak to funguje uvnitř']);
  assert.ok(await page.locator('.help-page h3').count() > 10);
  for (const name of ['Co dělá které tlačítko', 'Jak to funguje uvnitř']) {
    await button(name).click();
    const top = await page.getByRole('heading', { name }).evaluate((one) => [document.activeElement === one, one.getBoundingClientRect().top]);
    assert.ok(top[0] && top[1] >= 0 && top[1] < 200, `${name}: ${top}`);
    assert.match(page.url(), /#\/napoveda$/);
  }
});

await test('the search does not need diacritics and gives the named item first', async () => {
  await goAnew('/napoveda');
  await search.fill('muzu tohle');
  await until(async () => assert.equal(await page.locator('.help-page summary:visible').first().innerText(), 'Můžu tohle?'));
  assert.equal(await isOpen('Můžu tohle?').catch(() => page.locator('.help-page .panel:visible details').first().evaluate((one) => one.open)), true);
  assert.equal(await page.getByRole('heading', { name: 'Začni tady' }).isVisible(), false);
  assert.match(await page.locator('.help-page [role=status]').first().innerText(), /^Nalezeno: \d+$/);
  await search.fill('xyzzy');
  await reads(/Nic takového tu není\. Zkus jiné slovo\./);
  await search.fill('');
  await page.getByRole('heading', { name: 'Začni tady' }).waitFor();
});

await test('the words that people look for lead to the answer', async () => {
  await goAnew('/napoveda');
  for (const [typed, found] of [['plocha', 'Dát aplikaci na plochu'], ['instalace', 'Dát aplikaci na plochu'], ['zapomenuté heslo', 'Zapomenuté heslo'], ['zapomněl jsem heslo', 'Zapomenuté heslo'], ['změnit heslo', 'Změnit heslo'],
    ['smazat účet', 'Jak smazat účet'], ['jak začít', 'Začni tady'], ['základní potraviny', 'Telefon sám'], ['jiné množství', 'Znovu']]) {
    await search.fill(typed);
    await until(async () => assert.equal(await page.locator('.help-page summary:visible').first().innerText(), found, typed));
  }
});

await test('a refused meal: the fat only with the diet', async () => {
  assert.match(await helpWith((state) => state), /nepočítá se, takže ve skutečnosti zbývá míň tuku, než vidíš\./);
  await changeProfile({ diet: { enabled: false, limits: { meal: 15, day: 50 } } });
  assert.match(await helpWith((state) => state), /takže součet dne je ve skutečnosti vyšší, než vidíš\./);
});

await test('the way back leads to what was read', async () => {
  await goAnew('/napoveda');
  await item('Znovu').locator('summary').click();
  await link('Otevřít Znovu').click();
  await page.getByRole('heading', { name: 'Znovu', level: 1 }).waitFor();
  await page.goBack();
  await page.getByRole('heading', { name: 'Začni tady' }).waitFor();
  assert.equal(await isOpen('Znovu'), true);
  assert.ok(await page.evaluate(() => scrollY) > 300);
  await search.fill('recept');
  await link('Otevřít nový recept').first().click();
  await page.waitForURL(/recept\/novy/);
  await page.goBack();
  await until(async () => assert.equal(await search.inputValue(), 'recept'));
});

await test('every link opens the place that it speaks of', async () => {
  await helpWith((session) => ({ ...session, google: 'also', user: { ...session.user, role: 'admin' } }));
  const addresses = await page.locator('.help-page .fold a').evaluateAll((all) => [...new Set(all.map((one) => one.getAttribute('href')))]);
  assert.ok(addresses.length > 12);
  for (const address of addresses.filter((one) => one !== '#/')) {
    await go(address.slice(1));
    // An address that nobody knows shows the day.
    assert.equal(await page.locator('.left').count(), 0, address);
    assert.ok(await page.locator('#screen h1').count() > 0, address);
  }
});

await test('it opens without a signal', async () => {
  await fresh();
  await page.evaluate(() => navigator.serviceWorker.ready);
  await go('/napoveda');
  await context.setOffline(true);
  network.down = true;
  await page.reload();
  await page.getByRole('heading', { name: 'Začni tady' }).waitFor();
  await search.fill('sul');
  await reads(/Výživové hodnoty/);
});

/** A heading that nothing stands under. */
const noEmptyGroup = async () => {
  const empty = await page.locator('.help-page section.panel').evaluateAll((all) => all.filter((one) => one.children.length < 2).map((one) => one.textContent));
  assert.deepEqual(empty, []);
  assert.equal(await page.getByRole('heading', { name: 'Zeptat se před jídlem' }).count(), 0);
};

await test('nothing about what is off or belongs to somebody else', async () => {
  // Without the film: its photos come from Google Research, and Google is looked for here.
  const person = (state) => ({ ...state, help_video: null, user: { ...state.user, role: 'user' } });
  const session = await helpWith(person);
  for (const there of [/Open Food Facts/, /Umělá inteligence/, /Radši ne/, /Zkusit přesněji/]) assert.match(session, there);
  for (const other of [/Googl/, /Spravovat účty/, /Jen pro správce/]) assert.doesNotMatch(session, other);

  // Nothing more thorough is promised where the same model does it again.
  assert.match(session, /ještě jednou, obvykle silnějším modelem/);
  const nothingMore = await helpWith((state) => ({ ...person(state), analyses: { ...state.analyses, thorough: {} } }));
  assert.match(nothingMore, /přesnější být nemusí/);
  // The same model with more effort is more thorough, but nobody has measured that it is more accurate.
  const moreEffort = await helpWith((state) => ({ ...person(state), analyses: { ...state.analyses, thorough: { meal: 'effort' } } }));
  assert.match(moreEffort, /ještě jednou, obvykle důkladněji/);
  assert.doesNotMatch(moreEffort, /ilnější model, jaký|silnějším modelem/);
  assert.doesNotMatch(nothingMore, /silnějším modelem/);
  assert.match(session, /chyběla výchozímu modelu v průměru asi čtvrtina\.\s*Silnější model, jaký používá Zkusit přesněji/);
  assert.doesNotMatch(nothingMore, /Silnější model, jaký/);

  // The costs are those of the models of the account, and none when nobody knows them.
  assert.match(session, /necelou desetinu amerického centu/);
  const dear = await helpWith((state) => ({ ...person(state), analyses: { ...state.analyses, costs: { ...state.analyses.costs, meal: 24_000 } } }));
  assert.match(dear, /asi na 2,4 amerického centu/);
  assert.equal((await page.locator('.monthly tbody td').first().textContent()).replaceAll('\u00a0', ' '), '2,16 $');
  const unknown = await helpWith((state) => ({ ...person(state), analyses: { ...state.analyses, costs: null } }));
  assert.doesNotMatch(unknown, /amerického centu/);
  assert.equal(await page.locator('.monthly table').count(), 0);

  // The table ends at the limit of the person.
  await helpWith((state) => ({ ...person(state), analyses: { ...state.analyses, limit: 7 } }));
  assert.deepEqual(await page.locator('.monthly tbody th').evaluateAll((all) => all.map((one) => one.firstChild.data)), ['3', '5', '7']);
  // An administrator has set it to none.
  const switchedOff = await helpWith((state) => ({ ...person(state), analyses: { ...state.analyses, limit: 0 } }));
  assert.equal(await page.locator('.monthly').count(), 0);
  assert.match(switchedOff, /má tvůj účet vypnuté/);
  assert.doesNotMatch(switchedOff, /Claude|Můžu tohle|Jinak/);
  await noEmptyGroup();

  const withoutProducts = await helpWith((state) => ({ ...person(state), product_search: false }));
  assert.doesNotMatch(withoutProducts, /Open Food Facts|Hledat výrobky|Dotazy na internet/);

  const withoutAi = await helpWith((state) => ({ ...person(state), analyses: { ...state.analyses, available: false } }));
  assert.doesNotMatch(withoutAi, /Claude|Vyfotit jídlo|Zkusit přesněji|Můžu tohle|Jinak|rozbor/);
  assert.match(withoutAi, /Zapsat jídlo/);
  assert.doesNotMatch(withoutAi, /má tvůj účet vypnuté/);
  await noEmptyGroup();

  const ofAdmin = await helpWith((state) => ({ ...state, google: 'also', user: { ...state.user, role: 'admin' } }));
  assert.match(ofAdmin, /Spravovat účty.*účet Googlu/s);
  assert.match(ofAdmin, /může účtu nastavit nové heslo nebo přihlášení přes Google/);
  assert.match(session, /může účtu nastavit nové heslo a pak se do něj dostat/);
  const onlyGoogle = await helpWith((state) => ({ ...person(state), google: 'only' }));
  assert.match(onlyGoogle, /může účtu nastavit přihlášení přes Google a pak/);

  await changeProfile({ diet: { enabled: false, limits: { meal: 15, day: 50 } } });
  const withoutDiet = await helpWith((state) => state);
  assert.doesNotMatch(withoutDiet, /Radši ne|Moc tuku|Je v tom něco z tohohle|kostka másla/);
});

/** What the server says of a film. */
const FILM = { bytes: 8_400_000, photos: { name: 'Nutrition5k, Google Research', url: 'https://example.com/fotky', licence: 'CC BY 4.0', licence_url: 'https://example.com/licence' } };

await test('the film: only where there is one, and nothing of it before it is played', async () => {
  await helpWith((state) => ({ ...state, help_video: null }));
  assert.equal(await page.locator('video').count(), 0);
  assert.doesNotMatch(await everything(), /Co je ve videu|Fotky jídel ve videu/);
  await helpWith((state) => ({ ...state, help_video: FILM }));
  const player = page.locator('video');
  assert.deepEqual(await player.evaluate((one) => [one.preload, one.controls, one.autoplay, one.playsInline, one.paused]), ['none', true, false, true, true]);
  assert.match(await text('.help-page'), /Má 8 MB a načte se, až ho pustíš\./);
  await settled();
  assert.deepEqual(network.seen.filter((one) => one.endsWith('.mp4')), []);
  await context.setOffline(true);
  await page.evaluate(() => dispatchEvent(new Event('offline')));
  await reads(/Bez signálu se video nepřehraje\./);
});

await test('the film says whose its photos are, and in words what is in it', async () => {
  network.rewrite = (path, body) => (path.startsWith('/api/session') ? JSON.stringify({ ...JSON.parse(body), help_video: FILM }) : null);
  // Without the service worker, past which WebKit lets no test answer.
  await onAnotherPhone({ serviceWorkers: 'block' }, async (page) => {
    await go('/napoveda', page);
    assert.match(await text('.help-page', page), /Fotky jídel ve videu \(oříznuté a zesvětlené\): Nutrition5k, Google Research, CC BY 4\.0/);
    const links = await page.locator('.credit a').evaluateAll((all) => all.map(({ href, target, rel }) => [href, target, rel]));
    assert.deepEqual(links, [[FILM.photos.url, '_blank', 'noopener'], [FILM.photos.licence_url, '_blank', 'noopener']]);

    const words = page.locator('details', { hasText: 'Co je ve videu, slovy' }).last();
    assert.equal(await words.evaluate((one) => one.open), false);
    const asked = [];
    page.on('request', (request) => { if (request.url().endsWith('.vtt')) asked.push(request.url()); });
    // Without the file one sentence stands there and the page goes on.
    await page.route('**/*.vtt', (route) => route.fulfill({ status: 404 }), { times: 1 });
    assert.deepEqual(asked, []);
    await words.locator('summary').click();
    await words.getByText('Slova k videu se nepodařilo načíst.').waitFor();
    assert.equal(await words.locator('li').count(), 0);
    await words.locator('summary').click();

    const captions = 'WEBVTT\r\nLanguage: cs\r\n\r\nNOTE nic pro lidi\r\n\r\n1\r\n00:00:00.000 --> 00:00:04.367\r\nKlepni na Vyfotit\r\na potvrď fotku.\r\n\r\n2\r\n00:00:04.367 --> 00:00:08.167\r\n<img src=x> je jen text.\r\n';
    await page.route('**/*.vtt', (route) => route.fulfill({ status: 200, contentType: 'text/vtt; charset=utf-8', body: captions }), { times: 1 });
    await words.locator('summary').click();
    await words.locator('li').first().waitFor();
    assert.deepEqual((await words.locator('li').allTextContents()).map((one) => one.replaceAll('\u00a0', ' ')), ['Klepni na Vyfotit a potvrď fotku.', '<img src=x> je jen text.']);
    assert.equal(await words.locator('img').count(), 0);
    // What was read once is not asked for again.
    await words.locator('summary').click();
    await words.locator('summary').click();
    assert.equal(asked.length, 2);
  });
});

await test('the film of this version plays by pieces, moves where one wants and does not stay in the phone', async () => {
  const { bytes } = (await api('GET', '/session')).help_video;
  network.rewrite = null;
  await fresh();
  await go('/napoveda');
  const player = page.locator('video');
  const words = page.locator('details', { hasText: 'Co je ve videu, slovy' }).last();
  await words.locator('summary').click();
  await until(async () => assert.ok(await words.locator('li').count() > 10));
  assert.match(await words.locator('li').first().innerText(), /vymyšlené/);

  // Whatever the player asks for, the server can give a piece.
  const piece = await context.request.get(`${network.url}/video/napoveda.mp4`, { headers: { Range: 'bytes=0-1' } });
  assert.deepEqual([piece.status(), piece.headers()['content-range'], (await piece.body()).length], [206, `bytes 0-1/${bytes}`, 2]);

  const answers = [];
  page.on('response', (answer) => { if (answer.url().endsWith('.mp4')) answers.push(answer); });
  await player.evaluate((one) => { one.play().catch(() => {}); });
  const refused = page.getByText('Video se nepodařilo přehrát');
  const isPlaying = () => player.evaluate((one) => one.currentTime > 0.2 && !one.paused);
  await until(async () => assert.ok(await isPlaying() || await refused.isVisible()));
  const plays = !await refused.isVisible();
  // What an iPhone has. Other systems may have no H.264, and then the page has said so.
  if (engine === 'webkit' && process.platform === 'darwin') assert.ok(plays);
  const got = await Promise.all(answers.map(async (answer) => {
    const { range } = await answer.request().allHeaders();
    const { 'content-range': part, 'content-length': length } = answer.headers();
    return { asked: range, status: answer.status(), part, length };
  }));
  const isRight = ({ asked, status, part, length }) => (asked
    ? status === 206 && part.endsWith(`/${bytes}`)
    : status === 200 && Number(length) === bytes);
  assert.ok(got.length > 0 && got.every(isRight), JSON.stringify(got));
  // WebKit on Linux starts with the whole film.
  if (engine === 'chromium' || process.platform === 'darwin') assert.ok(got.some(({ status }) => status === 206), JSON.stringify(got));
  if (plays) {
    const length = await player.evaluate((one) => one.duration);
    assert.ok(length > 90 && length < 125, String(length));
    await player.evaluate((one) => { one.currentTime = 100; });
    // It plays on from there. Its `readyState` says less: in WebKit on Linux it stays at 2 meanwhile.
    await until(async () => assert.ok(await player.evaluate((one) => !one.seeking && one.currentTime > 100.2)));
    await player.evaluate((one) => one.pause());
  }
  const kept = await page.evaluate(async () => {
    const all = await Promise.all((await caches.keys()).map(async (name) => (await caches.open(name)).keys()));
    return all.flat().map(({ url }) => new URL(url).pathname);
  });
  assert.ok(kept.includes('/video/napoveda.jpg') && kept.includes('/video/napoveda.vtt'), 'its picture and words are there without a signal');
  assert.ok(!kept.some((path) => path.endsWith('.mp4')));
});

await test('the login says who gives a new password, where there are passwords', async () => {
  const phone = await newPhone();
  const other = await phone.newPage();
  for (const [google, count] of [[undefined, 1], ['also', 1], ['only', 0]]) {
    network.rewrite = (path, body) => (path.startsWith('/api/session') ? JSON.stringify({ ...JSON.parse(body), google }) : null);
    await other.goto('about:blank');
    await other.goto(network.url);
    await other.getByRole('button', { name: /^Přihlásit/ }).first().waitFor();
    assert.equal(await other.getByText('Když ho zapomeneš, nové ti nastaví správce.').count(), count, String(google));
  }
  await phone.close();
});

await test('nothing sticks out at 320 px, with the text twice as large', async () => {
  await onAnotherPhone({ viewport: { width: 320, height: 568 }, serviceWorkers: 'block' }, async (other) => {
    await other.route('**/css/app.css', async (route) => {
      const answer = await route.fetch();
      route.fulfill({ response: answer, body: (await answer.text()).replace('font-size: 106.25%', 'font-size: 210%').replace('font: -apple-system-body;', '') });
    });
    await other.goto('about:blank');
    await other.goto(`${network.url}/#/napoveda`);
    await other.locator('.help-page').waitFor();
    const outside = () => other.evaluate(() => {
      for (const one of document.querySelectorAll('details')) one.open = true;
      return [...document.querySelectorAll('main *, dialog *')].filter((one) => one.getBoundingClientRect().width && one.getBoundingClientRect().right > 321 && !one.closest('svg, .strip')).map((one) => `${one.tagName}: ${one.textContent.slice(0, 40)}`);
    });
    assert.deepEqual(await outside(), []);
    await other.goto(`${network.url}/#/`);
    await button('Jinak', {}, other).click();
    await settled(other);
    assert.deepEqual(await outside(), []);
  });
});

await end();
