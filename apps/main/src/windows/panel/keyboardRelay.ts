import type { KeyId } from './components/KeyCapture';
import { keyToken } from './keyToken.ts';

type SendKey = (key: KeyId, isUp: boolean, occurredAt?: number) => Promise<unknown>;

export function createKeyboardRelay(send: SendKey) {
  const pending = new Map<string, Promise<unknown>>();

  // 同一键的按下、抬起和下次按下按顺序送达，避免慢 IPC 把前一次抬起发到下一次按下之后。
  return (key: KeyId, isUp: boolean, occurredAt?: number) => {
    const token = keyToken(key);
    const request = (pending.get(token) ?? Promise.resolve())
      .then(() => send(key, isUp, occurredAt))
      .catch(() => {})
      .finally(() => {
        if (pending.get(token) === request) pending.delete(token);
      });
    pending.set(token, request);
  };
}
