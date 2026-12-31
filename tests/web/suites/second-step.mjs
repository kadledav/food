// The second step of logging in: turning it on, logging in with a code, and
// what happens when an answer gets lost or the clock of the server is wrong.

import assert from 'node:assert/strict';

import { authenticator } from '../lib/authenticator.mjs';
import { until } from '../lib/time.mjs';
import { NAME, PASSWORD, start } from '../lib/world.mjs';

const { page, network, newPhone, test, end, api, settled, go, button, link, dialogButton, reads, text, logIn, logOut } = await start({
  serviceWorkers: 'allow',
});
const PATH = '/second-step';
/** A browser may send a request again by itself when its connection breaks. */
const SEVERAL = 9;
/** Everything secret that has been on the screen. */
const secrets = [];
/** Recovery codes that nobody said they have. */
const UNSEEN = /Zapnutý od .*Záložní kódy vznikly, ale nikdo nepotvrdil, že je má/;
let app;
let recovery;

const field = (name) => page.getByLabel(name, { exact: true });
const summary = (name) => page.locator('summary', { hasText: name }).click();
const readSecret = async () => {
  const secret = (await page.locator('code.secret').textContent()).trim();
  secrets.push(secret);
  return secret;
};
const readRecovery = async () => {
  await page.locator('.recovery').waitFor();
  const codes = (await page.locator('.recovery').textContent()).split('\n');
  secrets.push(...codes);
  assert.equal(codes.length, 8);
  return codes;
};
/** Leaves the codes without copying them. */
const dismiss = async () => {
  await button('Hotovo').click();
  await dialogButton('Mám').click();
  await reads(/Zapnutý od /);
};
const loggedOut = async () => {
  await logOut();
  await logIn();
  await field('Kód z aplikace').waitFor();
};

await test('it is on after the password, the app and one right code', async () => {
  await go('/settings');
  await link('Nastavit druhý krok').click();
  await reads(/Vypnutý\./);
  await field('Heslo').fill('neni to ono');
  await button('Zapnout').click();
  await reads(/Tvoje heslo nesouhlasí/);
  await field('Heslo').fill(PASSWORD);
  await button('Zapnout').click();
  const opener = link('Otevřít Hesla');
  await opener.waitFor();
  const secret = await readSecret();
  const address = new URL(await opener.getAttribute('href'));
  assert.equal(address.protocol, 'otpauth:');
  assert.equal(address.searchParams.get('secret'), secret);
  assert.equal(address.searchParams.get('issuer'), '127.0.0.1');
  assert.ok(address.href.startsWith(`otpauth://totp/127.0.0.1:${NAME}?`), address.href);
  app = authenticator(secret);

  const code = field('Kód z aplikace');
  assert.equal(await code.getAttribute('autocomplete'), 'one-time-code');
  assert.equal(await code.getAttribute('inputmode'), 'numeric');
  await code.fill(app.wrong());
  await reads(/Kód nesouhlasí, nebo už byl použitý/);
  assert.equal(await code.inputValue(), '');
  assert.equal((await api('GET', '/second-step')).state, 'started');
  // Nobody presses anything: the sixth digit sends it.
  await code.pressSequentially(await app.next());
  recovery = await readRecovery();
  assert.equal((await api('GET', '/second-step')).state, 'on');
});

await test('recovery codes are not left by accident, and are shown once', async () => {
  await button('Hotovo').click();
  await dialogButton('Zpět ke kódům').click();
  await page.locator('.recovery').waitFor();
  await page.evaluate(() => {
    window.copied = [];
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText: async (what) => { window.copied.push(what); } } });
  });
  await button('Zkopírovat kódy').click();
  await reads(/zkopírované/, '#notice');
  assert.deepEqual(await page.evaluate(() => window.copied), [recovery.join('\n')]);
  await button('Hotovo').click();
  await reads(/Zbývá ti 8 záložních kódů/);
  await go('/');
  await go(PATH);
  assert.ok(!(await text()).includes(recovery[0]));
});

