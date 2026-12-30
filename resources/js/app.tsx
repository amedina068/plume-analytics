import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';
import { toast } from 'sonner';

void createInertiaApp({
    title: (title) => (title ? `${title} · Plume` : 'Plume'),
    progress: { color: 'var(--primary)' },
});

// A person with a keyboard or a screen reader goes to the first wrong field.
router.on('error', () => {
    setTimeout(() => document.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus());
});

router.on('networkError', (event) => {
    event.preventDefault();
    toast.error('Cannot connect to the server. Try again.');
});

// After an update, the server does not have the files that an open page still wants. A new load gets the new names.
// The view is in the address, so the person does not lose it. If the page just opened, a new load does not help.
if (typeof window !== 'undefined') {
    window.addEventListener('vite:preloadError', () => {
        if (performance.now() > 10_000) window.location.reload();
    });
}

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
