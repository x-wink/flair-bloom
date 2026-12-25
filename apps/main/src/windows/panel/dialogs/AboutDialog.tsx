import { APP_NAME, AUTHOR_EMAIL, PRODUCT_QQ_GROUP, PRODUCT_WEBSITE } from '../../../constants';
import Button from '../components/Button';
import DialogShell from './DialogShell';
import './AboutDialog.css';

interface Props {
  appVersion: string;
  onClose: () => void;
  onEmailCopied: () => void;
  onGroupCopied: () => void;
  onOpenWebsite: () => void;
  onOpenNewEdition: () => void;
  onWebsiteCopied: () => void;
  onCopyFailed: (err: unknown) => void;
}

export default function AboutDialog({
  appVersion,
  onClose,
  onEmailCopied,
  onGroupCopied,
  onOpenWebsite,
  onOpenNewEdition,
  onWebsiteCopied,
  onCopyFailed,
}: Props) {
  async function handleCopyGroup() {
    try {
      await navigator.clipboard.writeText(PRODUCT_QQ_GROUP);
      onGroupCopied();
    } catch (e) {
      onCopyFailed(e);
    }
  }

  async function handleCopyWebsite() {
    try {
      await navigator.clipboard.writeText(PRODUCT_WEBSITE);
      onWebsiteCopied();
    } catch (e) {
      onCopyFailed(e);
    }
  }

  async function handleCopyEmail() {
    try {
      await navigator.clipboard.writeText(AUTHOR_EMAIL);
      onEmailCopied();
    } catch (e) {
      onCopyFailed(e);
    }
  }

  const headerNode = (
    <>
      <h2 className="about-title">
        {APP_NAME}
        <span className="about-ver">{appVersion ? `v${appVersion}` : '版本加载中…'}</span>
      </h2>
      <p className="about-tagline">加强花椒油！！！加强紫武区！！！</p>
    </>
  );

  const footerNode = (
    <>
      <Button onClick={onClose}>关闭</Button>
    </>
  );

  return (
    <DialogShell className="about-card" headerContent={headerNode} footer={footerNode}>
      <div className="about-body">
        <section className="about-eol-card" aria-label="新版气质花说明">
          <div className="about-eol-head">
            <span className="about-flag about-flag--primary">开源社区版最终版本</span>
          </div>
          <p className="about-eol-desc">
            本开源社区版已停止维护。新版「气质花」提供免重启虚拟驱动、多角色 CD/账本与 AI
            管家，可与本版并存安装，并支持无损导入 `.qzh` 配置与一键认领旧版自定义署名权益。
          </p>
          <div className="about-eol-actions">
            <Button size="sm" onClick={onOpenNewEdition}>
              前往新版官网 ↗
            </Button>
          </div>
        </section>

        <section className="about-section">
          <p className="about-section-label">交流与联系</p>
          <ul className="about-list">
            <li>
              <span className="about-key">官网</span>
              <span className="about-value about-value--with-action about-website">
                <button type="button" className="about-website-link" onClick={onOpenWebsite}>
                  {PRODUCT_WEBSITE}
                </button>
                <Button size="sm" variant="outline" tone="primary" onClick={handleCopyWebsite}>
                  复制链接
                </Button>
              </span>
            </li>
            <li>
              <span className="about-key">产品QQ群</span>
              <span className="about-value about-value--with-action">
                <span className="about-contact">{PRODUCT_QQ_GROUP}</span>
                <Button size="sm" variant="outline" tone="primary" onClick={handleCopyGroup}>
                  复制群号
                </Button>
              </span>
            </li>
            <li>
              <span className="about-key">邮箱</span>
              <span className="about-value about-value--with-action">
                <span className="about-contact">{AUTHOR_EMAIL}</span>
                <Button size="sm" variant="outline" tone="primary" onClick={handleCopyEmail}>
                  复制邮箱
                </Button>
              </span>
            </li>
          </ul>
        </section>
      </div>
    </DialogShell>
  );
}