await test('a login asks for the code on the same screen and sends it by itself', async () => {
  await loggedOut();
  // The first form is only hidden, for the password manager.
  assert.equal(await page.locator('#username').isVisible(), false);
  assert.equal(await page.evaluate(() => document.activeElement.id), 'code');
  const code = field('Kód z aplikace');
  await code.fill(app.wrong());
  await reads(/Kód nesouhlasí, nebo už byl použitý/);
  assert.equal(await page.evaluate(() => document.activeElement.id), 'code');
  network.seen = [];
  const right = await app.next();
  await code.fill(`${right.slice(0, 3)} ${right.slice(3)}`);
  await page.locator('.left').waitFor();
  assert.equal(network.seen.filter((one) => one === 'POST /api/login').length, 1);
  // From now on nobody asks this phone.
  await page.reload();
  await page.locator('.left').waitFor();
});

await test('a wrong password asks for no code', async () => {
  await logOut();
  await settled();
  await field('Jméno').fill(NAME);
  await field('Heslo').fill('neni to ono');
  await button('Přihlásit').click();
  await reads(/Jméno nebo heslo nesouhlasí/);
  assert.equal(await page.locator('#code').count(), 0);
  await field('Heslo').fill(PASSWORD);
  await button('Přihlásit').click();
  await field('Kód z aplikace').waitFor();
  // The way back, for another person.
  await button('Zpět').click();
  assert.equal(await field('Jméno').isVisible(), true);
  assert.equal(await page.locator('#code').count(), 0);
  await button('Přihlásit').click();
  await field('Kód z aplikace').waitFor();
});

await test('without the phone a recovery code opens it once', async () => {
  await button('Nemám telefon').click();
  await reads(/Nemáš telefon ani záložní kódy\? Druhý krok ti vypne příkaz reset-password na serveru, nebo jiný správce/);
  const code = field('Záložní kód');
  await code.fill('ABCD-EFGH-IJKL-MNOP');
  await button('Přihlásit').click();
  await reads(/Záložní kód nesouhlasí, nebo už byl použitý/);
  await code.fill(recovery[0].toLowerCase().replaceAll('-', ' '));
  await button('Přihlásit').click();
  await page.locator('.left').waitFor();
  // The phone may be lost and still logged in.
  await reads(/Ztracený telefon\?.*Změň heslo, tím se odhlásí\./, 'dialog');
  await dialogButton('Změnit heslo').click();
  await until(async () => assert.equal(await page.evaluate(() => document.activeElement?.id), 'old-password'));
  assert.ok(await page.locator('#old-password').evaluate((one) => one.getBoundingClientRect().bottom <= innerHeight));
  await reads(/Druhý krok přihlášení \| Zapnutý od \d+\. \d+\. \d{4}\..*Zapnul ho někdo jiný\?/);
  await link('Kódy a vypnutí').click();
  await page.waitForURL(/second-step/);
  await reads(/Zbývá ti 7 záložních kódů.*Druhý krok ti vypne příkaz reset-password/);
});

await test('clocks that differ are said in minutes', async () => {
  await loggedOut();
  for (const [seconds, words] of [[-245, /tohoto zařízení se liší asi o 4 minuty, .* Záložní kód platí i tak/], [65, /asi o minutu/], [90_000, /o víc než hodinu/]]) {
    network.rewrite = (path, body) => (path === '/api/login'
      ? body.replace(/"now":(\d+)/, (_, now) => `"now":${Number(now) + seconds}`) : null);
    await field('Kód z aplikace').fill(app.wrong());
    // Too many guesses in a row have to wait: these are three of the five.
    await reads(words);
  }
  network.rewrite = null;
  await field('Kód z aplikace').fill(await app.next());
  await page.locator('.left').waitFor();
});

