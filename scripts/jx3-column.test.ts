// 轻量内置的轻尘花间攻略与宏：锁死数据完整性与新赛季自动隐藏的北京时间边界。
import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  beijingDate,
  HUAJIAN_GUIDE,
  HUAJIAN_GUIDE_HIDE_AFTER,
  isHuajianGuideVisible,
} from '../apps/main/src/windows/panel/jx3/huajianGuide.ts';

test('仅内置轻尘授权的苍生铸世花间攻略与三段宏正文', () => {
  assert.equal(HUAJIAN_GUIDE.season, '苍生铸世');
  assert.equal(HUAJIAN_GUIDE.spec, '花间游');
  assert.equal(HUAJIAN_GUIDE.author, '轻尘');
  assert.equal(HUAJIAN_GUIDE.url, 'https://www.jx3box.com/bps/110519');
  assert.equal(HUAJIAN_GUIDE.authorizedAt, '2026-10-29');
  assert.equal(HUAJIAN_GUIDE.macros.length, 3);
  assert.deepEqual(
    HUAJIAN_GUIDE.macros.map((item) => item.name),
    ['循环宏', '爆发宏 1-2 段加速', '爆发宏 3 段加速'],
  );
  assert.ok(HUAJIAN_GUIDE.macros.every((item) => item.body.startsWith('/cast ')));
});

test('隐藏日期按北京时间判定：前一日末秒可见，当日零点自动隐藏', () => {
  assert.equal(HUAJIAN_GUIDE_HIDE_AFTER, '2027-04-20');
  // 2027-04-19 23:59:59+08:00 == 2027-04-19T15:59:59Z
  const lastSecondVisible = new Date('2027-04-19T15:59:59Z');
  assert.equal(beijingDate(lastSecondVisible), '2027-04-19');
  assert.equal(isHuajianGuideVisible(lastSecondVisible), true);

  // 2027-04-20 00:00:00+08:00 == 2027-04-19T16:00:00Z
  const firstSecondHidden = new Date('2027-04-19T16:00:00Z');
  assert.equal(beijingDate(firstSecondHidden), '2027-04-20');
  assert.equal(isHuajianGuideVisible(firstSecondHidden), false);

  // 当前赛季期内可见
  assert.equal(isHuajianGuideVisible(new Date('2026-12-25T12:00:00Z')), true);
});
