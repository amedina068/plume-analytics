import { afterEach, describe, expect, it } from 'vite-plus/test';
import { flag, formatMetric, formatRange, formatTime, setCurrency, valueName } from './format';

afterEach(() => setCurrency('USD'));

describe('formatMetric', () => {
    it('makes a large number short', () => {
        expect(formatMetric('visitors', 9_999)).toBe('9,999');
        expect(formatMetric('visitors', 12_345)).toBe('12.3K');
        expect(formatMetric('visitors', 12_345, true)).toBe('12,345');
    });

    it('shows a value that does not exist', () => {
        expect(formatMetric('visitors', null)).toBe('–');
        expect(formatMetric('bounce_rate', undefined)).toBe('–');
    });

    it('shows the unit', () => {
        expect(formatMetric('bounce_rate', 54)).toBe('54%');
        expect(formatMetric('conversion_rate', 1.234)).toBe('1.2%');
        expect(formatMetric('conversion_rate', 12.34)).toBe('12%');
        expect(formatMetric('visit_duration', 59)).toBe('59s');
        expect(formatMetric('visit_duration', 65)).toBe('1m 05s');
        expect(formatMetric('visit_duration', 3_720)).toBe('1h 2m');
        expect(formatMetric('views_per_visit', 2)).toBe('2.0');
    });

    it('uses the currency of the site', () => {
        expect(formatMetric('revenue', 20)).toBe('$20');
        expect(formatMetric('revenue', 19.9)).toBe('$19.90');
        expect(formatMetric('revenue', 12_345)).toBe('$12.3K');
        setCurrency('EUR');
        expect(formatMetric('revenue', 20)).toBe('€20');
    });
});

describe('the times', () => {
    it('does not change the time of the site', () => {
        expect(formatTime('2026-05-31 09:00:00', 'hour')).toMatch(/^9:00\sAM$/);
        expect(formatTime('2026-05-31', 'day')).toBe('May 31');
        expect(formatTime('2026-05-01', 'month', true)).toBe('May 2026');
        expect(formatTime('2026-05-25', 'week', true)).toBe('Week of Mon, May 25, 2026');
    });

    it('writes two days as one text', () => {
        expect(formatRange('2026-12-01', '2026-12-23')).toMatch(/^Dec 1\s–\s23, 2026$/);
        expect(formatRange('2026-12-01', '2026-12-01')).toBe('Dec 1, 2026');
    });
});

describe('the countries', () => {
    it('shows a name and a flag', () => {
        expect(valueName('country', 'MX')).toBe('Mexico');
        expect(valueName('country', '(not set)')).toBe('(not set)');
        expect(valueName('page', 'MX')).toBe('MX');
        expect(flag('MX')).toBe('🇲🇽');
        expect(flag('(not set)')).toBe('');
    });
});
