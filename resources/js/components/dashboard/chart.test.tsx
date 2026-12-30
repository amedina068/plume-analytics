import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vite-plus/test';
import { Chart, lastDay } from './chart';

describe('lastDay', () => {
    const months = ['2025-11-01', '2025-12-01'];

    it('ends a point on the day before the next point', () => {
        expect(lastDay(months, 0, 'month', '2025-12-31')).toBe('2025-11-30');
        expect(lastDay(['2025-12-01', '2025-12-02'], 0, 'day', '2025-12-02')).toBe('2025-12-01');
    });

    it('ends the last point with the report, and not today', () => {
        expect(lastDay(months, 1, 'month', '2025-12-31')).toBe('2025-12-31');
    });
});

describe('Chart', () => {
    it('has a region for a screen reader before the person selects a point', () => {
        const report = {
            results: [{ dimensions: ['2025-12-01'], metrics: [4] }],
            meta: { time_labels: ['2025-12-01', '2025-12-02'], days: ['2025-12-01', '2025-12-02'] as [string, string] },
        };
        const html = renderToStaticMarkup(
            <Chart report={report} metric="visitors" unit="day" timezone="UTC" notes={[]} onSelect={() => undefined} />,
        );

        expect(html).toContain('<p role="status" class="sr-only"></p>');
    });
});
