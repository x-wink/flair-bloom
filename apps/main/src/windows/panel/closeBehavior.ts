import type { CloseBehavior } from './components/CloseBehaviorForm';

export function normalizeCloseBehavior(value: unknown): CloseBehavior | null {
  return value === 'exit' || value === 'minimize' ? value : null;
}

export interface CloseExecutionDeps {
  remember: boolean;
  choice: CloseBehavior;
  persist: (choice: CloseBehavior) => Promise<boolean>;
  exitApp: (rememberChoice: CloseBehavior | null) => Promise<void>;
  minimizeToFloat: () => Promise<void>;
}

/**
 * 确认关闭对话框后的执行顺序：
 * - 选择退出：把「是否记住」直接随 `exit_app` 交给后端在停引擎退进程前同步写盘，
 *   避免多段前端异步存储 IPC 竞态或静默失败丢偏好；
 * - 选择收起浮窗：若勾选记住，先等后端写入偏好并同步设置页状态，再切到浮窗（落盘失败也不阻断收起）。
 */
export async function executeCloseChoice({
  remember,
  choice,
  persist,
  exitApp,
  minimizeToFloat,
}: CloseExecutionDeps): Promise<void> {
  if (choice === 'exit') {
    await exitApp(remember ? 'exit' : null);
    return;
  }
  if (remember) {
    await persist('minimize');
  }
  await minimizeToFloat();
}