await test('new recovery codes whose answer got lost are made again', async () => {
  await go(PATH);
  await summary('Nové záložní kódy');
  network.rule('POST', /second-step\/recovery/, 'lose');
  await page.locator('#renew-password').fill(PASSWORD);
  await page.locator('#renew-code').fill(recovery[1]);
  await button('Vytvořit nové kódy').click();
  await reads(UNSEEN);
  // Those from before are over.
  await page.locator('#renew-password').fill(PASSWORD);
  await page.locator('#renew-code').fill(recovery[2]);
  await button('Vytvořit nové kódy').click();
  await reads(/Kód nesouhlasí/);
  await page.locator('#renew-code').fill(await app.next());
  await button('Vytvořit nové kódy').click();
  recovery = await readRecovery();
  await dismiss();
});

await test('recovery codes that nobody confirmed are not relied on, also after a reload', async () => {
  const renew = async () => {
    await page.locator('#renew-password').fill(PASSWORD);
    await page.locator('#renew-code').fill(recovery[0]);
    await button('Vytvořit nové kódy').click();
    await page.waitForFunction((old) => !document.querySelector('.recovery')?.textContent.includes(old) && document.querySelector('.recovery'), recovery[0]);
    recovery = await readRecovery();
  };
  await summary('Nové záložní kódy');
  await renew();
  // The phone ran out of battery here.
  await page.reload();
  await reads(UNSEEN);
  assert.ok(!(await text()).includes('Zbývá ti'));
  await page.reload();
  await reads(UNSEEN);
  await renew();
  await page.evaluate(() => {
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText: async () => {} } });
  });
  // Copied without a signal: it is told on leaving.
  const cut = network.rule('POST', /recovery\/seen/, 'cut', SEVERAL);
  await button('Zkopírovat kódy').click();
  await reads(/zkopírované/, '#notice');
  cut.times = 0;
  await button('Hotovo').click();
  await reads(/Zbývá ti 8 záložních kódů/);
  await page.reload();
  await reads(/Zbývá ti 8 záložních kódů/);
});

await test('turning off needs both, and its lost answer is found out', async () => {
  await summary('Vypnout druhý krok');
  await page.locator('#off-password').fill('neni to ono');
  await page.locator('#off-code').fill(recovery[0]);
  await button('Vypnout', { exact: true }).click();
  await reads(/Tvoje heslo nesouhlasí/);
  await page.locator('#off-password').fill(PASSWORD);
  // It never got there: the form stays as it is.
  const cut = network.rule('POST', /second-step\/off/, 'cut', SEVERAL);
  await button('Vypnout', { exact: true }).click();
  await reads(/Server neodpovídá/);
  cut.times = 0;
  assert.equal(await page.locator('#off-code').inputValue(), recovery[0]);
  network.rule('POST', /second-step\/off/, 'lose');
  await button('Vypnout', { exact: true }).click();
  await reads(/Vypnutý\./);
  assert.equal((await api('GET', '/second-step')).state, 'off');
});

await test('what was begun ends with a change of the password', async () => {
  await field('Heslo').fill(PASSWORD);
  await button('Zapnout').click();
  await link('Otevřít Hesla').waitFor();
  app = authenticator(await readSecret());
  await api('PUT', '/password', { old: PASSWORD, new: PASSWORD });
  await field('Kód z aplikace').fill(await app.next());
  await reads(/Začni znovu/, '#notice');
  await reads(/Vypnutý\./);
});

await test('the page may be loaded again while the key is put into the other app', async () => {
  await field('Heslo').fill(PASSWORD);
  await button('Zapnout').click();
  await link('Otevřít Hesla').waitFor();
  app = authenticator(await readSecret());
  await page.reload();
  await reads(/Ještě není zapnutý/);
  assert.equal(await page.locator('code.secret').count(), 0);
  // No signal: what was typed stays.
  const code = await app.next();
  const cut = network.rule('POST', /second-step\/confirm/, 'cut', SEVERAL);
  await field('Kód z aplikace').fill(code);
  await reads(/Server neodpovídá/);
  cut.times = 0;
  assert.equal(await field('Kód z aplikace').inputValue(), code);
  // It got there, the recovery codes did not come back.
  network.rule('POST', /second-step\/confirm/, 'lose');
  await button('Dokončit zapnutí').click();
  await reads(UNSEEN);
  await page.locator('#renew-password').fill(PASSWORD);
  await page.locator('#renew-code').fill(await app.next());
  await button('Vytvořit nové kódy').click();
  recovery = await readRecovery();
  await dismiss();
});

