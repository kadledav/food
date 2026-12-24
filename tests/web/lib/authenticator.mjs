// An authenticator app: the codes of RFC 6238 for a secret in base32.

import { createHmac } from 'node:crypto';

import { sleep } from './time.mjs';

const ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
const STEP_MS = 30_000;

function codeOf(secret, step) {
  const bits = [...secret].map((character) => ALPHABET.indexOf(character).toString(2).padStart(5, '0')).join('');
  const key = Buffer.from(bits.match(/.{8}/g).map((byte) => parseInt(byte, 2)));
  const counter = Buffer.alloc(8);
  counter.writeBigInt64BE(BigInt(step));
  const hash = createHmac('sha1', key).update(counter).digest();
  const number = hash.readUInt32BE(hash[19] & 15) & 0x7fffffff;
  return String(number % 1_000_000).padStart(6, '0');
}

/** Its `next()` is a code that is good now and later than all before; `wrong()` is good at no time near. */
export function authenticator(secret) {
  let last = 0;
  const present = () => Math.floor(Date.now() / STEP_MS);
  return {
    async next() {
      // One of the last step only while there is time to use it.
      const oldest = Date.now() % STEP_MS < STEP_MS / 2 ? present() - 1 : present();
      last = Math.max(last + 1, oldest);
      while (last > present() + 1) await sleep(200);
      return codeOf(secret, last);
    },
    wrong() {
      const near = Array.from({ length: 41 }, (_, index) => codeOf(secret, present() + index - 20));
      for (let number = 0; ; number++) {
        const code = String(number).padStart(6, '0');
        if (!near.includes(code)) return code;
      }
    },
  };
}
