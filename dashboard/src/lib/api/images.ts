import { browserFetch, inApp } from './http';

const made = new Map<string, Promise<string | null>>();

function dataUrl(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error ?? new Error('unreadable image'));
    reader.readAsDataURL(blob);
  });
}

/** In the app, a file of the server's at `url` (a relative image of a document, ATM-898), read through the app's
 * transport; undefined in the browser, which loads the address itself, or when it can't be read */
export async function appFile(url: string): Promise<Blob | undefined> {
  if (!inApp) return undefined;
  try {
    const resp = await browserFetch(url);
    return resp.ok ? await resp.blob() : undefined;
  } catch {
    return undefined;
  }
}

/** What an <img> loads for `url`: the URL itself, or in the app the image as a `data:` URL (null if it can't be read) */
export function imageSource(url: string): Promise<string | null> {
  if (!inApp) return Promise.resolve(url);
  let source = made.get(url);
  if (!source) {
    source = browserFetch(url)
      .then(async (resp) => (resp.ok ? dataUrl(await resp.blob()) : null))
      .catch(() => null);
    made.set(url, source);
  }
  return source;
}
