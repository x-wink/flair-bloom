import { invoke } from '@tauri-apps/api/core';
import Button from '../components/Button';
import { useToast } from '../components/Toast';
import { HUAJIAN_GUIDE } from '../jx3/huajianGuide';
import DialogShell from './DialogShell';
import './Jx3ColumnDialog.css';

interface Props {
  onClose: () => void;
}

export default function Jx3ColumnDialog({ onClose }: Props) {
  const toast = useToast();

  const openLink = (url: string) =>
    invoke('open_jx3_link', { url }).catch((e) => toast.error(`打开失败：${e}`));
  const openJx3Box = () =>
    invoke('open_link', { target: 'jx3box' }).catch((e) => toast.error(`打开失败：${e}`));

  async function copy(text: string, done: string) {
    try {
      await navigator.clipboard.writeText(text);
      toast.success(done);
    } catch {
      toast.error('复制失败，请手动选中复制');
    }
  }

  return (
    <DialogShell
      className="jx3-card"
      labelId="jx3-column-title"
      headerContent={
        <div className="jx3-header">
          <div>
            <h2 id="jx3-column-title" className="fb-dialog__title">
              花间攻略与宏
            </h2>
            <p className="fb-dialog__subtitle">
              {HUAJIAN_GUIDE.season}赛季 · {HUAJIAN_GUIDE.author}授权内置
            </p>
          </div>
          <Button variant="link" size="sm" onClick={() => void openJx3Box()}>
            JX3Box ↗
          </Button>
        </div>
      }
      footerAlign="spread"
      footer={
        <>
          <span className="jx3-source">收录于 {HUAJIAN_GUIDE.authorizedAt} · 新赛季后自动隐藏</span>
          <Button onClick={onClose}>关闭</Button>
        </>
      }
    >
      <section className="jx3-section">
        <h3 className="jx3-section__title">白皮书</h3>
        <ul className="jx3-list">
          <li className="jx3-item">
            <button
              type="button"
              className="jx3-item__main"
              onClick={() => void openLink(HUAJIAN_GUIDE.url)}
            >
              <span className="jx3-item__title">{HUAJIAN_GUIDE.title}</span>
              <span className="jx3-item__meta">
                {HUAJIAN_GUIDE.author}
                <span className="jx3-badge" title={HUAJIAN_GUIDE.authorizedNote}>
                  ✓ 作者授权
                </span>
              </span>
            </button>
            <span className="jx3-item__go" aria-hidden="true">
              ↗
            </span>
          </li>
        </ul>
      </section>

      <section className="jx3-section">
        <h3 className="jx3-section__title">
          宏<span className="jx3-section__count">{HUAJIAN_GUIDE.macros.length}</span>
        </h3>
        <ul className="jx3-list">
          <li className="jx3-item jx3-item--post">
            <div className="jx3-item__row">
              <button
                type="button"
                className="jx3-item__main"
                onClick={() => void openLink(HUAJIAN_GUIDE.url)}
              >
                <span className="jx3-item__title">
                  {HUAJIAN_GUIDE.macroTitle}
                  <span className="jx3-tag">多段宏</span>
                </span>
                <span className="jx3-item__meta">
                  {HUAJIAN_GUIDE.author}
                  <span className="jx3-badge" title={HUAJIAN_GUIDE.macroNote}>
                    ✓ 作者授权
                  </span>
                </span>
              </button>
              <span className="jx3-item__go" aria-hidden="true">
                ↗
              </span>
            </div>
            {HUAJIAN_GUIDE.macros.map((item) => (
              <div key={item.name} className="jx3-code">
                <div className="jx3-code__head">
                  <span className="jx3-code__name">{item.name}</span>
                  <button
                    type="button"
                    className="jx3-copy"
                    title="复制宏正文，在游戏的宏编辑里粘贴"
                    onClick={() =>
                      void copy(item.body, `已复制「${item.name}」，在游戏的宏编辑里粘贴即可`)
                    }
                  >
                    <span className="jx3-copy__icon" aria-hidden="true">
                      ⧉
                    </span>
                    复制
                  </button>
                </div>
                <pre className="jx3-code__body">{item.body}</pre>
              </div>
            ))}
          </li>
        </ul>
      </section>
    </DialogShell>
  );
}
