import { defineConfig } from 'vitepress'

const repo = 'https://github.com/aminshamim/tagcache'
const sdks = ['Python', 'JavaScript', 'Rust', 'Go', '.NET', 'Java', 'Kotlin', 'PHP', 'Swift', 'Mojo']
const sdkPath = (name: string) => `/sdk/${name.toLowerCase().replace('.', 'dot')}`

// Set DOCS_BASE=/docs/ when the site is served from a sub-folder (the Pages workflow sets it).
const base = process.env.DOCS_BASE || '/'

export default defineConfig({
  base,
  lang: 'en-US',
  title: 'TagCache',
  description: 'A fast in-memory cache server with tag-based invalidation, a Redis-compatible port, clustering and client libraries in ten languages.',
  cleanUrls: true,
  ignoreDeadLinks: 'localhostLinks',
  lastUpdated: true,
  appearance: 'dark',
  head: [
    ['link', { rel: 'icon', type: 'image/png', href: `${base}logo.png` }],
    ['meta', { name: 'theme-color', content: '#050d0a' }],
  ],
  markdown: {
    config(md) {
      // The SDK pages include each library's README from sdk/<language>/. Relative links in those
      // files point at repository files, so send them to GitHub instead of leaving them dead.
      md.core.ruler.push('sdk-repo-links', (state) => {
        const page: string = state.env.relativePath || ''
        const match = /^sdk\/([^/]+)\.md$/.exec(page)
        if (!match) return
        const folder = { index: '', contract: '', dotnet: 'dotnet/' }[match[1]] ?? `${match[1]}/`
        const base = new URL(`sdk/${folder}`, `${repo}/tree/main/`)
        for (const block of state.tokens) {
          for (const token of block.children || []) {
            const href = token.type === 'link_open' && token.attrGet('href')
            if (href && !/^(#|\/|[a-z]+:)/i.test(href)) token.attrSet('href', new URL(href, base).href)
          }
        }
      })
    },
  },
  themeConfig: {
    logo: '/logo.png',
    nav: [
      { text: 'Guide', link: '/guide/getting-started', activeMatch: '/guide/' },
      { text: 'Reference', link: '/reference/http-api', activeMatch: '/reference/' },
      { text: 'Client libraries', link: '/sdk/', activeMatch: '/sdk/' },
      { text: 'AI agents', link: '/guide/mcp' },
      { text: 'Benchmarks', link: '/benchmarks' },
      { text: 'Website', link: 'https://tagcache.hrr.bd' },
    ],
    sidebar: [
      {
        text: 'Start here',
        items: [
          { text: 'What is TagCache?', link: '/guide/introduction' },
          { text: 'Getting started', link: '/guide/getting-started' },
          { text: 'Installation', link: '/guide/installation' },
          { text: 'Docker', link: '/guide/docker' },
        ],
      },
      {
        text: 'Running a server',
        items: [
          { text: 'Configuration', link: '/guide/configuration' },
          { text: 'Authentication and security', link: '/guide/authentication' },
          { text: 'Memory limit and eviction', link: '/guide/eviction' },
          { text: 'Clustering', link: '/guide/clustering' },
          { text: 'The dashboard', link: '/guide/dashboard' },
          { text: 'Tuning and limitations', link: '/guide/limitations' },
        ],
      },
      {
        text: 'Reference',
        items: [
          { text: 'HTTP JSON API', link: '/reference/http-api' },
          { text: 'TCP protocol', link: '/reference/tcp-protocol' },
          { text: 'Redis compatibility', link: '/reference/redis' },
          { text: 'Command line', link: '/reference/cli' },
        ],
      },
      {
        text: 'Client libraries',
        collapsed: false,
        items: [
          { text: 'Overview', link: '/sdk/' },
          ...sdks.map((name) => ({ text: name === '.NET' ? '.NET and ASP.NET Core' : name, link: sdkPath(name) })),
          { text: 'Shared behaviour', link: '/sdk/contract' },
        ],
      },
      {
        text: 'More',
        items: [
          { text: 'AI agents (MCP)', link: '/guide/mcp' },
          { text: 'Benchmarks', link: '/benchmarks' },
          { text: 'Development', link: '/guide/development' },
          { text: 'Releasing', link: '/guide/releasing' },
        ],
      },
    ],
    socialLinks: [{ icon: 'github', link: repo }],
    search: { provider: 'local' },
    editLink: { pattern: `${repo}/edit/main/docs/:path`, text: 'Edit this page on GitHub' },
    outline: { level: [2, 3] },
    footer: { message: 'Released under the MIT License.', copyright: 'TagCache' },
  },
})
