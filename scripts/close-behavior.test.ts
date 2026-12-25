// 关闭窗口「记住我的选择」：退出时把偏好随 exitApp 原子交给后端同步写盘，收起浮窗先等落盘。
import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  executeCloseChoice,
  normalizeCloseBehavior,
} from '../apps/main/src/windows/panel/closeBehavior.ts';

function deferred<T = void>() {
  let resolve!: (value: T | PromiseLike<T>) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

test('勾选记住并直接退出时，将 exit 偏好随 exitApp 一次交给后端原子落盘，不走额外前端写盘', async () => {
  const events: string[] = [];

  await executeCloseChoice({
    remember: true,
    choice: 'exit',
    persist: async (choice) => {
      events.push(`persist:${choice}`);
      return true;
    },
    exitApp: async (rememberChoice) => {
      events.push(`exitApp:${String(rememberChoice)}`);
    },
    minimizeToFloat: async () => {
      events.push('minimizeToFloat');
    },
  });

  assert.deepEqual(events, ['exitApp:exit']);

  events.length = 0;
  await executeCloseChoice({
    remember: false,
    choice: 'exit',
    persist: async (choice) => {
      events.push(`persist:${choice}`);
      return true;
    },
    exitApp: async (rememberChoice) => {
      events.push(`exitApp:${String(rememberChoice)}`);
    },
    minimizeToFloat: async () => {
      events.push('minimizeToFloat');
    },
  });

  assert.deepEqual(events, ['exitApp:null']);
});

test('勾选记住并收起浮窗时先等后端落盘再 minimizeToFloat；未勾选时不写存储', async () => {
  const events: string[] = [];
  const saveGate = deferred<void>();
  let minimized = false;

  const run = executeCloseChoice({
    remember: true,
    choice: 'minimize',
    persist: async (choice) => {
      events.push(`persist:start:${choice}`);
      await saveGate.promise;
      events.push(`persist:done:${choice}`);
      return true;
    },
    exitApp: async () => {
      events.push('exitApp');
    },
    minimizeToFloat: async () => {
      minimized = true;
      events.push('minimizeToFloat');
    },
  });

  await Promise.resolve();
  assert.equal(minimized, false);
  assert.deepEqual(events, ['persist:start:minimize']);

  saveGate.resolve();
  await run;
  assert.equal(minimized, true);
  assert.deepEqual(events, ['persist:start:minimize', 'persist:done:minimize', 'minimizeToFloat']);

  events.length = 0;
  await executeCloseChoice({
    remember: false,
    choice: 'minimize',
    persist: async () => {
      events.push('persist');
      return true;
    },
    exitApp: async () => {
      events.push('exitApp');
    },
    minimizeToFloat: async () => {
      events.push('minimizeToFloat');
    },
  });
  assert.deepEqual(events, ['minimizeToFloat']);
});

test('收起浮窗写入偏好失败时仍继续收起，且仅合法值被识别', async () => {
  const events: string[] = [];
  await executeCloseChoice({
    remember: true,
    choice: 'minimize',
    persist: async () => {
      events.push('persist:failed');
      return false;
    },
    exitApp: async () => {},
    minimizeToFloat: async () => {
      events.push('minimizeToFloat');
    },
  });
  assert.deepEqual(events, ['persist:failed', 'minimizeToFloat']);

  assert.equal(normalizeCloseBehavior('exit'), 'exit');
  assert.equal(normalizeCloseBehavior('minimize'), 'minimize');
  assert.equal(normalizeCloseBehavior('unknown'), null);
  assert.equal(normalizeCloseBehavior(null), null);
  assert.equal(normalizeCloseBehavior(undefined), null);
});
