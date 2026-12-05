import assert from 'node:assert/strict';
import test from 'node:test';

// Nuxt 为该模块注入的只读站点地址；其余解析逻辑使用生产实现。
Object.assign(globalThis, { REPOSITORY: 'https://example.test/flair-bloom' });
const { releaseDownloadLocation, toReleaseEntries } = await import('../apps/site/app/composables/useReleases.ts');
const { selectReleaseDownload } = await import('../apps/site/app/utils/downloadRoutes.ts');

test('中文安装包与签名同列时，官网仅提供两个有效安装器且保留编码下载地址', () => {
  const names = ['气质花_0.7.1_x64-setup.exe', '气质花_0.7.1_x64.msi'];
  const urls = names.map((name) => `https://github.com/x-wink/flair-bloom/releases/download/v0.7.1/${encodeURIComponent(name)}`);
  const [release] = toReleaseEntries([{
    tag_name: 'v0.7.1', name: '气质花', body: '', draft: false, prerelease: false,
    published_at: '2026-11-01T00:00:00Z', html_url: 'https://example.test/release/v0.7.1',
    assets: [...names, ...names.map((name) => `${name}.sig`), 'latest.json'].map((name, i) => ({
      name, size: 100, browser_download_url: urls[i] ?? 'https://example.test/metadata',
    })),
  }]);
  assert.deepEqual(release.assets.map((asset) => [asset.kind, asset.name, asset.githubUrl]), [
    ['nsis', names[0], urls[0]],
    ['msi', names[1], urls[1]],
  ]);
  assert.deepEqual(releaseDownloadLocation('msi', release.tag), {
    path: '/download',
    query: { type: 'msi', version: 'v0.7.1' },
  });
});

const testAsset = {
  githubUrl: 'https://github.com/x-wink/flair-bloom/releases/download/v0.7.1/FlairBloom_0.7.1_x64-setup.exe',
  size: 4,
};

test('官网选择首个收齐安装包片段的线路，取消其他探测', async (context) => {
  const seen: string[] = [];
  let cancelled = false;
  context.mock.method(globalThis, 'fetch', async (url: string, init: RequestInit) => {
    assert.equal(new Headers(init.headers).get('Range'), 'bytes=0-3');
    const host = new URL(url).hostname;
    seen.push(host);
    if (host === 'gh-proxy.com') {
      return new Response('<html>', { status: 200 });
    }
    if (host === 'gh-proxy.org') {
      return new Response(new Uint8Array(4), {
        status: 206,
        headers: { 'Content-Range': 'bytes 0-3/4' },
      });
    }
    return new Promise<Response>((_, reject) => {
      init.signal?.addEventListener('abort', () => {
        cancelled = true;
        reject(new DOMException('已取消', 'AbortError'));
      });
    });
  });

  const chosen = await selectReleaseDownload(testAsset, new AbortController().signal);
  assert.equal(chosen, `https://gh-proxy.org/${testAsset.githubUrl}`);
  assert.ok(seen.length > 2);
  assert.ok(cancelled);
});

test('官网无法测速时直接使用 GitHub 原地址', async (context) => {
  context.mock.method(globalThis, 'fetch', async () => {
    throw new TypeError('跨域请求失败');
  });
  assert.equal(
    await selectReleaseDownload(testAsset, new AbortController().signal),
    testAsset.githubUrl,
  );
});

test('官网只接受本仓 GitHub Releases 的安装包地址', async () => {
  const foreignUrl = 'https://example.test/releases/download/v0.7.1/download.exe';
  const [release] = toReleaseEntries([{
    tag_name: 'v0.7.1', name: null, body: '', draft: false, prerelease: false,
    published_at: '2026-11-01T00:00:00Z', html_url: 'https://example.test/release/v0.7.1',
    assets: [{ name: 'FlairBloom_0.7.1_x64-setup.exe', size: 100, browser_download_url: foreignUrl }],
  }]);
  assert.deepEqual(release.assets, []);
  assert.equal(
    await selectReleaseDownload({ ...testAsset, githubUrl: foreignUrl }, new AbortController().signal),
    undefined,
  );
});

test('中文命名不影响旧英文安装包识别，草稿发布仍不展示', () => {
  const base = {
    tag_name: 'v0.7.0', name: 'FlairBloom', body: '', draft: false, prerelease: false,
    published_at: '2026-10-01T00:00:00Z', html_url: 'https://example.test/release/v0.7.0',
    assets: [{
      name: 'FlairBloom_0.7.0_x64-setup.exe', size: 100,
      browser_download_url: 'https://github.com/x-wink/flair-bloom/releases/download/v0.7.0/FlairBloom_0.7.0_x64-setup.exe',
    }],
  };
  const releases = toReleaseEntries([{ ...base, draft: true, tag_name: 'v0.7.1' }, base]);
  assert.equal(releases.length, 1);
  assert.equal(releases[0].assets[0].kind, 'nsis');
  assert.equal(releases[0].assets[0].name, 'FlairBloom_0.7.0_x64-setup.exe');
});
