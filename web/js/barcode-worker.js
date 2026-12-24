// Reads barcodes beside the page, so that it never stops under the finger.

import { greyOf, readBarcodes } from './barcode.js';

addEventListener('message', ({ data: { id, points, width, height, patience } }) => {
  postMessage({ id, found: readBarcodes({ data: greyOf(points), width, height }, patience) });
});
