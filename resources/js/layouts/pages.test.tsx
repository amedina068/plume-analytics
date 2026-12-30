import type { ReactNode } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vite-plus/test';
import Account, { SiteSelect } from '@/pages/Account';
import { SecondStep } from '@/pages/People';
import { SharedLink } from '@/pages/Sites/Settings';

vi.mock('@inertiajs/react', () => ({
    Head: () => null,
    Link: 'a',
    Form: ({ children }: { children: (form: object) => ReactNode }) => (
        <form>{children({ errors: {}, processing: false })}</form>
    ),
    router: {},
    useForm: () => ({ data: {}, errors: {} }),
    usePage: () => ({
        props: { user: 'ana@example.com', errors: { required: 'Turn on your own first.' } },
        flash: {},
    }),
}));

/** The text that a screen reader says after the name of the control. */
function description(html: string) {
    const ids = html.match(/aria-describedby="([^"]*)"/)?.[1].split(' ') ?? [];
    return ids.map((id) => html.split(`id="${id}"`)[1]?.match(/>([^<]*)/)?.[1]).join(' ');
}

describe('the pages', () => {
    it('gives the name of the account to a password manager', () => {
        const html = renderToStaticMarkup(<Account two_factor={false} two_factor_required={false} provider={null} />);

        expect(html).toMatch(/<input[^>]*autoComplete="username"[^>]*value="ana@example.com"/i);
    });

    it('links an error to its control', () => {
        expect(description(renderToStaticMarkup(<SiteSelect sites={[]} error="Select a site." />))).toBe(
            'Select a site.',
        );
        expect(description(renderToStaticMarkup(<SecondStep on={false} ready={false} />))).toContain(
            'Turn on your own first.',
        );
    });

    it('gives each button of a shared link its own name', () => {
        const html = renderToStaticMarkup(
            <SharedLink name="Client" address="https://plume.test/share/a" url="/sites/example.com/links/1" />,
        );

        expect(html).toContain('Embed<span class="sr-only"> the link Client</span>');
        expect(html).toContain('<span class="sr-only"> the link Client</span></button>');
    });
});
