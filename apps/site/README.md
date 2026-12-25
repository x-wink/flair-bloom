# 产品页 app.xwink.fun/flair-bloom（已归档退场）

> 本开源社区版产品页已停止维护，原路径 `https://app.xwink.fun/flair-bloom/` 将通过 nginx 301 重定向至新版气质花官网 `https://qzh.xwink.fun/`（新官网保留开源社区版 FlairBloom 下载与测速入口），后续不再推送 `site-v*` tag。

气质花旧版对外门面：下载安装包、看更新公告、找支持入口。纯静态 SSG，挂在 app.xwink.fun 的路径下；域名、证书与 `app.xwink.fun` 的 server 块归 xwink-console 仓的 app-site 单元，本目录只负责自己这一段。

它同时是 `@xwink/*` 私有制品的仓外消费者：按精确版本从私有 registry 安装，不引用 xwink-console 源码。

「支持&帮助」提供产品 QQ 群 `1127449168` 与复制按钮，首页下载区及自动下载页提供站内引导；群号直接复用 `apps/main/src/constants.ts` 的 `PRODUCT_QQ_GROUP`，与应用「关于」保持一致。未提供加群链接时只复制群号，由用户在 QQ 中搜索。打印物料不加入群号或引流入口。

## 组成

| 目录      | 作用                                                                                       |
| --------- | ------------------------------------------------------------------------------------------ |
| `app/`    | Nuxt 页面。公告 Markdown 解析与门派色板直接引用 `apps/main` 的同一份源码，网站与应用不会漂 |
| `deploy/` | nginx 301 重定向片段（指向 `https://qzh.xwink.fun/`）                                      |

为什么不并入仓库根 workspace：根 workspace 的 Tauri 发版流水线会跑 `pnpm install`，并进来就得给那条流水线也配私有制品库凭据。

主题标签与应用共用 `themePresetLabel`，显示「颜色 · 门派」；亮点文案和打印物料的主题数量从同一色板数组长度读取，不另维护固定数字。

产品实拍图放在 `public/screenshots/{light,dark}/`，保留两套原始 PNG 并跟随网站明暗主题切换：首屏 logo 复用应用内 `StatusLogo.css` 的脉冲残影，布局章节集中展示三种视图，桌面端左侧上下排列横版与悬浮窗，右侧展示竖版，窄屏依次堆叠；点击可查看当前主题的原图。图片由 `ProductScreenshot` 统一按主题属性显隐，与网站首帧脚本保持一致。浮窗展示沿内缘裁切一像素，避免原图白底圆角露出杂边。根目录 README 复用深色图片。顶部导航与页脚提供 GitHub 仓库外链。

介绍、下载与三视图组成首屏区域，最小高度为一屏，额外高度分给主介绍区的上下留白，保留正常字号与截图比例，内容多时自然延展；窄屏保留纵向阅读顺序。

## 版本数据与下载

页面在浏览器里读 GitHub Releases API（`gh-proxy.com` 代理优先、直连兜底），取最近 10 个稳定版本渲染公告与下载清单。下载页从浏览器并行请求同一安装包的小段数据，自动选择首个收到完整片段的代理，测速失败就用 GitHub 原地址。线路与桌面端共用 `apps/download-routes.json`。本站服务器只托管静态页面。

发版后产品页自动跟上。两条链路都读不到发布列表时，页面提供 GitHub 发布页。应用内更新器从第一方 bootstrap 读取更新清单，见主仓 skill 的 `updater.md`。

## 分享下载链接

`https://app.xwink.fun/flair-bloom/download` 打开后自动测速并下载最新版 EXE，加 `?type=msi` 下载 MSI。历史公告链接带 `version` 参数，下载对应的版本。

## 打印海报与说明书

在产品页直接 Cmd+P / Ctrl+P，打印成两张 A4：第一张是宣发海报，第二张是使用说明，配色跟当前选的门派色走。纸张选 A4、勾选「背景图形」，页眉页脚不用手动关。

物料会被转发到论坛、群聊，那边限制站外链接与二维码，所以不放二维码、不做引流，每页底部只留一行纯文本下载地址，按打印时所在站点现算。海报的骚话只取 `rumors` 前四条作者写的，不带玩家评论。打印排版在 `app/components/PrintKit.vue`，文案与页面共用 `app/utils/content.ts`，改一处两边一起变。

## 本地开发

```sh
cd apps/site
# 私有制品库凭据写用户级 ~/.npmrc（pnpm 11 不展开项目级 .npmrc 里的环境变量）
pnpm config set --location=user //npm.cnb.cool/x-wink/playground/npm/-/packages/:_authToken <令牌>
pnpm install
pnpm dev          # http://localhost:3900/flair-bloom/
pnpm typecheck && pnpm build
```

## 归档与重定向

本目录已停止独立发布（`.github/workflows/site.yml` 与服务器公钥文件已移除，不再推 `site-v*` tag）。服务器上的 `/etc/nginx/vhost.d/app.xwink.fun/flair-bloom.conf` 改为按 `deploy/flair-bloom.conf` 301 重定向至 `https://qzh.xwink.fun/`，历史分享的 `/flair-bloom/download?type=msi&version=...` 保留查询参数由新官网承接。

## 服务器开通（一次性，需要 root）

前提：xwink-console 的 app-site 单元已上线，`/etc/nginx/vhost.d/app.xwink.fun/` 存在。

1. 建部署用户与目录。CI 用这个用户上传与切换版本，它没有 sudo：

   ```sh
   useradd --system --create-home --shell /bin/bash flair-bloom
   install -d -o flair-bloom -g flair-bloom /opt/flair-bloom
   # 把 CI 部署公钥写进 /home/flair-bloom/.ssh/authorized_keys
   ```

2. 守护式下发 nginx 片段。它几乎不变，不交给 CI：能改它的密钥就等同 root。

   ```sh
   winkops edit /etc/nginx/vhost.d/app.xwink.fun/flair-bloom.conf --file apps/site/deploy/flair-bloom.conf \
     --validate 'nginx -t' --reload 'systemctl reload nginx' -c <连接配置>
   ```

3. GitHub 配置 secrets，分两级：
   - `production` 环境，部署来源只允许 `site-v*` tag：`SITE_DEPLOY_HOST`、`SITE_DEPLOY_PORT`、`SITE_DEPLOY_USER`（`flair-bloom`）、`SITE_DEPLOY_SSH_KEY`。私钥只存在这里，公钥在服务器 `authorized_keys`，本地不留副本。
   - 仓库级：`XWINK_NPM_TOKEN`，私有制品库只读令牌。构建任务不绑定环境，放进环境就读不到。

4. 推第一个 `site-v*` tag。

已经跑过发布镜像的机器还要收尾一次：`systemctl disable --now flair-bloom-mirror.timer flair-bloom-mirror.service`，删掉 `/etc/systemd/system/flair-bloom-mirror.*` 与 `/opt/flair-bloom/mirror`、`/opt/flair-bloom/mirror-app`。
