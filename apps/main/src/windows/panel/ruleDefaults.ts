import type { CardRule } from './RuleCard';
import type { KeyId } from './components/KeyCapture';

export const DEFAULT_INTERVAL_MS = 20;

export function newRule(
  mode: CardRule['mode'] = 'hold',
  key?: KeyId,
  intervalMs = DEFAULT_INTERVAL_MS,
): CardRule {
  const defaultKey: KeyId = key ?? { kind: 'keyboard', code: mode === 'hold' ? 0x51 : 0x46 };
  return {
    id: crypto.randomUUID(),
    enabled: mode === 'toggle',
    trigger_key: defaultKey,
    steps: [{ key: defaultKey, interval_ms: intervalMs }],
    mode,
    stop_key: null,
    group: null,
  };
}

export function retimeMatchingIntervals(
  rules: CardRule[],
  previous: number,
  next: number,
): CardRule[] {
  return rules.map((rule) => {
    if (rule.steps.length !== 1) return rule;
    const [step] = rule.steps;
    return step.interval_ms === previous
      ? { ...rule, steps: [{ ...step, interval_ms: next }] }
      : rule;
  });
}
