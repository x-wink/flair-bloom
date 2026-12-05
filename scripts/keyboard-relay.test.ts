import assert from 'node:assert/strict';
import { setImmediate } from 'node:timers/promises';
import test from 'node:test';
import { createKeyboardRelay } from '../apps/main/src/windows/panel/keyboardRelay.ts';

const f12 = { kind: 'keyboard', code: 0x7b } as const;

test('按下确认尚未返回时，真实抬起仍排在下一次按下之前', async () => {
  const firstPress = Promise.withResolvers<void>();
  const events: [boolean, number | undefined][] = [];
  const relay = createKeyboardRelay(async (key, isUp, at) => {
    assert.deepEqual(key, f12);
    events.push([isUp, at]);
    if (at === 10) await firstPress.promise;
  });

  relay(f12, false, 10);
  relay(f12, true, 11);
  relay(f12, false, 20);
  relay(f12, true, 21);
  await setImmediate();
  assert.deepEqual(events, [[false, 10]]);

  firstPress.resolve();
  await setImmediate();
  assert.deepEqual(events, [
    [false, 10],
    [true, 11],
    [false, 20],
    [true, 21],
  ]);
});

test('新的 WebView 可中继它收到的真实抬起', async () => {
  const events: [boolean, number | undefined][] = [];
  const relay = createKeyboardRelay(async (_, isUp, at) => {
    events.push([isUp, at]);
  });

  relay(f12, true, 12);
  await setImmediate();
  assert.deepEqual(events, [[true, 12]]);
});
