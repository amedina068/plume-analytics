import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vite-plus/test';
import { COUNT_EVERY, LiveCount, REPORTS_EVERY } from './live-count';

const text = (html: string) =>
    html
        .replace(/<[^>]+>/g, ' ')
        .replace(/\s+/g, ' ')
        .trim();

describe('LiveCount', () => {
    it('says how many visitors are on the site', () => {
        expect(text(renderToStaticMarkup(<LiveCount count={12} />))).toBe('12 current visitors');
        expect(text(renderToStaticMarkup(<LiveCount count={1} />))).toBe('1 current visitor');
        expect(text(renderToStaticMarkup(<LiveCount count={0} />))).toBe('0 current visitors');
        expect(text(renderToStaticMarkup(<LiveCount count={1234} />))).toBe('1,234 current visitors');
    });

    it('says what the number is in the short form too', () => {
        const html = renderToStaticMarkup(<LiveCount count={3} short />);

        expect(text(html)).toBe('3 now , current visitors');
        expect(html).toContain('<span class="sr-only">, current visitors</span>');
    });

    it('lights the dot only if somebody is on the site', () => {
        expect(renderToStaticMarkup(<LiveCount count={2} />)).toContain('bg-live');
        expect(renderToStaticMarkup(<LiveCount count={0} />)).not.toContain('bg-live');
    });

    it('takes the classes of the page that places it', () => {
        expect(renderToStaticMarkup(<LiveCount count={2} className="ml-auto" />)).toContain('ml-auto');
    });

    it('loads the count more often than the reports', () => {
        expect(COUNT_EVERY).toBeLessThanOrEqual(15_000);
        expect(REPORTS_EVERY).toBeGreaterThan(COUNT_EVERY);
    });
});
