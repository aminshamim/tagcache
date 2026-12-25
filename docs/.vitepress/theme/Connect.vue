<script setup lang="ts">
// "Connect your app" and "Connect your agent": logo tiles linking to each guide.
// `mono` logos are single-colour SVGs drawn through a CSS mask so they follow the text colour.
import { withBase } from 'vitepress'

type Tile = { name: string; icon?: string; link: string; mono?: boolean; color?: string }
const sdk = (name: string, slug = name.toLowerCase()): Tile => ({ name, icon: slug, link: `/sdk/${slug}` })
const agent = (name: string, icon: string, anchor: string, color?: string, mono = true): Tile =>
  ({ name, icon, link: `/guide/mcp#${anchor}`, mono, color })

const apps: Tile[] = [
  { ...sdk('Rust'), mono: true }, sdk('JavaScript'), sdk('Python'), sdk('Go'), sdk('.NET', 'dotnet'),
  sdk('Java'), sdk('Kotlin'), sdk('PHP'), sdk('Swift'), { name: 'Mojo', link: '/sdk/mojo' },
]
const agents: Tile[] = [
  agent('Claude Code', 'claude-code', 'claude-code', '#d97757'),
  agent('Codex', 'codex', 'codex'),
  agent('Cursor', 'cursor', 'cursor'),
  agent('GitHub Copilot', 'copilot', 'visual-studio-code-and-github-copilot'),
  agent('Visual Studio Code', 'vscode', 'visual-studio-code-and-github-copilot', undefined, false),
  agent('Windsurf', 'windsurf', 'windsurf', '#5ee07f'),
  agent('Zed', 'zed', 'zed'),
  agent('Any MCP client', 'mcp', 'any-other-mcp-client', '#e08bf7'),
]
const groups = [
  { title: 'Connect your app', text: 'A client library for each language, all with the same methods. Each guide connects, stores a tagged value and invalidates it.', tiles: apps, cols: 5, more: 'All client libraries', link: '/sdk/' },
  { title: 'Connect your agent', text: 'The server binary includes an MCP server, so a coding agent can inspect the cache, read values and invalidate by tag.', tiles: agents, cols: 4, more: 'Agent setup guide', link: '/guide/mcp' },
]
</script>

<template>
  <div class="tc-connect">
    <section v-for="group in groups" :key="group.title">
      <div class="intro">
        <h2>{{ group.title }}</h2>
        <p>{{ group.text }}</p>
      </div>
      <div>
        <div class="grid" :style="{ '--cols': group.cols }">
          <a v-for="tile in group.tiles" :key="tile.name" class="tile" :href="withBase(tile.link)">
            <span v-if="!tile.icon" class="icon word">Mojo<i>🔥</i></span>
            <span v-else-if="tile.mono" class="icon mono" :style="{ color: tile.color, maskImage: `url(${withBase(`/icons/${tile.icon}.svg`)})`, WebkitMaskImage: `url(${withBase(`/icons/${tile.icon}.svg`)})` }" />
            <img v-else class="icon" :src="withBase(`/icons/${tile.icon}.svg`)" alt="" />
            <span>{{ tile.name }}</span>
          </a>
        </div>
        <a class="more" :href="withBase(group.link)">{{ group.more }} →</a>
      </div>
    </section>
  </div>
</template>

<style scoped>
.tc-connect { max-width: 1152px; margin: 0 auto; padding: 0 24px; }
section { display: grid; grid-template-columns: minmax(220px, 0.42fr) 1fr; gap: 48px; padding: 64px 0; border-top: 1px solid var(--vp-c-divider); }
h2 { margin: 0 0 10px; font-family: var(--tc-font-display); font-size: 26px; font-weight: 600; line-height: 1.2; color: var(--vp-c-text-1); }
.intro p { margin: 0; line-height: 1.7; color: var(--vp-c-text-2); }
.grid { display: grid; grid-template-columns: repeat(var(--cols), minmax(0, 1fr)); gap: 12px; }
.tile { display: flex; flex-direction: column; align-items: center; gap: 14px; padding: 22px 8px 18px; border-radius: 14px; border: 1px solid var(--vp-c-divider); background: var(--vp-c-bg-soft); color: var(--vp-c-text-1); font-weight: 500; font-size: 15px; text-align: center; text-decoration: none; transition: border-color 0.2s, transform 0.2s; }
.tile:hover { border-color: var(--vp-c-brand-1); transform: translateY(-2px); }
.icon { display: block; width: 44px; height: 44px; object-fit: contain; }
.mono { background: currentColor; mask: center / contain no-repeat; -webkit-mask: center / contain no-repeat; }
.word { display: flex; align-items: center; justify-content: center; border-radius: 8px; background: #1d2126; color: #f5fff8; font-size: 12px; font-weight: 600; }
.word i { font-style: normal; font-size: 10px; }
.more { display: inline-block; margin-top: 22px; font-weight: 600; color: var(--vp-c-brand-1); text-decoration: none; }
.more:hover { text-decoration: underline; }
@media (max-width: 860px) {
  section { grid-template-columns: 1fr; gap: 24px; padding: 44px 0; }
  .grid { grid-template-columns: repeat(auto-fill, minmax(120px, 1fr)); }
}
</style>
