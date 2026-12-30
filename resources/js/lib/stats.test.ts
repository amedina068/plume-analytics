import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';
import { csrfToken, fetchReport } from './stats';

const load = () => fetchReport('/query', { metrics: ['visitors'], period: '28d' }, new AbortController().signal);
const answer = (body: string, status = 200) =>
    vi.stubGlobal('fetch', () => Promise.resolve(new Response(body, { status })));

beforeEach(() => vi.stubGlobal('document', { cookie: 'a=1; XSRF-TOKEN=x%3D%3D; b=2' }));
afterEach(() => vi.unstubAllGlobals());

describe('fetchReport', () => {
    it('returns the report', async () => {
        answer('{"results":[]}');
        expect(await load()).toEqual({ results: [] });
    });

    it('shows the reason of the server', async () => {
        answer('{"error":"The period is not valid."}', 400);
        await expect(load()).rejects.toThrow('The period is not valid.');
        answer('{"message":"Too many requests."}', 429);
        await expect(load()).rejects.toThrow('Too many requests.');
        answer('<html>', 502);
        await expect(load()).rejects.toThrow('The server did not answer the query.');
    });

    it('says that the person cannot open the dashboard', async () => {
        for (const status of [401, 404, 419]) {
            answer('{"message":"Unauthenticated."}', status);
            await expect(load()).rejects.toThrow('You cannot open this dashboard anymore.');
        }
    });

    it('does not show the text of a parser', async () => {
        answer('<html>A login page of a proxy</html>');
        await expect(load()).rejects.toThrow('The answer of the server is not correct.');
    });

    it('says that there is no connection', async () => {
        vi.stubGlobal('fetch', () => Promise.reject(new TypeError('Failed to fetch')));
        await expect(load()).rejects.toThrow('Cannot connect to the server.');
    });
});

describe('csrfToken', () => {
    it('reads the cookie', () => {
        expect(csrfToken()).toBe('x==');
        vi.stubGlobal('document', { cookie: '' });
        expect(csrfToken()).toBe('');
    });
});
