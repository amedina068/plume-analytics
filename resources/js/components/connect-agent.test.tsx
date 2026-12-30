import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vite-plus/test';
import { ConnectAgent } from './connect-agent';

const url = 'https://stats.example.com/mcp';

/** The text of the card, with one space between two elements. */
function text(card: React.ReactElement): string {
    return renderToStaticMarkup(card)
        .replaceAll('&quot;', '"')
        .replace(/<[^>]+>/g, ' ')
        .replace(/\s+/g, ' ');
}

describe('ConnectAgent', () => {
    it('puts a new key in the command and in the header', () => {
        const card = text(<ConnectAgent url={url} newKey="plume_new" keys={1} />);

        expect(card).toContain(
            `claude mcp add --scope user --transport http plume ${url} --header "Authorization: Bearer plume_new"`,
        );
        expect(card).toContain('Authorization: Bearer plume_new ');
        expect(card).toContain('Copy it now');
        expect(card).not.toContain('plume_...');
    });

    it('has a placeholder after the key is gone', () => {
        const card = text(<ConnectAgent url={url} keys={2} />);

        expect(card).toContain('--header "Authorization: Bearer plume_..."');
        expect(card).toContain('Replace plume_... with your API key.');
        expect(card).toContain('create a new key');
    });

    it('asks for a key first if there is none', () => {
        expect(text(<ConnectAgent url={url} keys={0} />)).toContain('First, create an API key above.');
    });

    it('sends a person who cannot create keys to an administrator', () => {
        const card = text(<ConnectAgent url={url} />);

        expect(card).toContain('Ask an administrator for an API key.');
        expect(card).not.toContain('create a');
        expect(card).toContain(url);
    });

    it('gives the values for another client', () => {
        const card = text(<ConnectAgent url={url} keys={0} />);

        expect(card).toContain(`Address ${url}`);
        expect(card).toContain('Transport Streamable HTTP');
        expect(card).toContain('Header Authorization: Bearer plume_...');
    });

    it('gives each copy button its own name', () => {
        const buttons = renderToStaticMarkup(<ConnectAgent url={url} keys={0} />).match(/<button.*?<\/button>/g) ?? [];
        const names = buttons.map((button) => button.replace(/<[^>]+>/g, ''));

        expect(names).toEqual(['Copy the command', 'Copy the address', 'Copy the header']);
    });
});
