// How to make the shortcuts, in steps short enough for a phone. docs/zkratky.md
// says the same in more words: the steps have the same numbers in both.

import { copyText } from '../clipboard.js';
import { h, notice } from '../dom.js';
import { tied } from '../format.js';

/** What is to be written exactly so. */
const exactly = (text) => h('code', {}, text);
/** Texts, and elements among them. */
const words = (parts) => parts.map((part) => (typeof part === 'string' ? tied(part) : part));
const say = (...parts) => h('p', {}, words(parts));
const point = (...parts) => h('li', {}, words(parts));
const points = (...items) => h('ul', { class: 'points' }, items);
/** An action by its name in Shortcuts, and what to set in it. */
const action = (name, ...parts) => point(h('strong', {}, `„${name}“`), ': ', ...parts);
/** `from` is the number of the first one. */
const steps = (from, ...items) => h('ol', { start: from }, items);
const part = (title, ...content) => [h('h3', {}, title), content];
const folded = (title, ...content) => h('details', {}, h('summary', {}, title), h('div', { class: 'guide' }, content));

/** Where the shortcuts send their requests: this very server, as the phone knows it. */
function address() {
  const where = h('code', {}, location.origin);
  const copy = async () => notice(await copyText(where) ? 'Adresa je zkopírovaná.' : 'Zkopírovat to nejde. Podrž na adrese prst a zvol Kopírovat.');
  return h('div', { class: 'to-copy' }, where, h('button', { type: 'button', onclick: copy }, 'Zkopírovat adresu'));
}

const meal = () => folded('Jídlo z\u00a0foťáku nebo ze Sdílet',
  points(
    point('Otevři Zkratky, klepni vpravo nahoře na plus a zkratku nahoře přejmenuj na „Jídlo“.'),
    point('Akce hledej dole podle názvu. Nová se přidá na konec, podržením ji přesuneš.'),
    point('Modrá slova v akci vyplníš klepnutím.'),
    point('Proměnnou vyber nad klávesnicí, nepiš ji rukou.')),
  part('Adresa a klíč',
    steps(1,
      action('Zpráva', 'vlož adresu deníku.', address()),
      action('Nastavit proměnnou', 'název ', exactly('Adresa'), '.'),
      action('Zpráva', 'vlož zkopírovaný klíč.'),
      action('Nastavit proměnnou', 'název ', exactly('Klíč'), '.'))),
  part('Fotka',
    say('Klepni na ⓘ a zapni „Zobrazit na listu sdílení“. Nahoře pak u typu vstupu nech jen „Obrázky“.'),
    steps(5,
      action('Když', '„Vstup zkratky“ „obsahuje libovolnou hodnotu“.'),
      action('Nastavit proměnnou', 'název ', exactly('Fotky'), ', hodnota „Vstup zkratky“.')),
    say('Další tři patří pod „Jinak“.'),
    steps(7,
      action('Pořídit fotku', '„Zadní“ fotoaparát, jedna fotka.'),
      action('Uložit do Fotek', '„Fotka“ z kroku 7. Bez signálu ji pak pošleš ze Sdílet.'),
      action('Nastavit proměnnou', 'název ', exactly('Fotky'), ', hodnota „Fotka“ z kroku 7.'))),
  part('Zmenšení',
    say('Pod „Konec části Když“ přidej „Opakovat se všemi položkami“ s proměnnou Fotky. Všechno další patří dovnitř.'),
    steps(10,
      action('Formátovat datum', 'vlož „Položka opakování“, klepni na ni a vyber „Datum pořízení“. „Formát data“ je „ISO 8601“, zapni „Včetně času podle ISO 8601“.'),
      action('Změnit velikost obrázku', '„Položka opakování“, „delší strany“, ', exactly('1280'), '.'),
      action('Převést obrázek', '„Obrázek v nové velikosti“ do JPEG, „Kvalita“ asi 70 %, „Zachovat metadata“ vypni.'),
      action('Zpracovat kód Base64', '„Kódování“, „Převedený obrázek“.'),
      action('Nastavit proměnnou', 'název ', exactly('Velká'), '.'),
      action('Změnit velikost obrázku', 'znovu „Položka opakování“, „delší strany“, ', exactly('320'), '.'),
      action('Převést obrázek', 'jako v kroku 12, „Kvalita“ asi 50 %.'),
      action('Zpracovat kód Base64', '„Kódování“, „Převedený obrázek“ z kroku 16.'),
      action('Nastavit proměnnou', 'název ', exactly('Malá'), '.'))),
  part('Odeslání',
    steps(19,
      action('Načíst obsah URL', 'vlož proměnnou Adresa, hned za ni napiš ', exactly('/api/quick/meal'), ' a šipkou rozbal další volby.',
        points(
          point('„Metoda“: ', exactly('POST')),
          point('„Záhlaví“: klíč ', exactly('Authorization'), ', hodnota ', exactly('Bearer'), ', mezera a proměnná Klíč'),
          point('„Tělo požadavku“: „JSON“ a tři pole typu „Text“'),
          point(exactly('photo'), ': proměnná Velká'),
          point(exactly('thumb'), ': proměnná Malá'),
          point(exactly('taken'), ': „Naformátované datum“ z kroku 10')))),
    say('Anglická slova piš přesně takhle, i s velkými a malými písmeny.')),
  part('Odpověď',
    steps(20,
      action('Načíst slovník ze vstupu', '„Obsah URL“.'),
      action('Načíst hodnotu ze slovníku', '„Hodnota“, klíč ', exactly('message'), ', slovník z kroku 20.'),
      action('Zobrazit oznámení', '„Hodnota ze slovníku“.'))),
  part('Vyzkoušej ji',
    say('Spusť ji trojúhelníkem dole a všechno povol, dokud je telefon odemčený. Oznámení přijde nejpozději asi za 20\u00a0sekund.'),
    say('Hotovou fotku pošleš z Fotek: Sdílet a dole v seznamu Jídlo. Zapíše se na čas, kdy vznikla, nejvýš týden zpátky.')));

