import { CloseIcon } from './icons';
import './NewEditionBanner.css';

interface Props {
  onOpenNewEdition: () => void;
  onDismiss: () => void;
}

export default function NewEditionBanner({ onOpenNewEdition, onDismiss }: Props) {
  return (
    <div className="new-edition-banner" role="region" aria-label="新版气质花提示">
      <span className="new-edition-banner__text">开源版已停更 · 体验新版气质花</span>
      <button type="button" className="new-edition-banner__link" onClick={onOpenNewEdition}>
        前往了解 ↗
      </button>
      <button
        type="button"
        className="new-edition-banner__close"
        onClick={onDismiss}
        aria-label="隐藏新版提示"
        title="不再显示"
      >
        <CloseIcon size={11} />
      </button>
    </div>
  );
}
