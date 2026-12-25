<script setup lang="ts">
// The hero of tagcache.hrr.bd: the same copy, background and artwork. The rings layer is an
// animated WebP laid over the still base image.
import { withBase } from 'vitepress'
</script>

<template>
  <section class="tc-hero">
    <img class="bg" :src="withBase('/img/hero-bg.webp')" alt="" />
    <div class="wrap">
      <div class="copy">
        <p class="badge">Version 1.0.8 · Open source · Written in Rust</p>
        <h1>Clear related cache with <em>one tag.</em></h1>
        <p class="lead">
          TagCache is a fast in-memory cache server. Put tags on your keys, then remove a whole group in a single call.
        </p>
        <div class="cta">
          <a class="go" :href="withBase('/guide/getting-started')">Get started</a>
          <a class="gh" href="https://github.com/aminshamim/tagcache" target="_blank" rel="noopener noreferrer">View on GitHub</a>
        </div>
        <pre><b>$</b><code>brew install aminshamim/tap/tagcache</code></pre>
      </div>
      <div class="art">
        <img :src="withBase('/img/hero-base.webp')" width="1200" height="1120" alt="TagCache logo with tagged cache keys around it" />
        <img class="rings" :src="withBase('/img/hero-rings.webp')" width="780" height="728" alt="" />
      </div>
    </div>
  </section>
</template>

<style scoped>
.tc-hero { position: relative; overflow: hidden; background: #050d0a; color: #dcebe2; padding: 64px 24px 80px; margin-top: calc(var(--vp-nav-height) * -1); padding-top: calc(var(--vp-nav-height) + 64px); }
.bg { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; opacity: 0.9; }
.wrap { position: relative; z-index: 1; max-width: 1216px; margin: 0 auto; display: grid; grid-template-columns: 1fr 1fr; gap: 54px; align-items: center; }
.badge { display: inline-block; margin: 0 0 22px; padding: 7px 14px; border-radius: 999px; font: 12.5px/1.5 var(--vp-font-family-mono); color: #9df0b3; background: rgba(94, 224, 127, 0.1); border: 1px solid rgba(94, 224, 127, 0.35); }
h1 { margin: 0; font-family: var(--tc-font-display); font-weight: 700; font-size: clamp(40px, 5.4vw, 72px); line-height: 1.02; letter-spacing: -0.035em; color: #f5fff8; }
h1 em { font-style: normal; color: #5ee07f; }
.lead { margin: 22px 0 0; max-width: 520px; font-size: 20px; line-height: 1.6; color: #a9c2b4; }
.cta { display: flex; flex-wrap: wrap; gap: 12px; margin-top: 32px; }
.cta a { display: flex; align-items: center; height: 50px; padding: 0 26px; border-radius: 12px; font-weight: 650; text-decoration: none; transition: transform 0.15s, filter 0.15s; }
.cta a:hover { transform: translateY(-1px); filter: brightness(1.08); }
.go { color: #04140a; background: linear-gradient(135deg, #6bf08d, #2fb45a); box-shadow: 0 12px 34px -10px rgba(74, 222, 116, 0.65); }
.gh { color: #eefaf2; background: rgba(255, 255, 255, 0.05); border: 1px solid rgba(255, 255, 255, 0.2); }
pre { display: inline-flex; gap: 12px; max-width: 100%; margin: 28px 0 0; padding: 13px 18px; overflow: auto; border-radius: 12px; font: 14px/1.5 var(--vp-font-family-mono); color: #d6eadd; background: rgba(2, 8, 6, 0.75); border: 1px solid rgba(255, 255, 255, 0.1); }
pre b { color: #5ee07f; }
.art { position: relative; width: 100%; max-width: 600px; margin: 0 auto; }
.art img { display: block; width: 100%; height: auto; }
.art .rings { position: absolute; inset: 0; height: 100%; }
@media (max-width: 860px) {
  .wrap { grid-template-columns: 1fr; }
  .art { order: -1; max-width: 420px; }
}
</style>
