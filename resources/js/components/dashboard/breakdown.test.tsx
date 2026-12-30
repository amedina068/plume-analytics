import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vite-plus/test';
import type { Site } from '@/lib/dashboard';
import { Rows } from './breakdown';

vi.mock('@inertiajs/react', () => ({ router: {} }));

const rows = (onSelect?: () => void) =>
    renderToStaticMarkup(
        <Rows
            rows={[{ dimensions: ['plume analytics'], metrics: [12] }]}
            dimension="search"
            metrics={['clicks']}
            site={{ domain: 'example.com' } as Site}
            onSelect={onSelect}
        />,
    );

describe('Rows', () => {
    it('is a button only if a click does something', () => {
        expect(rows(() => undefined)).toContain('<button type="button" title="plume analytics"');
        expect(rows()).not.toContain('<button');
        expect(rows()).toContain('<span title="plume analytics"');
    });

    it('has a header for each row', () => {
        expect(rows()).toContain('<th scope="row"');
    });
});
