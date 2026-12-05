import { invoke } from '@tauri-apps/api/core';
import { useEffect } from 'react';
import { keyboardKey, vkFromCode } from './components/KeyCapture';
import { createKeyboardRelay } from './keyboardRelay';

function keyboardEventTime(event: KeyboardEvent): number | undefined {
  return event.isTrusted ? Math.floor(performance.timeOrigin + event.timeStamp) : undefined;
}

function isEditableKeyboardTarget(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false;
  return Boolean(
    target.closest('input, textarea, select, [contenteditable]:not([contenteditable="false"])'),
  );
}

/**
 * WebView2 聚焦时 WH_KEYBOARD_LL 不触发；将键盘事件中继到后端引擎统一处理
 * （热键、Toggle 触发键、pressed_keys 维护）。主面板与浮窗共用，避免窗口聚焦时热键被吞。
 * bubble 阶段注册：KeyCapture 在 capture 阶段 stopPropagation()，捕获模式下不干扰。
 */
export function useKeyRelay(): void {
  useEffect(() => {
    const relay = createKeyboardRelay((key, isUp, occurredAt) =>
      invoke('relay_key_event', { key, isUp, occurredAt }),
    );
    const downHandler = (e: KeyboardEvent) => {
      if (e.key !== 'Tab' && !isEditableKeyboardTarget(e.target)) e.preventDefault();
      const vk = vkFromCode(e.code, true);
      if (vk !== undefined && !e.repeat) {
        relay(keyboardKey(vk), false, keyboardEventTime(e));
      }
    };
    const upHandler = (e: KeyboardEvent) => {
      if (e.key !== 'Tab' && !isEditableKeyboardTarget(e.target)) e.preventDefault();
      const vk = vkFromCode(e.code, true);
      if (vk !== undefined) {
        relay(keyboardKey(vk), true, keyboardEventTime(e));
      }
    };
    window.addEventListener('keydown', downHandler);
    window.addEventListener('keyup', upHandler);
    return () => {
      window.removeEventListener('keydown', downHandler);
      window.removeEventListener('keyup', upHandler);
    };
  }, []);
}
