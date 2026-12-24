// Reads barcodes beside the page, so that it never stops under the finger.

import { greyOf, readBarcode } from './barcode.js';

addEventListener('message', ({ data: { id, points, width, height, patience } }) => {
  postMessage({ id, found: readBarcode({ data: greyOf(points), width, height }, patience) });
});
