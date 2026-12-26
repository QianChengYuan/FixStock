<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { withBase } from 'vitepress'

defineProps<{ compact?: boolean }>()

type ReleaseAsset = {
  name: string
  browser_download_url: string
  size?: number
}

type ReleaseInfo = {
  tag_name: string
  name?: string
  html_url: string
  published_at?: string
  assets: ReleaseAsset[]
}

const fallback: ReleaseInfo = {
  tag_name: 'v1.3.0',
  name: 'FixStock v1.3.0',
  html_url: 'https://github.com/QianChengYuan/FixStock/releases/tag/v1.3.0',
  published_at: '2026-12-26T21:53:48Z',
  assets: [
    {
      name: 'FixStock.exe',
      browser_download_url:
        'https://github.com/QianChengYuan/FixStock/releases/download/v1.3.0/FixStock.exe',
      size: 23157248
    },
    {
      name: 'FixStock.exe.sha256',
      browser_download_url:
        'https://github.com/QianChengYuan/FixStock/releases/download/v1.3.0/FixStock.exe.sha256',
      size: 84
    }
  ]
}

const release = ref<ReleaseInfo>(fallback)
const loading = ref(true)
const live = ref(false)

onMounted(async () => {
  try {
    const response = await fetch(
      'https://api.github.com/repos/QianChengYuan/FixStock/releases/latest',
      { headers: { Accept: 'application/vnd.github+json' } }
    )
    if (!response.ok) return
    const data = (await response.json()) as ReleaseInfo
    if (data?.tag_name && data?.assets?.length) {
      release.value = data
      live.value = true
    }
  } catch {
    // 离线或 GitHub API 限流时使用内置的最新版本快照。
  } finally {
    loading.value = false
  }
})

const version = computed(() => release.value.tag_name || 'v1.3.0')
const exeAsset = computed(() => release.value.assets.find((asset) => asset.name === 'FixStock.exe'))
const shaAsset = computed(() =>
  release.value.assets.find((asset) => asset.name === 'FixStock.exe.sha256')
)
const exeUrl = computed(
  () =>
    exeAsset.value?.browser_download_url ||
    'https://github.com/QianChengYuan/FixStock/releases/latest/download/FixStock.exe'
)
const shaUrl = computed(
  () =>
    shaAsset.value?.browser_download_url ||
    'https://github.com/QianChengYuan/FixStock/releases/latest/download/FixStock.exe.sha256'
)
const releaseUrl = computed(
  () => release.value.html_url || 'https://github.com/QianChengYuan/FixStock/releases/latest'
)
const published = computed(() => {
  if (!release.value.published_at) return ''
  return release.value.published_at.slice(0, 10)
})
const size = computed(() => {
  const bytes = exeAsset.value?.size
  if (!bytes) return ''
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`
})
</script>

<template>
  <div v-if="compact" class="fs-release-strip">
    <span class="fs-release-dot" aria-hidden="true"></span>
    <span class="fs-release-strip__text">
      最新版本 <strong>{{ version }}</strong>
      <span v-if="published" class="fs-release-strip__muted"> · {{ published }} 发布</span>
    </span>
    <a class="fs-btn fs-btn--primary fs-btn--small" :href="exeUrl" target="_blank" rel="noreferrer">
      下载 Windows 版
    </a>
    <a class="fs-text-link" :href="withBase('/download')">全部下载方式 →</a>
  </div>

  <div v-else class="fs-release-card">
    <div class="fs-release-card__brand">
      <img :src="withBase('/icon.png')" alt="FixStock" width="64" height="64" />
      <div>
        <div class="fs-release-card__eyebrow">Windows 桌面客户端</div>
        <h2>FixStock <span>{{ version }}</span></h2>
        <p v-if="published">最新正式版 · {{ published }} 发布<span v-if="size"> · {{ size }}</span></p>
        <p v-else>正在读取版本信息…</p>
      </div>
    </div>

    <div class="fs-release-card__actions">
      <a class="fs-btn fs-btn--primary fs-btn--large" :href="exeUrl" target="_blank" rel="noreferrer">
        下载 FixStock.exe
      </a>
      <a class="fs-btn fs-btn--ghost" :href="releaseUrl" target="_blank" rel="noreferrer">
        查看 Release
      </a>
    </div>

    <div class="fs-release-card__meta">
      <span>Windows 10 / 11 · 64 位</span>
      <span>无需额外运行环境</span>
      <a :href="shaUrl" target="_blank" rel="noreferrer">SHA-256 校验文件</a>
      <span class="fs-release-card__status" :class="{ 'is-live': live }">
        <i></i>{{ live ? '版本信息已同步自 GitHub Releases' : '内置版本快照 · 下载地址始终指向最新 Release' }}
      </span>
    </div>
  </div>
</template>
