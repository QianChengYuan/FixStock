import { defineConfig } from 'vitepress'

const repo = 'https://github.com/QianChengYuan/FixStock'
const site = 'https://qianchengyuan.github.io/FixStock'

export default defineConfig({
  lang: 'zh-CN',
  title: 'FixStock',
  titleTemplate: ':title · FixStock',
  description:
    'FixStock 是面向手机维修门店的桌面进销存系统，覆盖维修工单、配件库存、采购、销售、回收、客户与经营报表。',
  base: '/FixStock/',
  cleanUrls: true,
  lastUpdated: true,
  srcExclude: ['README.md'],
  head: [
    ['link', { rel: 'icon', type: 'image/png', href: '/FixStock/icon.png' }],
    ['meta', { name: 'theme-color', content: '#2563eb' }],
    ['meta', { property: 'og:type', content: 'website' }],
    ['meta', { property: 'og:site_name', content: 'FixStock' }],
    ['meta', { property: 'og:title', content: 'FixStock · 手机维修进销存一体化' }],
    [
      'meta',
      {
        property: 'og:description',
        content: '覆盖维修工单、配件库存、采购、销售、回收与经营报表的本地桌面工作台。'
      }
    ],
    ['meta', { property: 'og:image', content: `${site}/screenshots/dashboard.webp` }],
    ['meta', { name: 'twitter:card', content: 'summary_large_image' }],
    ['meta', { name: 'twitter:title', content: 'FixStock · 手机维修进销存一体化' }],
    ['meta', { name: 'twitter:image', content: `${site}/screenshots/dashboard.webp` }]
  ],
  themeConfig: {
    logo: { src: '/icon.png', alt: 'FixStock' },
    siteTitle: 'FixStock',
    nav: [
      { text: '首页', link: '/' },
      { text: '功能特性', link: '/features' },
      { text: '下载', link: '/download' },
      { text: '使用文档', link: '/guide/', activeMatch: '/guide/' },
      { text: '更新日志', link: '/changelog' }
    ],
    sidebar: {
      '/guide/': [
        {
          text: '开始使用',
          items: [
            { text: '使用文档概览', link: '/guide/' },
            { text: '安装与首次启动', link: '/guide/quick-start' }
          ]
        },
        {
          text: '业务操作',
          items: [
            { text: '维修工单', link: '/guide/repair' },
            { text: '配件库存与采购', link: '/guide/inventory' },
            { text: '销售开单', link: '/guide/sales' },
            { text: '客户、供应商与回收', link: '/guide/customers-recycle' },
            { text: '数据、备份与清空', link: '/guide/data-management' },
            { text: '设置与软件更新', link: '/guide/settings' }
          ]
        },
        {
          text: '帮助',
          items: [{ text: '常见问题', link: '/guide/faq' }]
        }
      ]
    },
    socialLinks: [{ icon: 'github', link: repo }],
    search: {
      provider: 'local',
      options: {
        translations: {
          button: { buttonText: '搜索文档', buttonAriaLabel: '搜索文档' },
          modal: {
            displayDetails: '显示详情',
            resetButtonTitle: '清除查询条件',
            backButtonTitle: '关闭搜索',
            noResultsText: '没有找到相关结果',
            footer: {
              selectText: '选择',
              navigateText: '切换',
              closeText: '关闭'
            }
          }
        }
      }
    },
    editLink: {
      pattern: `${repo}/edit/master/website/:path`,
      text: '在 GitHub 编辑此页'
    },
    lastUpdated: {
      text: '最后更新',
      formatOptions: { dateStyle: 'short', timeStyle: 'short' }
    },
    docFooter: { prev: '上一篇', next: '下一篇' },
    outline: { label: '本页目录', level: [2, 3] },
    returnToTopLabel: '回到顶部',
    sidebarMenuLabel: '菜单',
    darkModeSwitchLabel: '外观',
    lightModeSwitchTitle: '切换到浅色',
    darkModeSwitchTitle: '切换到深色',
    notFound: {
      title: '页面不存在',
      quote: '这个页面可能已经移动或被删除。',
      linkLabel: '返回首页',
      linkText: '返回首页'
    },
    footer: {
      message: '本地优先 · 数据自主可控 · 基于 Apache License 2.0 开源',
      copyright: 'Copyright © 2026 QianChengYuan · FixStock'
    }
  }
})
