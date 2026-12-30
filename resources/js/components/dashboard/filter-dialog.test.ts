import { describe, expect, it, vi } from 'vite-plus/test';
import { readValues } from './filter-dialog';

vi.mock('@inertiajs/react', () => ({ router: {} }));

describe('readValues', () => {
    it('reads one value, also with a comma', () => {
        expect(readValues(' Washington, D.C. ', [])).toEqual(['Washington, D.C.']);
        expect(readValues('Canada, Mexico', ['Canada'])).toEqual(['Canada, Mexico']);
    });

    it('keeps the values of a filter with many values', () => {
        expect(readValues('Canada, Mexico, ', ['Canada', 'Mexico', 'Spain'])).toEqual(['Canada', 'Mexico']);
    });

    it('ignores spaces', () => {
        expect(readValues('   ', [])).toEqual([]);
    });
});
