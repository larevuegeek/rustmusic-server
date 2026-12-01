import { error, redirect } from '@sveltejs/kit';
import type { LayoutLoad } from './$types';
import { get } from 'svelte/store';

import { ready, t } from '$lib/i18n/i18n';

export const ssr = false;

// L'adresse n'est lue qu'à l'ouverture (`untrack`) : sinon chaque navigation relancerait
// ce load, et derrière lui toute la chaîne des layouts (compte, bibliothèques, réglages).
export const load: LayoutLoad = async ({ fetch, url, untrack }) => {
	const path = untrack(() => url.pathname);
	// Dictionnaires chargés avant l'affichage : pas de clés brutes à l'écran
	await ready();
	const res = await fetch('/api/install/check');

	if (!res.ok) {
		error(503, get(t)('server.error_server_unavailable'));
	}

	const installed: boolean = await res.json();

	if (!installed && !path.startsWith('/install')) {
		redirect(307, '/install');
	}

	if (installed && path.startsWith('/install')) {
		redirect(307, '/auth/login');
	}

	return { installed };
};
