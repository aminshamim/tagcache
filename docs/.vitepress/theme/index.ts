import { h } from 'vue'
import DefaultTheme from 'vitepress/theme'
import '@fontsource-variable/space-grotesk'
import '@fontsource-variable/jetbrains-mono'
import BenchBars from './BenchBars.vue'
import Connect from './Connect.vue'
import HomeHero from './HomeHero.vue'
import './custom.css'

export default {
  extends: DefaultTheme,
  // The home page gets the hero from tagcache.hrr.bd above its feature cards, and the logo grids below them.
  Layout: () => h(DefaultTheme.Layout, null, {
    'home-hero-before': () => h(HomeHero),
    'home-features-after': () => h(Connect),
  }),
  enhanceApp({ app }) {
    app.component('BenchBars', BenchBars)
  },
}
