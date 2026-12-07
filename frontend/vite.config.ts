import tailwindcss from '@tailwindcss/vite';
import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vitest/config';

export default defineConfig({
	plugins: [
		tailwindcss(),
		sveltekit({
			compilerOptions: {
				// Force runes mode for the project, except for libraries. Can be removed in svelte 6.
				runes: ({ filename }) => filename.split(/[/\\]/).includes('node_modules') ? undefined : true
			},

			// Application monopage (ssr = false) : le build statique est embarqué
			// dans le binaire du serveur, qui renvoie index.html hors de /api.
			adapter: adapter({ fallback: 'index.html' })
		})
	],

	// Tests unitaires (npm test) : logique pure de src/, sans navigateur.
	test: {
		include: ['src/**/*.test.ts'],
		environment: 'node'
	},

	server: {
		// La version de l'interface est lue dans le Cargo.toml du serveur (config/whatsNew.ts).
		fs: { allow: ['.', '../backend/Cargo.toml'] },
		proxy: {
			// En dev, les appels /api/* partent vers le backend (Karbon).
			// changeOrigin: false garde le Host du navigateur (localhost:5173) :
			// la protection CSRF de Karbon compare l'Origin à ce Host, et la
			// forme courte ('/api': 'http://…') le réécrirait en localhost:3000,
			// ce qui ferait refuser tous les POST comme « cross-site ».
			'/api': {
				target: 'http://localhost:3000',
				changeOrigin: false
			}
		}
	}
});
