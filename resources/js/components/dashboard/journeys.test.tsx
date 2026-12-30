import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vite-plus/test';
import type { Site, View } from '@/lib/dashboard';
import { Journeys } from './journeys';

vi.mock('@inertiajs/react', () => ({ router: {} }));
vi.mock('@/lib/stats', () => ({
    csrfToken: () => '',
    useReport: () => ({ data: null, error: 'The period is not valid.', loading: false, retry: () => undefined }),
}));

describe('Journeys', () => {
    it('keeps the controls when the report has an error', () => {
        const html = renderToStaticMarkup(
            <Journeys
                site={{ domain: 'example.com', base: '/sites/example.com' } as Site}
                view={{ period: '28d', filters: [] } as unknown as View}
                change={() => undefined}
                tick={0}
            />,
        );

        expect(html).toContain('The period is not valid.');
        expect(html).toContain('Direction of the journey');
    });
});
