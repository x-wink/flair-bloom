import { useRef, useState } from 'react';
import './CloseBehaviorForm.css';

export type CloseBehavior = 'minimize' | 'exit';

interface Props {
  defaultChoice: CloseBehavior;
  onChange: (choice: CloseBehavior, remember: boolean) => void;
}

export default function CloseBehaviorForm({ defaultChoice, onChange }: Props) {
  const [choice, setChoice] = useState<CloseBehavior>(defaultChoice);
  const [remember, setRemember] = useState(false);
  const latestRef = useRef<{ choice: CloseBehavior; remember: boolean }>({
    choice: defaultChoice,
    remember: false,
  });

  function updateChoice(nextChoice: CloseBehavior) {
    latestRef.current = { choice: nextChoice, remember: latestRef.current.remember };
    setChoice(nextChoice);
    onChange(nextChoice, latestRef.current.remember);
  }

  function updateRemember(nextRemember: boolean) {
    latestRef.current = { choice: latestRef.current.choice, remember: nextRemember };
    setRemember(nextRemember);
    onChange(latestRef.current.choice, nextRemember);
  }

  return (
    <>
      <label className="radio-row">
        <input
          type="radio"
          name="close-choice"
          checked={choice === 'minimize'}
          onChange={() => updateChoice('minimize')}
        />
        <span>
          <strong>切换到悬浮窗</strong>
          <small>收起为右下角悬浮窗，连发继续运行（推荐）</small>
        </span>
      </label>
      <label className="radio-row">
        <input
          type="radio"
          name="close-choice"
          checked={choice === 'exit'}
          onChange={() => updateChoice('exit')}
        />
        <span>
          <strong>直接退出</strong>
          <small>关闭程序与所有连发功能</small>
        </span>
      </label>
      <label className="check-row">
        <input
          type="checkbox"
          checked={remember}
          onChange={(e) => updateRemember(e.target.checked)}
        />
        <span>记住我的选择</span>
      </label>
    </>
  );
}
