import DefaultTheme from 'vitepress/theme'
import type { Theme } from 'vitepress'
import ReleasePanel from './components/ReleasePanel.vue'
import './custom.css'

export default {
  extends: DefaultTheme,
  enhanceApp({ app }) {
    app.component('ReleasePanel', ReleasePanel)
  }
} satisfies Theme

