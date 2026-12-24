import inertia from '@inertiajs/vite';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import laravel from 'laravel-vite-plugin';
import { defineConfig, lazyPlugins } from 'vite-plus';
import { VitePWA } from 'vite-plugin-pwa';

export default defineConfig(({ isSsrBuild }) => ({
    lint: {
        ignorePatterns: ['public/**', 'bootstrap/ssr/**', 'storage/**', 'target/**', 'workers/**'],
        options: { denyWarnings: true, typeAware: true, typeCheck: true },
    },
    fmt: {
        printWidth: 120,
        tabWidth: 4,
        singleQuote: true,
        ignorePatterns: ['**/*.md', 'resources/views/**', 'workers/**', 'public/draco/**', 'tests/fixtures/**'],
    },
    plugins: lazyPlugins(() => [
        laravel({
            input: 'resources/js/app.tsx',
            refresh: ['resources/views/**'],
            detectTls: false,
        }),
        inertia(),
        react(),
        tailwindcss(),
        ...(!isSsrBuild
            ? [
                  VitePWA({
                      registerType: 'autoUpdate',
                      injectRegister: false,
                      outDir: 'public/build',
                      manifest: {
                          name: 'Bonds',
                          short_name: 'Bonds',
                          description: 'Tabungan bersama otomatis dari notifikasi email rekening bank.',
                          start_url: '/',
                          scope: '/',
                          display: 'standalone',
                          theme_color: '#0B0B0D',
                          background_color: '#0B0B0D',
                          icons: [
                              {
                                  src: '/icons/icon-192.png',
                                  sizes: '192x192',
                                  type: 'image/png',
                              },
                              {
                                  src: '/icons/icon-512.png',
                                  sizes: '512x512',
                                  type: 'image/png',
                              },
                              {
                                  src: '/icons/icon.svg',
                                  sizes: 'any',
                                  type: 'image/svg+xml',
                                  purpose: 'any maskable',
                              },
                          ],
                      },
                      workbox: {
                          // Never intercept authenticated Inertia HTML/JSON navigations.
                          navigateFallback: null,
                          globPatterns: ['**/*.{js,css,svg,png,woff2,glb,wasm}'],
                          cleanupOutdatedCaches: true,
                      },
                  }),
              ]
            : []),
    ]),
    ssr: isSsrBuild ? { noExternal: true } : undefined,
    server: {
        host: 'localhost',
        watch: { ignored: ['**/storage/**', '**/target/**'] },
    },
}));
