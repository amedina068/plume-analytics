import { describe, expect, it, vi } from 'vite-plus/test';
import { rank } from './command-menu';

vi.mock('@inertiajs/react', () => ({ router: {} }));

describe('rank', () => {
    it('searches in the name and the keywords, and not in the address', () => {
        expect(rank('/sites/example.com', 'exam', ['example.com'])).toBeGreaterThan(0);
        expect(rank('/sites/example.com', 'sites', ['example.com'])).toBe(0);
        expect(rank('/account', 'password', ['Account', 'password'])).toBeGreaterThan(0);
    });
});
