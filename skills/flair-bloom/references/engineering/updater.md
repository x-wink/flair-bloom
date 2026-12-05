# 自动更新、更新公告与发布基础设施

## 自动更新

- 开关存 `settings.json` 的 `autoUpdate`（缺省视为开启），后端 `bootstrap/update.rs` 与前端 `PanelApp` 读同一个键。
- `check_and_download(app, trigger)` 是唯一的检查入口。`CheckTrigger::Startup` 才受开关约束、且「已是最新」不出声；`Manual`（菜单「检查更新」或标题栏提示）一律下载——用户已经表达了更新意图，开关只管「自动」那一档。
- 不下载时发 `update-available` 让标题栏亮提示；下载完成发 `update-ready` 弹窗（含 Release 正文），可「稍后处理」或「重启并更新」，安装由 `apply_pending_update` 命令触发；下载包暂存 `{app_local_data_dir}/pending_update/`。
- `update-downloading` 带 `silent` 标志，启动期自动下载只画进度条不弹 toast。`UpdateLock` 防止重入。
- 更新器只升不降：坏版本无法「降级召回」，应急路径见 [release](release.md) 的「应急回退」。

## 加速代理与兜底

`tauri.conf.json` 的 updater endpoints 只配置第一方 `https://platform.xwink.fun/api/v1/client-bootstrap/flair-bloom`。检查更新时加 `updates=1`，由 Platform 解析 GitHub 发布清单并附带服务配置；同版本也读取配置，只有远端版本严格高于当前版本才下载。开发构建可以用 `FLAIR_BOOTSTRAP_URL` 指向无凭据、无查询参数的本机 HTTP 入口，正式构建不读取此覆盖。

安装包托管于 GitHub Releases。桌面端在开始下载前，从当前用户的网络并行请求同一安装包的前 256 KiB，候选包含代理和 GitHub 直连。首个有效完成的线路优先，测速最多等待 4.5 秒。测速失败就按预设顺序尝试。清单查询最多 12 秒，安装包下载另有 12 秒的连接和读取超时。首选线路的总时限按样本耗时和文件大小估算，留出四倍耗时与 10 秒余量，限制在 30 到 300 秒内。未测速成功的线路按次最多下载 300 秒。完整下载或验签失败时换线，全部失败才发送 `update-download-failed`。只代理本仓公开 Release 文件，完整包继续用 Tauri updater 公钥验签。

官网也从下载者的浏览器测速，候选使用支持跨域读取文件片段的代理。首条测通即由浏览器下载对应文件，测不出来就直接使用该文件的 GitHub 原地址。两端的线路、采样大小和测速时限共用 `apps/download-routes.json`。自家服务器只提供配置和静态产品页，安装包流量由 GitHub 和代理承担。

## 更新公告的两个来源不能混

菜单 / 关于里的「更新公告」（`UpdateNoticeDialog` 的 `mode='current'`）取 `panel/changelog.ts` 从随包内联的 `CHANGELOG.md` 切出的**当前运行版本**那一节，回答「我现在这版做了什么」；`mode='ready'` 才是刚下载完、还没装上的新版本的 `update.body`（来自 updater 接口）。两者若共用一个状态，用户在菜单里会看到一份自己还没装上的公告。

## Markdown 渲染

用户协议（`assets/EULA.md`）与更新公告（`update.body`）都由 `components/Markdown.tsx` 渲染，解析在同目录的 `markdown-parse.ts`（纯函数）。不引第三方库有两个硬理由：更新公告正文来自网络，任何走 `dangerouslySetInnerHTML` 的方案都会开出 XSS 面，这里只产出 React 元素、文本一律经 children 转义；现成渲染器会输出真的 `<a href>`，Tauri WebView 点一下就把面板导航走且无法返回，故链接只渲染文本、完整地址放 `title`（本应用未装 opener / shell 插件）。支持范围按两份文档实际用法划定：ATX 标题、`---` 分隔线、有序 / 无序列表（可嵌套）、段落、加粗、斜体、行内代码、链接；表格、引用块、围栏代码块、图片与内联嵌套不支持，超范围语法当普通文本显示。段落软换行按两侧是否为 CJK 决定要不要补空格。产品页 `apps/site` 直接引用这份解析器。

## 发布基础设施

| 职责         | 平台                               | 说明                                                                                                                                               |
| ------------ | ---------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| 安装包托管   | GitHub Releases                    | `.exe` / `.msi` / `.nsis.zip` + `.sig`                                                                                                             |
| updater 端点 | Platform 第一方 bootstrap          | 解析 GitHub Releases 的 `latest.json`，并下发服务配置；`tauri-action` 生成原始更新清单                                                              |
| 密钥         | GitHub Actions Secrets             | `TAURI_SIGNING_PRIVATE_KEY(_PASSWORD)`；许可证公钥 `FLAIR_LICENSE_PUBKEYS`（私钥在 billing，见 [profile-format](profile-format.md)） |
| CI 构建      | GitHub Actions `release.yml`       | 推 `v*` tag 触发 Windows x64 构建、发布 Draft                                                                                                      |
| Release 正文 | `CHANGELOG.md`                     | `scripts/extract-changelog.ts` 提取当前版本节                                                                                                      |
| 产品页       | app.xwink.fun/flair-bloom          | `apps/site` 纯静态 SSG；域名与 server 块归 xwink-console 仓的 app-site 单元                                                                        |
| 下载加速     | 预设 GitHub 代理和 GitHub 直连      | 桌面端和官网由下载者本机测速，更新清单由第一方 bootstrap 解析                                                                                   |

产品页提供 `/flair-bloom/`（介绍、下载、公告、支持）与 `/flair-bloom/privacy`（协议与数据政策），版本数据在浏览器里读取 GitHub Releases API，公开累计由第一方 bootstrap 指定的统计接口读取。`/flair-bloom/download` 自动测速并下载最新版 EXE，`?type=msi` 下 MSI，`version` 查询参数用于公告中的历史版本。产品页发版走 `site-v*` tag 与 `.github/workflows/site.yml`，详见 `apps/site/README.md`。
