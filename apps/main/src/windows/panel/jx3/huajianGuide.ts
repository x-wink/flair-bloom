// 轻量内置的轻尘花间攻略与宏（苍生铸世赛季），不依赖线上接口。
// 按西山居剑网三常规春季大资料片（约 4 月下旬）换季节奏，到期后自动隐藏入口，避免旧赛季宏误导玩家。

export interface BuiltinMacroItem {
  readonly name: string;
  readonly body: string;
}

export interface HuajianGuide {
  readonly season: string;
  readonly spec: string;
  readonly title: string;
  readonly author: string;
  readonly url: string;
  readonly authorizedAt: string;
  readonly authorizedNote: string;
  readonly macroTitle: string;
  readonly macroNote: string;
  readonly macros: readonly BuiltinMacroItem[];
}

/** 东八区达到该日（含当日）起自动隐藏攻略入口，对应西山居春季大资料片常规换季窗口。 */
export const HUAJIAN_GUIDE_HIDE_AFTER = '2027-04-20';

const BEIJING_OFFSET_MS = 8 * 3_600_000;

export const HUAJIAN_GUIDE: HuajianGuide = {
  season: '苍生铸世',
  spec: '花间游',
  title: '【苍生铸世】花间PVE攻略',
  author: '轻尘',
  url: 'https://www.jx3box.com/bps/110519',
  authorizedAt: '2026-10-29',
  authorizedNote: '作者轻尘授权，由本项目作者转达',
  macroTitle: '【苍生铸世】花间PVE攻略 · 文中宏',
  macroNote: '作者轻尘授权，由本项目作者转达；宏摘自白皮书正文',
  macros: [
    {
      name: '循环宏',
      body: '/cast [last_skill=玉石俱焚] 钟林毓秀\n/cast [buff:墨海临源=3] 墨海临源\n/cast 玉石俱焚\n/cast [tnobuff:商阳指] 商阳指\n/cast 快雪时晴\n/cast 阳明指\n/cast rage<20 星楼月影',
    },
    {
      name: '爆发宏 1-2 段加速',
      body: '/cast 水月无间\n/cast 墨海临源\n/cast [nobuff:墨海临源] 乱洒青荷\n/cast [buff:流离] 玉石俱焚\n/cast 阳明指',
    },
    {
      name: '爆发宏 3 段加速',
      body: '/cast 水月无间\n/cast 墨海临源\n/cast 芙蓉并蒂\n/cast [nobuff:墨海临源] 乱洒青荷\n/cast 玉石俱焚\n/cast [nobuff:布散&tnobuff:商阳指] 商阳指\n/cast 阳明指',
    },
  ],
};

/** 将时间转换为北京时间自然日 YYYY-MM-DD。 */
export function beijingDate(now: Date = new Date()): string {
  return new Date(now.getTime() + BEIJING_OFFSET_MS).toISOString().slice(0, 10);
}

/** 未到新赛季隐藏日期前可见。 */
export function isHuajianGuideVisible(now: Date = new Date()): boolean {
  return beijingDate(now) < HUAJIAN_GUIDE_HIDE_AFTER;
}
