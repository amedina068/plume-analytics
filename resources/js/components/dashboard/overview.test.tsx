import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vite-plus/test';
import { Change, sentence } from './overview';

vi.mock('@inertiajs/react', () => ({ router: {} }));

describe('sentence', () => {
    it('agrees with the number', () => {
        expect(sentence('visitors', 1)).toBe('1 unique visitor');
        expect(sentence('visitors', 1200)).toBe('1,200 unique visitors');
        expect(sentence('bounce_rate', 1)).toBe('1% bounce rate');
    });
});

describe('Change', () => {
    it('is easy to read when it is large', () => {
        expect(renderToStaticMarkup(<Change metric="visits" now={1300} before={10} shown />)).toContain('12,900%');
    });
});
