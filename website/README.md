# FixStock 官网

基于 [VitePress](https://vitepress.dev/) 的静态官网、下载页与使用文档，自动部署到 GitHub Pages。

线上地址：<https://qianchengyuan.github.io/FixStock/>

## 本地开发

```bash
cd website
npm install
npm run docs:dev
```

本地预览默认地址：<http://localhost:5173/FixStock/>

## 构建

```bash
npm run docs:build
npm run docs:preview
```

构建产物输出在 `website/.vitepress/dist/`。

## 目录

```text
website/
├─ index.md                 官网首页
├─ features.md              功能特性
├─ download.md              下载中心
├─ changelog.md             更新日志
├─ guide/                   使用文档
├─ public/                  图标与真实界面截图
└─ .vitepress/
   ├─ config.mts            导航、侧边栏、搜索与 SEO
   └─ theme/                主题样式与 ReleasePanel 组件
```

## 版本信息与下载按钮

`ReleasePanel.vue` 会在页面加载时请求 GitHub Releases 最新版 API：

- 成功时显示最新版本号、发布日期、文件大小与下载链接
- 离线或 API 限流时使用组件内置的版本快照，下载地址仍指向 `releases/latest/download/FixStock.exe`
- 发布新版本后无需修改网站代码；如需同步离线快照，可更新 `ReleasePanel.vue` 中的 `fallback`

## 自动部署

`.github/workflows/pages.yml` 在以下情况触发：

- `master` 分支上 `website/**` 或工作流文件发生变化
- 手动执行 `workflow_dispatch`

部署流程：`npm ci` → `npm run docs:build` → 上传 Pages 产物 → 部署到 `github-pages` 环境。

## 截图更新

`public/screenshots/` 下为 FixStock 实际运行界面截图（1638×972 WebP）。界面有较大更新时，可用新版真实截图替换同名文件；首页与文档会自动引用。

