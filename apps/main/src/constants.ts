export const APP_NAME = '气质花按键助手';
export const APP_NAME_EN = 'FlairBloom';
export const AUTHOR_EMAIL = 'support@xwink.fun';
export const PRODUCT_QQ_GROUP = '1127449168';
export const PRODUCT_WEBSITE = 'https://qzh.xwink.fun/';
export const NEW_EDITION_URL = 'https://qzh.xwink.fun/?ref=flair-bloom-app';
export const PRODUCTS_URL = 'https://app.xwink.fun/';
export const WINDOWS_RESTART_HINT =
  '请点击 Windows「开始 → 电源 → 重启」。开启快速启动时，关机再开机可能不会让驱动变更生效。';

export function newEditionUrl(campaign?: string): string {
  return campaign ? `${NEW_EDITION_URL}&campaign=${encodeURIComponent(campaign)}` : NEW_EDITION_URL;
}
