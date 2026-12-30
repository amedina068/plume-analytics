import { Check, Copy } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';

interface Props {
    text: string;
    /** The object of the button, for example "the command". A page with more than one box needs it. */
    label?: string;
    /** A long line wraps on each screen. The default is a horizontal scroll on a wide screen. */
    wrap?: boolean;
}

export function CopyBox({ text, label, wrap }: Props) {
    const [copied, setCopied] = useState(false);

    async function copy() {
        await navigator.clipboard.writeText(text);
        setCopied(true);
        setTimeout(() => setCopied(false), 2000);
    }

    return (
        <div className="bg-muted flex items-start gap-2 rounded-md border p-2 pl-3">
            <pre
                tabIndex={0}
                className={cn(
                    'min-w-0 flex-1 overflow-x-auto py-1.5 font-mono text-xs leading-relaxed',
                    wrap ? 'wrap-anywhere whitespace-pre-wrap' : 'max-sm:break-all max-sm:whitespace-pre-wrap',
                )}
            >
                {text}
            </pre>
            <Button variant="ghost" size="sm" onClick={() => void copy()}>
                {copied ? <Check /> : <Copy />}
                <span aria-live="polite">{copied ? 'Copied' : 'Copy'}</span>
                {label && <span className="sr-only"> {label}</span>}
            </Button>
        </div>
    );
}
