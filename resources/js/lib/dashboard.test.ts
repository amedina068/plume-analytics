import { afterEach, describe, expect, it, vi } from 'vite-plus/test';
import { dimensionLabel, hasGoal, intervals, readView, type View, withFilter } from './dashboard';
import type { Filter } from './stats';

vi.mock('@inertiajs/react', () => ({ router: {} }));

function read(search: string, start: Partial<Parameters<typeof readView>[0]> = {}): View {
    vi.stubGlobal('window', { location: { search, pathname: '/sites/example.com' } });
    return readView({ isNew: false, saved: null, ...start });
}
const filters = (...values: unknown[]) =>
    read(`?${new URLSearchParams(values.map((value) => ['f', JSON.stringify(value)])).toString()}`).filters;

afterEach(() => vi.unstubAllGlobals());

describe('dimensionLabel', () => {
    it('gives a text for each name', () => {
        expect(dimensionLabel('utm_source')).not.toBe('utm_source');
        for (const name of ['constructor', '__proto__']) {
            expect(dimensionLabel(name)).toBe(name);
            expect(dimensionLabel(`prop:${name}`)).toBe(name);
        }
    });
});

describe('readView', () => {
    it('opens the last view of the person', () => {
        const saved = { period: '7d', comparison: 'none', metric: 'visits' };
        expect(read('', { saved })).toMatchObject(saved);
        expect(read('', { saved, isNew: true }).period).toBe('today');
        // An address with parameters is a complete view.
        expect(read('?period=year', { saved })).toMatchObject({ period: 'year', comparison: 'previous_period' });
    });

    it('accepts only a period that exists', () => {
        expect(read('?period=2w').period).toBe('28d');
        expect(read('?period=custom&from=2026-01-01&to=2026-01-31')).toMatchObject({
            period: 'custom',
            from: '2026-01-01',
            to: '2026-01-31',
        });
        expect(read('?period=custom&from=2026-02-30&to=2026-03-31').period).toBe('28d');
        expect(read('?period=custom&from=2026-02-02&to=2026-02-01').period).toBe('28d');
    });

    it('accepts only a comparison that exists', () => {
        expect(read('?period=28d&comparison=none').comparison).toBe('none');
        expect(read('?period=28d&comparison=last_week').comparison).toBe('previous_period');
    });

    it('ignores a filter that is not correct', () => {
        const good = ['country', 'is', ['MX', 'US']];
        expect(filters(good)).toEqual([good]);
        expect(
            filters(
                [null, 'is', ['x']],
                ['country', 'equals', ['MX']],
                ['country', 'is', 'MX'],
                ['country', 'is', []],
                ['country', 'is', [null]],
                'country',
                null,
            ),
        ).toEqual([]);
        expect(read('?f=[').filters).toEqual([]);
    });
});

describe('the filters', () => {
    const country: Filter = ['country', 'is', ['MX']];

    it('has one filter for each dimension', () => {
        const page: Filter = ['page', 'is', ['/']];
        expect(withFilter([country, page], ['country', 'is', ['US']])).toEqual([page, ['country', 'is', ['US']]]);
    });

    it('knows the filters that make conversions', () => {
        expect(hasGoal([country])).toBe(false);
        expect(hasGoal([['goal', 'is', ['Signup']]])).toBe(true);
        expect(hasGoal([['prop:plan', 'is', ['team']]])).toBe(true);
    });
});

describe('intervals', () => {
    it('agrees with the length of the period', () => {
        const custom = (from: string, to: string) => intervals({ ...read(''), period: 'custom', from, to })[0];
        expect(custom('2026-01-01', '2026-01-01')).toBe('hour');
        expect(custom('2026-01-01', '2026-01-31')).toBe('day');
        expect(custom('2026-01-01', '2026-12-31')).toBe('month');
        expect(intervals({ ...read(''), period: 'realtime' })).toEqual(['minute']);
    });
});
