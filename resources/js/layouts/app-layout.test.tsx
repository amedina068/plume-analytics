import type { ReactNode } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { beforeEach, describe, expect, it, vi } from 'vite-plus/test';
import Show from '@/pages/Sites/Show';
import AppLayout from './app-layout';

const shared = vi.hoisted(() => ({
    user: 'ana@example.com' as string | null,
    admin: true,
    update: null,
    version: '1',
}));

vi.mock('@inertiajs/react', () => ({
    Head: () => null,
    Link: ({ href, children, ...props }: { href: string; children: ReactNode }) => (
        <a href={href} {...props}>
            {children}
        </a>
    ),
    router: {},
    useForm: () => ({ data: {}, errors: {} }),
    usePage: () => ({ url: '/', props: shared, flash: {} }),
}));

vi.mock('@/components/dashboard/live-count', async (original) => ({
    ...(await original<typeof import('@/components/dashboard/live-count')>()),
    useLive: () => ({ current: 12, tick: 0, offline: false, refresh: () => undefined }),
}));

const site = { domain: 'example.com', base: '/sites/example.com', timezone: 'UTC', currency: 'USD', public: false };

function dashboard(change: object = {}): string {
    const props = {
        site: { ...site, ...change },
        has_revenue: false,
        funnels: [],
        segments: [],
        notes: [],
        has_data: true,
        has_visits: true,
        is_new: false,
        last_view: null,
        can_edit: true,
        has_searches: false,
        uses_db_ip: false,
        has_cities: true,
        sites: ['example.com', 'example.org'],
        app_url: 'https://stats.example.com',
    };

    return renderToStaticMarkup(<Show {...props} />);
}

const header = (html: string) => /<header.*?<\/header>/s.exec(html)?.[0] ?? '';
const main = (html: string) => /<main.*<\/main>/s.exec(html)?.[0] ?? '';
const links = (html: string) => [...html.matchAll(/href="([^"]+)"/g)].map((match) => match[1]);

beforeEach(() => {
    vi.stubGlobal('window', { location: new URL('https://stats.example.com/sites/example.com') });
    shared.user = 'ana@example.com';
});

describe('the top bar of the dashboard', () => {
    it('has the site, the current visitors, the filter and the period', () => {
        const bar = header(dashboard());

        expect(bar).toContain('/favicon.svg');
        expect(bar).toMatch(/<h1.*example\.com.*<\/h1>/s);
        expect(bar).toContain('12</strong> current visitors');
        expect(bar).toContain('Filter');
        expect(bar).toContain('Last 28 days');
        expect(bar).toContain('ana@example.com');
    });

    it('has no links to the sections, and no side bar', () => {
        const html = dashboard();

        expect(links(header(html))).toEqual(['/', '/sites/example.com/settings']);
        expect(html).not.toContain('<aside');
    });

    it('keeps each section on the page', () => {
        const page = main(dashboard());

        for (const id of ['overview', 'sources', 'pages', 'locations', 'devices', 'goals']) {
            expect(page).toContain(`id="${id}"`);
        }
    });

    it('shows no menus of Plume on a shared page', () => {
        const bar = header(dashboard({ base: '/share/token' }));

        expect(bar).toContain('Last 28 days');
        expect(bar).not.toContain('/favicon.svg');
        expect(bar).not.toContain('ana@example.com');
    });
});

describe('the top bar of the other pages', () => {
    it('has the logo and the menu of the person', () => {
        const bar = header(renderToStaticMarkup(<AppLayout>Text</AppLayout>));

        expect(links(bar)).toEqual(['/']);
        expect(bar).toContain('ana@example.com');
        expect(bar).toContain('aria-label="Go to…"');
    });

    it('lets a guest log in', () => {
        shared.user = null;
        const bar = header(renderToStaticMarkup(<AppLayout>Text</AppLayout>));

        expect(links(bar)).toEqual(['/', '/login']);
        expect(bar).not.toContain('Go to…');
    });
});
