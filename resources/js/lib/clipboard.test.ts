import { afterEach, describe, expect, it, vi } from 'vite-plus/test';
import { copyText } from './clipboard';

afterEach(() => vi.unstubAllGlobals());

describe('copyText', () => {
    it('uses the clipboard', async () => {
        const writeText = vi.fn(() => Promise.resolve());
        vi.stubGlobal('navigator', { clipboard: { writeText } });

        expect(await copyText('a line', null)).toBe(true);
        expect(writeText).toHaveBeenCalledWith('a line');
    });

    it('selects the text if the page has no clipboard', async () => {
        const selectAllChildren = vi.fn();
        vi.stubGlobal('navigator', {});
        vi.stubGlobal('window', { getSelection: () => ({ selectAllChildren }) });
        vi.stubGlobal('document', { execCommand: () => false });
        const element = {} as HTMLElement;

        expect(await copyText('a line', element)).toBe(false);
        expect(selectAllChildren).toHaveBeenCalledWith(element);
    });
});