await test('a new password from the administrator turns it off, and the form says so', async () => {
  const eva = await newPhone();
  try {
    await api('POST', '/users', { name: 'petr', password: PASSWORD, role: 'user' });
    const other = await eva.newPage();
    await other.goto(network.url);
    await logIn('petr', other);
    await other.getByText('Hlídat tuk?').waitFor();
    const { secret } = await api('POST', '/second-step', { password: PASSWORD }, eva);
    secrets.push(secret);
    await api('POST', '/second-step/confirm', { code: await authenticator(secret).next() }, eva);
    await go('/accounts');
    const row = page.locator('.accounts li', { hasText: 'petr' });
    await row.getByRole('button', { name: 'Nové heslo' }).click();
    await reads(/Druhý krok přihlášení se u účtu vypne/, 'dialog');
    await page.locator('#reset-password').fill(PASSWORD);
    // Who is doing this proves it the way they log in.
    await page.getByLabel('Tvoje heslo', { exact: true }).fill(PASSWORD);
    const code = page.getByLabel('Kód', { exact: true });
    await code.fill(app.wrong());
    await button('Nastavit heslo').click();
    await reads(/Kód nesouhlasí/, 'dialog');
    await code.fill(await app.next());
    await button('Nastavit heslo').click();
    await reads(/Heslo je nastavené/, '#notice');
    // An administrator who comes back is a new one too.
    await go('/accounts');
    await button('Přidat účet').click();
    assert.equal(await page.getByLabel('Tvoje heslo', { exact: true }).count(), 0);
    await page.locator('#account-name').fill('druhy spravce');
    await page.locator('#account-password').fill(PASSWORD);
    await page.getByLabel('Může spravovat účty').check();
    await page.getByLabel('Tvoje heslo', { exact: true }).fill(PASSWORD);
    await page.getByLabel('Kód', { exact: true }).fill(recovery.shift());
    await dialogButton('Přidat účet').click();
    await reads(/Účet druhy spravce je založený/, '#notice');
    const admin = page.locator('.accounts li', { hasText: 'druhy spravce' });
    // Both take the code: a phone left open must not shut another administrator out.
    await admin.getByRole('button', { name: 'Zablokovat' }).click();
    await reads(/Je to správce\. Hned se odhlásí/, 'dialog');
    await page.getByLabel('Tvoje heslo', { exact: true }).fill(PASSWORD);
    await page.getByLabel('Kód', { exact: true }).fill(recovery.shift());
    await dialogButton('Zablokovat').click();
    await reads(/Účet druhy spravce je zablokovaný/, '#notice');
    await reads(/eva \| to jsi ty, správce, druhý krok zapnutý/);
    assert.doesNotMatch(await admin.textContent(), /druhý krok/);
    await admin.getByRole('button', { name: 'Odblokovat' }).click();
    await page.getByLabel('Tvoje heslo', { exact: true }).fill(PASSWORD);
    await page.getByLabel('Kód', { exact: true }).fill(recovery.shift());
    await dialogButton('Odblokovat').click();
    await reads(/druhy spravce se může zase přihlásit/, '#notice');
    await other.reload();
    await logIn('petr', other);
    await other.getByText('Hlídat tuk?').waitFor();
  } finally {
    await eva.close();
  }
});

