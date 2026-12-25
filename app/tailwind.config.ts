import type { Config } from 'tailwindcss';

export default {
  darkMode: 'class',
  content: ['./index.html', './src/**/*.{ts,tsx}'],
  theme: {
    extend: {
      colors: {
        page: '#050d0a',      // page background
        surface: '#0a1913',   // cards and panels
        raised: '#0f2219',    // hover / raised surface
        line: 'rgba(255,255,255,0.08)',
        onbrand: '#04140a',   // text on the green accent
        ink: '#f5fff8',
        brand: {
          primary: '#5ee07f',
          primaryDark: '#49cf6c',
          teal: '#5fd4e6',
          purple: '#e08bf7',
          blue: '#7fb2ff',
          amber: '#f2c14e',
          alt: '#173326'
        },
        // "gray" is the green-tinted neutral ramp, dark to light: low numbers are fills, high numbers are text
        gray: {
          50: '#07120d',
          100: '#0e2018',
          200: '#173326',
          300: '#21432f',
          400: '#6b8578',
          500: '#9fb8aa',
          600: '#a9c2b4',
          700: '#cfe2d6',
          800: '#f3fff7',
          900: '#f5fff8'
        },
        red: { 50: 'rgba(248,113,113,0.10)', 100: 'rgba(248,113,113,0.16)', 400: '#f87171', 500: '#ef4444', 600: '#dc2626', 700: '#b91c1c', 800: '#fecaca' },
      },
      borderRadius: {
        'xl2': '1.25rem'
      },
      boxShadow: {
        soft: '0 4px 12px -2px rgba(0,0,0,0.4)',
        glow: '0 8px 24px -8px rgba(94,224,127,0.45)'
      },
      fontFamily: {
        sans: ['"Inter Variable"', 'Inter', 'system-ui', 'sans-serif'],
        display: ['"Space Grotesk Variable"', '"Space Grotesk"', 'Inter', 'sans-serif'],
        mono: ['"JetBrains Mono Variable"', '"JetBrains Mono"', 'Menlo', 'monospace']
      },
      keyframes: {
        fadeIn: { '0%': { opacity: '0', transform: 'translateY(4px)' }, '100%': { opacity: '1', transform: 'translateY(0)' } },
      },
      animation: { 'fade-in': 'fadeIn .25s ease-out' }
    },
  },
  plugins: [],
} satisfies Config;
