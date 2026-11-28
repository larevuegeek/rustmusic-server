import { error, redirect } from '@sveltejs/kit';
import type { LayoutLoad } from './$types';

export const ssr = false;

export const load: LayoutLoad = async ({ fetch, url }) => {
	const res = await fetch('/api/install/check');

	if (!res.ok) {
		error(503, 'Serveur indisponible');
	}

	const installed: boolean = await res.json();

	if (!installed && !url.pathname.startsWith('/install')) {
		redirect(307, '/install');
	}

	if (installed && url.pathname.startsWith('/install')) {
		redirect(307, '/auth/login');
	}

	return { installed };
};
