import { useEffect, useRef } from 'react';

interface Watcher {
    onclose: (() => void) | null;
    destroy: () => void;
}

/** The Back gesture of Android closes the open dialog or menu, and does not leave the page. */
export function BackCloses() {
    const mark = useRef<HTMLSpanElement>(null);

    useEffect(() => {
        // Radix also renders the items of a closed select, outside of the document.
        if (!mark.current?.isConnected || !('CloseWatcher' in window)) return;
        const watcher = new (window.CloseWatcher as new () => Watcher)();
        // Radix closes only the top layer for this key.
        watcher.onclose = () => document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
        return () => watcher.destroy();
    }, []);

    return <span ref={mark} hidden />;
}
