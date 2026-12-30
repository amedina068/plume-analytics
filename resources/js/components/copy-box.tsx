import { Check, Copy } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { Button } from '@/components/ui/button';
import { copyText } from '@/lib/clipboard';
import { cn } from '@/lib/utils';

interface Props {
    text: string;
    /** The object of the button, for example "the command". A page with more than one box needs it. */
    label?: string;
    /** A long line wraps on each screen. The default is a horizontal scroll on a wide screen. */
    wrap?: boolean;
}

/** If the browser does not copy, the text is selected, and the person can copy it. */
const STATES = { ready: 'Copy', copied: 'Copied', selected: 'Press Ctrl+C' };

export function CopyBox({ text, label, wrap }: Props) {
    const [state, setState] = useState<keyof typeof STATES>('ready');
    const box = useRef<HTMLPreElement>(null);

    useEffect(() => {
        if (state === 'ready') return;
        const timer = setTimeout(() => setState('ready'), state === 'copied' ? 2000 : 6000);
        return () => clearTimeout(timer);
    }, [state]);

    async function copy() {
        setState((await copyText(text, box.current)) ? 'copied' : 'selected');
    }

    return (
        <div className="bg-muted flex items-start gap-2 rounded-md border p-2 pl-3">
            <pre
                ref={box}
                tabIndex={0}
                role="group"
                aria-label={label ? `Text of ${label}` : 'Text to copy'}
                className={cn(
                    'min-w-0 flex-1 overflow-x-auto py-1.5 font-mono text-xs leading-relaxed',
                    wrap ? 'wrap-anywhere whitespace-pre-wrap' : 'max-sm:break-all max-sm:whitespace-pre-wrap',
                )}
            >
                {text}
            </pre>
            <Button variant="ghost" size="sm" onClick={() => void copy()}>
                {state === 'copied' ? <Check /> : <Copy />}
                <span aria-live="polite">{STATES[state]}</span>
                {label && <span className="sr-only"> {label}</span>}
            </Button>
        </div>
    );
}