const button = () => folded('Akční tlačítko',
  say('Mají ho jen některé iPhony. Jídlo pak vyfotíš podržením tlačítka.'),
  steps(1,
    point('V iPhonu otevři Nastavení, „Akční tlačítko“ a přejeď na „Zkratka“.'),
    point('Klepni na nabídku pod ní a vyber Jídlo.')),
  say('Bez tlačítka dej zkratku na plochu: v ní ⓘ a „Přidat na plochu“.'),
  say('Ať jde spustit i na zamčeném telefonu: „Upravit“, ⓘ, „Soukromí“, „Povolit spouštění při uzamčení“. Odemknutí si foťák stejně může vyžádat.'));

const question = () => folded('Můžu tohle?',
  say('Vyfotíš jídlo nebo jídelní lístek a přijde rada. Nic se nezapíše.'),
  steps(1,
    point('V seznamu zkratek podrž prst na Jídle, zvol „Duplikovat“ a kopii přejmenuj na „Můžu tohle?“.'),
    point('V kroku 19 změň konec adresy na ', exactly('/api/quick/question'), '.'),
    point('Tamtéž smaž pole ', exactly('taken'), '.'),
    point('Krok 8, uložení do Fotek, můžeš smazat.')));

const weight = () => folded('Váha ze Zdraví',
  say('Když ti váha posílá měření do aplikace Zdraví, zapíše se i sem.'),
  say('Duplikuj Jídlo, kopii přejmenuj, vypni v ní „Zobrazit na listu sdílení“ a smaž všechno od kroku 5 dolů. Pak přidej:'),
  steps(5,
    action('Hledat vzorky zdravotních dat', '„Typ“ je „Váha“, „Seřadit podle“ „Datum začátku“, „Pořadí“ „Od nejnovějších“, „Omezit“ na 1. „Jednotky“ kg, jestli je nabídne.'),
    action('Formátovat datum', '„Vzorky zdravotních dat“, klepni na ně a vyber „Datum začátku“. „ISO 8601“ a zapnutý čas.'),
    action('Načíst obsah URL', 'proměnná Adresa a hned za ní ', exactly('/api/quick/weight'), '.',
      points(
        point('„Metoda“: ', exactly('PUT')),
        point('„Záhlaví“: stejné jako u Jídla'),
        point('„Tělo požadavku“: „JSON“ a dvě pole typu „Text“'),
        point(exactly('kg'), ': „Vzorky zdravotních dat“, klepni na ně a vyber „Hodnota“'),
        point(exactly('date'), ': „Naformátované datum“')))),
  say('Nakonec přidej odpověď, stejnou jako kroky 20 až 22 u Jídla. Při prvním spuštění povol čtení váhy.'),
  say('Ať běží sama: „Upravit“, skupina „Automatizace“, „Denní doba“ a „Spustit okamžitě“. Zvol dobu, kdy telefon držíš v ruce, a povol spouštění při uzamčení.'),
  say('Váhu, která už v deníku je, nepřepíše. Neobvyklou nebo starší než týden zapiš tady v aplikaci.'));

