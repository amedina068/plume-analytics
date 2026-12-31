import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vite-plus/test';
import { DIMENSIONS, type Site } from '@/lib/dashboard';
import { Rows } from './breakdown';

vi.mock('@inertiajs/react', () => ({ router: {} }));

describe('Mark', () => {
    // Anyone can send an event with these names. Each one is also a property of all objects.
    it.each(['constructor', '__proto__', 'Constructor', 'constructor 1.0', 'toString'])(
        'shows a row for %s',
        (value) => {
            for (const dimension of [...Object.keys(DIMENSIONS), 'event', 'prop:plan', `prop:${value}`]) {
                const row = { dimensions: [value], metrics: [1] };
                const html = renderToStaticMarkup(
                    <Rows
                        rows={[row]}
                        dimension={dimension}
                        metrics={['visitors']}
                        site={{ domain: 'a.test' } as Site}
                    />,
                );
                expect(html).toContain(`<span title="${value}"`);
            }
        },
    );
});
