// Barcodes of products that nobody knows.

const checkDigit = (digits) => (10 - [...digits].reduce((sum, digit, index) => sum + digit * (index % 2 ? 3 : 1), 0) % 10) % 10;

let last = 300;
/** A code that Open Food Facts does not have, each time another one. */
export function unknownCode() {
  last++;
  const digits = `859000000${last}`;
  return digits + checkDigit(digits);
}
