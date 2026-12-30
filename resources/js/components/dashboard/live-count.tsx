import { useCallback, useEffect, useState } from 'react';
import { formatMetric } from '@/lib/format';
import { cn } from '@/lib/utils';

/** The count is one small indexed query, so it can be much newer than the reports. */
export const COUNT_EVERY = 10_000;
export const REPORTS_EVERY = 60_000;
/** A new site has no reports. The page waits only for the first event. */
const FIRST_EVENT_EVERY = 5_000;

interface Props {
    /** The visitors with an event in the last five minutes. */
    count: number;
    /** Only the number and "now", for a narrow bar. */
    short?: boolean;
    onSelect?: () => void;
    className?: string;
}

/**
 * The number of current visitors. It has no layout of its own, so a page can put it in a bar, a heading or a card.
 * The dot pulses one time when the number changes.
 */
export function LiveCount({ count, short = false, onSelect, className }: Props) {
    const number = formatMetric('visitors', count, true);

    return (
        <button
            type="button"
            onClick={onSelect}
            className={cn(
                'text-muted-foreground hover:text-foreground flex items-center gap-2 rounded-sm text-sm pointer-coarse:min-h-11',
                className,
            )}
        >
            <i
                key={count}
                className={cn(
                    'size-2 rounded-full',
                    count ? 'bg-live ring-live/25 live-pulse ring-4' : 'bg-muted-foreground/50',
                )}
                aria-hidden
            />
            <span>
                <strong className="text-foreground font-semibold tabular-nums">{number}</strong>{' '}
                {short ? (
                    <>
                        now<span className="sr-only">, current visitors</span>
                    </>
                ) : (
                    liveLabel(count).slice(number.length + 1)
                )}
            </span>
        </button>
    );
}

export function liveLabel(count: number): string {
    return `${formatMetric('visitors', count, true)} current ${count === 1 ? 'visitor' : 'visitors'}`;
}

/**
 * The current visitors of `base`, and a tick that loads the reports again. Both stop while the tab is hidden.
 * The count loads again immediately when the person comes back to the tab.
 */
export function useLive(base: string, hasData: boolean) {
    const [current, setCurrent] = useState<number | null>(null);
    const [offline, setOffline] = useState(false);
    const [tick, setTick] = useState(0);

    const load = useCallback(async () => {
        try {
            const response = await fetch(`${base}/current`, { headers: { Accept: 'application/json' } });
            // A proxy sends one of these codes if the server does not operate. With another code, the server answered.
            setOffline(response.status >= 500);
            if (response.ok) setCurrent((await response.json()) as number);
        } catch {
            setOffline(true);
        }
    }, [base]);
    const refresh = useCallback(() => {
        void load();
        setTick((value) => value + 1);
    }, [load]);

    useEffect(() => {
        const visible = () => document.visibilityState === 'visible';
        const count = () => {
            if (visible()) void load();
        };

        void load();
        const counts = setInterval(count, hasData ? COUNT_EVERY : FIRST_EVENT_EVERY);
        const reports = setInterval(() => {
            if (visible()) setTick((value) => value + 1);
        }, REPORTS_EVERY);
        document.addEventListener('visibilitychange', count);
        window.addEventListener('online', refresh);
        window.addEventListener('offline', load);
        return () => {
            clearInterval(counts);
            clearInterval(reports);
            document.removeEventListener('visibilitychange', count);
            window.removeEventListener('online', refresh);
            window.removeEventListener('offline', load);
        };
    }, [load, refresh, hasData]);

    return { current, tick, offline, refresh };
}