const reminder = () => folded('Připomínka zapsat jídlo',
  say('V určenou dobu se zeptá deníku a ozve se, když oběd nebo večeře chybí. Nic nezapisuje.'),
  say('Duplikuj Jídlo, kopii přejmenuj na „Připomínka“, vypni v ní „Zobrazit na listu sdílení“ a smaž všechno od kroku 5 dolů. Pak přidej:'),
  steps(5,
    action('Načíst obsah URL', 'proměnná Adresa a hned za ní ', exactly('/api/quick/today'), '.',
      points(
        point('„Metoda“: ', exactly('GET')),
        point('„Záhlaví“: stejné jako u Jídla'))),
    action('Načíst slovník ze vstupu', '„Obsah URL“.'),
    action('Načíst hodnotu ze slovníku', '„Hodnota“, klíč ', exactly('remind'), ', slovník z kroku 6.'),
    action('Když', '„Hodnota ze slovníku“ „obsahuje libovolnou hodnotu“.')),
  say('Poslední patří dovnitř, nad „Jinak“. Pod „Jinak“ nech prázdno.'),
  steps(9,
    action('Zobrazit oznámení', '„Hodnota ze slovníku“.')),
  say('Ať běží sama: „Upravit“, skupina „Automatizace“, „Denní doba“, třeba 20:30 každý den, a „Spustit okamžitě“. Povol spouštění při uzamčení. Na oběd přidej stejně ještě třeba 15:30. Kdyby druhá „Denní doba“ v jedné zkratce nešla, zkratku duplikuj a dej ji kopii.'),
  say('Oběd deník postrádá od 15:00, večeři od 20:00. Snídani a svačiny nehlídá.'),
  say('V den, kdy není zapsané vůbec nic, se neozve.'),
  say('Ozve se taky, když klíč přestane platit nebo deník zkratku odmítne z jiného důvodu.'),
  say('Jednou ji spusť hned a všechno povol. Když nic nechybí, nemá se ukázat nic, na telefonu to ale ještě nikdo nevyzkoušel. Že se k deníku dostala, poznáš nahoře na téhle stránce: u klíče je, kdy byl naposledy použitý.'));

const troubles = (hasPasswords) => folded('Když to nefunguje',
  points(
    point(h('strong', {}, 'Klíč je pořád nepoužitý'), ': zkontroluj adresu, ', exactly('Bearer'), ', mezeru za ním a klíč.'),
    point(h('strong', {}, '„Klíč už neplatí“'), `: je zrušený nebo neúplný. Zruší ho i ${hasPasswords ? 'změna hesla' : 'výměna účtu Googlu, kterým se přihlašuješ'}.`),
    point(h('strong', {}, 'Prázdné oznámení nebo „Tuhle adresu aplikace nezná“'), ': nesedí konec adresy nebo „Metoda“.'),
    point(h('strong', {}, 'Fotka nedorazila celá nebo je bez náhledu'), ': v krocích 13 a 17 musí být „Kódování“ a v poli proměnná, ne slovo.'),
    point(h('strong', {}, '„Fotka je příliš velká“'), ': sniž „Kvalitu“ v krocích 12 a 16.'),
    point(h('strong', {}, 'Nejde se připojit'), ': není signál, nebo je deník jen v domácí síti či přes VPN. Fotku pak pošli ze Sdílet.'),
    point(h('strong', {}, 'Připomínka nechodí'), ': podívej se nahoře, kdy byl klíč naposledy použitý. Když to nesedí s časem připomínky, automatizace neběží nebo se k deníku nedostala. Jinak zkontroluj ', exactly('remind'), ' v kroku 7.'),
    point(h('strong', {}, 'Neukáže se nic'), ': v Nastavení iPhonu povol oznámení pro Zkratky.')),
  say('Tutéž fotku můžeš poslat znovu, v deníku bude jen jednou.'));

/** Each shortcut folded, the first one with all the steps that the others build on. */
export const shortcutGuide = ({ hasPasswords }) => h('div', { class: 'folds' },
  h('p', { class: 'hint' }, 'První zkratka zabere asi čtvrt hodiny, další vznikne kopií. Názvy v\u00a0uvozovkách jsou z\u00a0českých Zkratek 27.2, jinde se můžou trochu lišit.'),
  meal(), button(), question(), weight(), reminder(), troubles(hasPasswords));
