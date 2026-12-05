import routes from '../../../download-routes.json' with { type: 'json' };

export const RELEASE_API_PROXY = routes.proxies[0].prefix;

export function isReleaseDownloadUrl(value: string): boolean {
  if (typeof value !== 'string') return false;

  try {
    const url = new URL(value);
    return (
      url.origin === 'https://github.com' &&
      url.pathname.startsWith('/x-wink/flair-bloom/releases/download/') &&
      !url.username &&
      !url.password &&
      !url.search &&
      !url.hash
    );
  } catch {
    return false;
  }
}

async function readSample(
  url: string,
  sampleBytes: number,
  fileBytes: number,
  signal: AbortSignal,
): Promise<string> {
  const end = sampleBytes - 1;
  const response = await fetch(url, {
    headers: { Range: `bytes=0-${end}` },
    credentials: 'omit',
    cache: 'no-store',
    signal,
  });
  if (
    response.status !== 206 ||
    response.headers.get('Content-Range') !== `bytes 0-${end}/${fileBytes}` ||
    !response.body
  ) {
    void response.body?.cancel().catch(() => {});
    throw new Error('线路未返回安装包片段');
  }

  const reader = response.body.getReader();
  try {
    let received = 0;
    while (received < sampleBytes) {
      const { done, value } = await reader.read();
      if (done) throw new Error('安装包片段未收完整');
      received += value.byteLength;
    }
    if (received !== sampleBytes) throw new Error('安装包片段长度不符');
    return url;
  } finally {
    void reader.cancel().catch(() => {});
  }
}

export async function selectReleaseDownload(
  asset: { githubUrl: string; size: number },
  signal: AbortSignal,
): Promise<string | undefined> {
  const { githubUrl, size } = asset;
  if (!isReleaseDownloadUrl(githubUrl) || signal.aborted) return;
  if (!Number.isSafeInteger(size) || size <= 0) return githubUrl;

  const controller = new AbortController();
  const stop = () => controller.abort();
  signal.addEventListener('abort', stop, { once: true });
  const timeout = setTimeout(stop, routes.timeoutMs);
  const sampleBytes = Math.min(routes.sampleBytes, size);
  try {
    return await Promise.any(
      routes.proxies
        .filter((proxy) => proxy.browser)
        .map(({ prefix }) => readSample(prefix + githubUrl, sampleBytes, size, controller.signal)),
    );
  } catch {
    return githubUrl;
  } finally {
    controller.abort();
    clearTimeout(timeout);
    signal.removeEventListener('abort', stop);
  }
}
