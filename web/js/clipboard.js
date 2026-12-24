// Copying of what has to be pasted into another app.

/**
 * Copies the text of an element; false when the phone does not let it, and then
 * the text stays selected for the person to copy it. Safari copies only while a
 * tap is being handled: nothing may be waited for between the tap and this call.
 */
export async function copyText(element) {
  try {
    await navigator.clipboard.writeText(element.textContent);
    return true;
  } catch {
    // Without HTTPS there is no clipboard, only the older way.
    getSelection().selectAllChildren(element);
    return document.execCommand('copy');
  }
}