await test('nothing secret stays in the phone', async () => {
  await go(PATH);
  const { text: kept, cached } = await page.evaluate(async () => {
    const found = [JSON.stringify(localStorage), JSON.stringify(sessionStorage), location.href];
    const cached = [];
    for (const name of await caches.keys()) {
      const cache = await caches.open(name);
      for (const request of await cache.keys()) {
        cached.push(new URL(request.url).pathname);
        found.push(await (await cache.match(request)).text());
      }
    }
    return { text: found.join('\n'), cached };
  });
  assert.ok(cached.includes('/js/main.js'), 'the cache of the service worker is there');
  for (const secret of secrets) assert.ok(!kept.includes(secret));
  assert.deepEqual(cached.filter((path) => path.startsWith('/api')), []);
});

await test('small phone with the largest text', async () => {
  const phone = await newPhone({ viewport: { width: 320, height: 568 }, serviceWorkers: 'block' });
  try {
    const small = await phone.newPage();
    await small.route('**/css/app.css', async (route) => {
      const answer = await route.fetch();
      const styles = (await answer.text()).replace('font-size: 106.25%', 'font-size: 210%').replace('font: -apple-system-body;', '');
      await route.fulfill({ response: answer, body: styles });
    });
    await small.goto(network.url);
    await logIn(NAME, small);
    const fits = async () => {
      await settled(small);
      const wide = await small.evaluate(() => [...document.querySelectorAll('main *')]
        .filter((one) => one.getBoundingClientRect().width && one.getBoundingClientRect().right > 321)
        .map((one) => `${one.tagName}.${one.className}`));
      assert.deepEqual(wide, []);
      assert.ok(await small.evaluate(() => document.documentElement.scrollWidth <= 320));
      // Nothing sticks out of its panel, and what is typed is seen whole.
      const out = await small.evaluate(() => [...document.querySelectorAll('.panel button, .panel .button, .panel input')]
        .filter((one) => {
          const panel = one.closest('.panel');
          return one.getBoundingClientRect().right > panel.getBoundingClientRect().right - parseFloat(getComputedStyle(panel).paddingRight) + 1;
        })
        .map((one) => one.textContent || one.id));
      assert.deepEqual(out, []);
      const [text, room] = await small.evaluate(() => {
        const input = document.querySelector('.digits');
        if (!input) return [0, 0];
        const style = getComputedStyle(input);
        const probe = document.createElement('span');
        probe.textContent = '888888';
        Object.assign(probe.style, { position: 'absolute', font: style.font, letterSpacing: style.letterSpacing });
        document.body.append(probe);
        const { width } = probe.getBoundingClientRect();
        probe.remove();
        return [width, input.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight)];
      });
      assert.ok(text <= room, `six digits need ${text} of ${room}`);
    };
    await small.locator('#code').waitFor();
    await fits();
    await small.getByRole('button', { name: 'Nemám telefon' }).click();
    await fits();
    await small.locator('#recovery').fill(recovery.pop());
    await button('Přihlásit', {}, small).click();
    await small.locator('.left').waitFor();
    await go(PATH, small);
    for (const one of await small.locator('summary').all()) await one.click();
    await fits();
    await small.locator('#renew-password').fill(PASSWORD);
    await small.locator('#renew-code').fill(recovery.pop());
    await button('Vytvořit nové kódy', {}, small).click();
    await small.locator('.recovery').waitFor();
    await fits();
    // The key and the first code, on an account without the second step.
    await phone.clearCookies();
    await api('POST', '/users', { name: 'mala', password: PASSWORD, role: 'user' });
    await small.goto('about:blank');
    await small.goto(network.url);
    await logIn('mala', small);
    await small.getByText('Hlídat tuk?').waitFor();
    await small.goto(`${network.url}/#${PATH}`);
    await small.locator('#step-password').fill(PASSWORD);
    await button('Zapnout', {}, small).click();
    await small.locator('#step-code').waitFor();
    await small.locator('summary').click();
    await fits();
  } finally {
    await phone.close();
  }
});

await end();
