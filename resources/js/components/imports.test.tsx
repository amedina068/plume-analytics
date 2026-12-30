import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vite-plus/test';
import { Row } from './imports';

vi.mock('@inertiajs/react', () => ({ router: {} }));

const row = (stopped: boolean) =>
    renderToStaticMarkup(
        <Row
            item={{ id: 1, name: 'export.zip', size: 9, status: 'uploading', progress: 40, message: '' }}
            stopped={stopped}
            onRemove={() => Promise.resolve()}
        />,
    );

describe('Row', () => {
    it('removes an upload that stopped, and not the upload of this page', () => {
        expect(row(true)).toContain('Remove export.zip from the list');
        expect(row(false)).not.toContain('Remove export.zip from the list');
    });
});
